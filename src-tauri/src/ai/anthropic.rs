//! Anthropic Messages API adapter (T28) behind the common `Provider` port.
//! Stateless, no tool execution, strict TLS, zero hidden retries.

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use serde_json::{Value, json};
use tokio::time::Instant;

use super::{
    http_stream::{
        MAX_OCR_RESPONSE_BYTES, MAX_TEXT_RESPONSE_BYTES, Timeouts, append_bounded, build_client,
        cloud_ocr_instruction, map_http_error, parse_cloud_ocr_transcript_json, race_cancel,
        read_sse_stream, run_async, validate_endpoint,
    },
    ocr::{self, ImageMediaType, OcrDraft},
    provider::{
        AuthorizedRequest, Cancellation, Estimate, Event, EvidenceContent, Execution, HistoryRole,
        ImageBilling, ImageLimits, ImageTokenModel, Input, ModelSpec, Pricing, Provider,
        ProviderError, Request, StopReason, Usage, estimate_with_pricing,
    },
};

pub const PROVIDER_ID: &str = "anthropic";
pub const RECIPIENT_ID: &str = "api.anthropic.com";
pub const DEFAULT_ENDPOINT: &str = "https://api.anthropic.com/v1/messages";
pub const ANTHROPIC_VERSION: &str = "2023-06-01";
pub const PRICE_VERSION: &str = "2026-12-18";

pub struct AnthropicProvider {
    models: Vec<ModelSpec>,
    endpoint: String,
    allow_loopback_http: bool,
    timeouts: Timeouts,
}

impl Default for AnthropicProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl AnthropicProvider {
    pub fn new() -> Self {
        Self {
            models: catalog_models(),
            endpoint: DEFAULT_ENDPOINT.to_owned(),
            allow_loopback_http: false,
            timeouts: Timeouts::default(),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_test_endpoint(endpoint: String) -> Self {
        Self {
            models: catalog_models(),
            endpoint,
            allow_loopback_http: true,
            timeouts: Timeouts::default(),
        }
    }

    #[cfg(test)]
    pub(super) fn with_test_timeouts(mut self, timeouts: Timeouts) -> Self {
        self.timeouts = timeouts;
        self
    }

    fn model(&self, request: &Request) -> Result<&ModelSpec, ProviderError> {
        self.models
            .iter()
            .find(|spec| {
                spec.provider_id == request.provider_id
                    && spec.recipient_id == request.recipient_id
                    && spec.model_id == request.model_id
            })
            .ok_or(ProviderError::UnknownModel)
    }

    fn build_payload(&self, request: &Request) -> Value {
        let mut system_prompt = request.system_policy().instructions().to_owned();
        let mut messages = Vec::<Value>::new();

        match &request.input {
            Input::Explain {
                question,
                history,
                evidence,
            } => {
                for turn in history {
                    let role = match turn.role {
                        HistoryRole::User => "user",
                        HistoryRole::Assistant => "assistant",
                    };
                    messages.push(json!({
                        "role": role,
                        "content": [{ "type": "text", "text": turn.text }],
                    }));
                }
                // Anthropic recommends placing image blocks before text blocks.
                let mut content = Vec::<Value>::new();
                for item in evidence {
                    if let EvidenceContent::Image(image) = &item.content {
                        content.push(json!({
                            "type": "image",
                            "source": {
                                "type": "base64",
                                "media_type": image.media_type().as_str(),
                                "data": BASE64.encode(image.bytes()),
                            },
                        }));
                    }
                }
                for item in evidence {
                    if let EvidenceContent::Text(text) = &item.content {
                        content.push(json!({
                            "type": "text",
                            "text": format!("[Materiał {}]\n{}", item.key, text),
                        }));
                    }
                }
                content.push(json!({
                    "type": "text",
                    "text": question,
                }));
                messages.push(json!({
                    "role": "user",
                    "content": content,
                }));
            }
            Input::Transcribe { image } => {
                system_prompt.push('\n');
                system_prompt.push_str(&cloud_ocr_instruction());
                messages.push(json!({
                    "role": "user",
                    "content": [
                        {
                            "type": "image",
                            "source": {
                                "type": "base64",
                                "media_type": image.media_type().as_str(),
                                "data": BASE64.encode(image.bytes()),
                            },
                        },
                        {
                            "type": "text",
                            "text": format!(
                                "Przepisz ten przygotowany obraz (schemat {}).",
                                ocr::SCHEMA_VERSION
                            ),
                        }
                    ],
                }));
            }
        }

        // Streaming, stateless, no tools exposed.
        let mut payload = json!({
            "model": request.model_id,
            "system": system_prompt,
            "max_tokens": request.output_cap,
            "messages": messages,
            "stream": true,
        });
        if matches!(request.input, Input::Transcribe { .. }) {
            payload["service_tier"] = json!("standard_only");
            payload["output_config"] = json!({"format": {
                "type": "json_schema", "schema": super::http_stream::cloud_ocr_json_schema()
            }});
        }
        payload
    }

    async fn run_request(
        &self,
        authorized: &AuthorizedRequest,
        cancel: &Cancellation,
        emit: &mut dyn FnMut(Event),
    ) -> Result<StopReason, ProviderError> {
        cancel.check()?;
        let request = authorized.as_request();
        let estimate = self.estimate(request)?;
        let model = self.model(request)?;
        validate_endpoint(
            &self.endpoint,
            &model.recipient_id,
            self.allow_loopback_http,
        )?;
        let api_key = authorized
            .credential()
            .map(|credential| credential.api_key())
            .filter(|key| !key.is_empty())
            .ok_or(ProviderError::Authentication)?;

        let payload = self.build_payload(request);
        let client = build_client(self.allow_loopback_http, self.timeouts)?;
        let deadline = Instant::now() + self.timeouts.total;

        // Final check directly before initiating any HTTP I/O. Cancellation before
        // this point guarantees zero network traffic and permits full budget refund.
        cancel.check()?;
        // R06: Mark started immediately before transmitting HTTP bytes so cancelling
        // while awaiting response headers never refunds a request the server may process.
        emit(Event::Started);

        let send_fut = client
            .post(&self.endpoint)
            .header("x-api-key", api_key)
            .header(
                "anthropic-version",
                if matches!(request.input, Input::Transcribe { .. }) {
                    "2026-10-21"
                } else {
                    ANTHROPIC_VERSION
                },
            )
            .header("accept", "text/event-stream")
            .json(&payload)
            .send();

        let response = race_cancel(cancel, tokio::time::timeout_at(deadline, send_fut))
            .await?
            .map_err(|_| ProviderError::Transport)?
            .map_err(|_| ProviderError::Transport)?;

        let status = response.status();
        let headers = response.headers().clone();
        if !status.is_success() {
            return Err(
                race_cancel(cancel, map_http_error(status, &headers, response, deadline)).await?,
            );
        }

        cancel.check()?;

        let is_ocr = matches!(request.input, Input::Transcribe { .. });
        let mut seq: u32 = 0;
        let mut text_bytes: usize = 0;
        let mut ocr_buffer = String::new();
        let mut uncached_input: Option<u32> = None;
        let mut cache_read = Some(0);
        let mut cache_creation = Some(0);
        let mut output_tokens: Option<u32> = None;
        let mut usage_valid = true;
        let mut terminal_usage = false;
        let mut stop_reason: Option<StopReason> = None;
        let mut message_stopped = false;
        let mut saw_delta = false;
        let mut refused = false;

        let stream_result =
            read_sse_stream(response, cancel, deadline, self.timeouts.chunk, |sse| {
                let value: Value = serde_json::from_str(sse.data.trim())
                    .map_err(|_| ProviderError::MalformedResponse)?;
                let kind = sse
                    .event
                    .as_deref()
                    .or_else(|| value.get("type").and_then(Value::as_str))
                    .unwrap_or("");

                match kind {
                    "message_start" => {
                        if let Some(usage) = value.pointer("/message/usage") {
                            usage_valid &=
                                update_usage_count(usage, "input_tokens", &mut uncached_input);
                            usage_valid &= update_usage_count(
                                usage,
                                "cache_read_input_tokens",
                                &mut cache_read,
                            );
                            usage_valid &= update_usage_count(
                                usage,
                                "cache_creation_input_tokens",
                                &mut cache_creation,
                            );
                            usage_valid &=
                                update_usage_count(usage, "output_tokens", &mut output_tokens);
                        }
                    }
                    "content_block_delta" => {
                        let delta_type = value
                            .pointer("/delta/type")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        if delta_type == "text_delta" {
                            let text = value
                                .pointer("/delta/text")
                                .and_then(Value::as_str)
                                .ok_or(ProviderError::MalformedResponse)?;
                            if !text.is_empty() {
                                saw_delta = true;
                                if is_ocr {
                                    append_bounded(&mut ocr_buffer, text, MAX_OCR_RESPONSE_BYTES)?;
                                } else {
                                    text_bytes = text_bytes.saturating_add(text.len());
                                    if text_bytes > MAX_TEXT_RESPONSE_BYTES {
                                        return Err(ProviderError::MalformedResponse);
                                    }
                                    emit(Event::TextDelta {
                                        seq,
                                        text: text.to_owned(),
                                    });
                                    seq = seq.saturating_add(1);
                                }
                            }
                        }
                    }
                    "message_delta" => {
                        if let Some(usage) = value.get("usage") {
                            usage_valid &=
                                update_usage_count(usage, "input_tokens", &mut uncached_input);
                            usage_valid &= update_usage_count(
                                usage,
                                "cache_read_input_tokens",
                                &mut cache_read,
                            );
                            usage_valid &= update_usage_count(
                                usage,
                                "cache_creation_input_tokens",
                                &mut cache_creation,
                            );
                            usage_valid &=
                                update_usage_count(usage, "output_tokens", &mut output_tokens);
                        }
                        if let Some(reason) =
                            value.pointer("/delta/stop_reason").and_then(Value::as_str)
                        {
                            terminal_usage = value
                                .pointer("/usage/output_tokens")
                                .and_then(Value::as_u64)
                                .and_then(|tokens| u32::try_from(tokens).ok())
                                .is_some();
                            if reason == "refusal" {
                                refused = true;
                                return Ok(true);
                            }
                            stop_reason = Some(match reason {
                                "end_turn" | "stop_sequence" => StopReason::Complete,
                                "max_tokens" => StopReason::OutputLimit,
                                _ => return Err(ProviderError::MalformedResponse),
                            });
                        }
                    }
                    "message_stop" => {
                        message_stopped = true;
                        return Ok(false);
                    }
                    "error" => {
                        let err_type = value
                            .pointer("/error/type")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        if err_type == "rate_limit_error" {
                            return Err(ProviderError::RateLimited {
                                retry_after_seconds: None,
                            });
                        }
                        if err_type == "authentication_error" {
                            return Err(ProviderError::Authentication);
                        }
                        return Err(if saw_delta {
                            ProviderError::IncompleteResponse
                        } else {
                            ProviderError::Transport
                        });
                    }
                    _ => {}
                }
                Ok(true)
            })
            .await;

        let input_tokens = uncached_input.and_then(|input| {
            input
                .checked_add(cache_read.unwrap_or(0))?
                .checked_add(cache_creation.unwrap_or(0))
        });
        if input_tokens.is_some() || output_tokens.is_some() {
            emit(Event::Usage(Usage {
                input_tokens,
                output_tokens,
                image_units: estimate.image_units,
                final_report: message_stopped
                    && terminal_usage
                    && usage_valid
                    && cache_creation == Some(0),
            }));
        }

        if is_ocr && !ocr_buffer.is_empty() {
            emit(Event::OcrRaw(ocr_buffer.clone()));
        }
        stream_result?;
        if refused {
            return Err(ProviderError::Refused);
        }
        if !message_stopped {
            return Err(if saw_delta {
                ProviderError::IncompleteResponse
            } else {
                ProviderError::MalformedResponse
            });
        }
        let reason = stop_reason.ok_or(if saw_delta {
            ProviderError::IncompleteResponse
        } else {
            ProviderError::MalformedResponse
        })?;

        if is_ocr && reason == StopReason::Complete {
            let transcript = parse_cloud_ocr_transcript_json(&ocr_buffer)?;
            let draft = OcrDraft::bind(transcript, authorized, model)
                .ok_or(ProviderError::MalformedResponse)?;
            cancel.check()?;
            emit(Event::OcrDraft(draft));
        }
        cancel.check()?;
        Ok(reason)
    }
}

/// Anthropic message_delta usage is cumulative and may update the input as well
/// as the output counters. Preserve known counts when a later field is malformed.
fn update_usage_count(usage: &Value, name: &str, count: &mut Option<u32>) -> bool {
    let Some(value) = usage.get(name) else {
        return true;
    };
    let Some(value) = value.as_u64().and_then(|value| u32::try_from(value).ok()) else {
        return false;
    };
    if count.is_some_and(|previous| value < previous) {
        return false;
    }
    *count = Some(value);
    true
}

fn vision_limits() -> ImageLimits {
    ImageLimits {
        max_images: 1,
        max_bytes: 7_500_000,
        max_edge: 8_000,
        max_pixels: ocr::MAX_PIXELS,
        media_types: vec![ImageMediaType::Png, ImageMediaType::Jpeg],
        token_model: ImageTokenModel::AnthropicFullPatches28,
    }
}

fn catalog_models() -> Vec<ModelSpec> {
    let spec = |id: &str, input_m: u64, output_m: u64| ModelSpec {
        provider_id: PROVIDER_ID.into(),
        recipient_id: RECIPIENT_ID.into(),
        model_id: id.into(),
        model_version: Some("2026-12".into()),
        execution: Execution::Remote,
        input_window: 200_000,
        output_limit: 4_096,
        image_limits: Some(vision_limits()),
        price_version: Some(PRICE_VERSION.into()),
        pricing: Some(Pricing {
            input_microusd_per_million: input_m,
            output_microusd_per_million: output_m,
            image_billing: ImageBilling::IncludedInInputTokens,
        }),
        requires_credential: true,
    };
    vec![
        spec("claude-sonnet-5-5", 2_000_000, 10_000_000),
        spec("claude-opus-5-5", 4_000_000, 20_000_000),
        spec("claude-haiku-5-5", 100_000, 500_000),
    ]
}

impl Provider for AnthropicProvider {
    fn models(&self) -> &[ModelSpec] {
        &self.models
    }

    fn estimate(&self, request: &Request) -> Result<Estimate, ProviderError> {
        estimate_with_pricing(&self.models, request)
    }

    fn generate(
        &self,
        request: &AuthorizedRequest,
        cancel: &Cancellation,
        emit: &mut dyn FnMut(Event),
    ) {
        let terminal = match run_async(self.run_request(request, cancel, emit)) {
            Ok(reason) => Event::Finished(reason),
            Err(ProviderError::Cancelled) => Event::Cancelled,
            Err(error) => Event::Failed(error),
        };
        emit(terminal);
    }
}
