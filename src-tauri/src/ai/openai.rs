//! OpenAI Responses API adapter (T27) behind the common `Provider` port.
//! Stateless (`store: false`), no tool execution, strict TLS, zero hidden retries.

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

pub const PROVIDER_ID: &str = "openai";
pub const RECIPIENT_ID: &str = "api.openai.com";
pub const DEFAULT_ENDPOINT: &str = "https://api.openai.com/v1/responses";
pub const PRICE_VERSION: &str = "2026-12-18";

pub struct OpenAiProvider {
    models: Vec<ModelSpec>,
    endpoint: String,
    allow_loopback_http: bool,
    timeouts: Timeouts,
}

impl Default for OpenAiProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl OpenAiProvider {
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
        let mut instructions = request.system_policy().instructions().to_owned();
        let mut input_items = Vec::<Value>::new();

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
                    let content_type = match turn.role {
                        HistoryRole::User => "input_text",
                        HistoryRole::Assistant => "output_text",
                    };
                    input_items.push(json!({
                        "role": role,
                        "content": [{ "type": content_type, "text": turn.text }],
                    }));
                }
                let mut user_content = Vec::<Value>::new();
                for item in evidence {
                    match &item.content {
                        EvidenceContent::Text(text) => {
                            user_content.push(json!({
                                "type": "input_text",
                                "text": format!("[Materiał {}]\n{}", item.key, text),
                            }));
                        }
                        EvidenceContent::Image(image) => {
                            let encoded = BASE64.encode(image.bytes());
                            user_content.push(json!({
                                "type": "input_image",
                                "image_url": format!(
                                    "data:{};base64,{}",
                                    image.media_type().as_str(),
                                    encoded
                                ),
                                "detail": "high",
                            }));
                        }
                    }
                }
                user_content.push(json!({
                    "type": "input_text",
                    "text": question,
                }));
                input_items.push(json!({
                    "role": "user",
                    "content": user_content,
                }));
            }
            Input::Transcribe { image } => {
                instructions.push('\n');
                instructions.push_str(&cloud_ocr_instruction());
                let encoded = BASE64.encode(image.bytes());
                input_items.push(json!({
                    "role": "user",
                    "content": [
                        {
                            "type": "input_image",
                            "image_url": format!(
                                "data:{};base64,{}",
                                image.media_type().as_str(),
                                encoded
                            ),
                            "detail": "high",
                        },
                        {
                            "type": "input_text",
                            "text": format!(
                                "Przepisz ten przygotowany obraz (schemat {}).",
                                ocr::SCHEMA_VERSION
                            ),
                        }
                    ],
                }));
            }
        }

        // Stateless, streaming, no tools exposed.
        let mut payload = json!({
            "model": request.model_id,
            "instructions": instructions,
            "input": input_items,
            "max_output_tokens": request.output_cap,
            "stream": true,
            "store": false,
        });
        if matches!(request.input, Input::Transcribe { .. }) {
            payload["text"] = json!({"format": {
                "type": "json_schema", "name": "mathnotes_ocr", "strict": true,
                "schema": super::http_stream::cloud_ocr_json_schema()
            }});
            payload["reasoning"] = json!({"effort": "low"});
            payload["service_tier"] = json!("default");
            payload["prompt_cache_options"] = json!({"mode": "explicit"});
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
            .bearer_auth(api_key)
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
        let mut final_usage: Option<Usage> = None;
        let mut stop_reason: Option<StopReason> = None;
        let mut saw_delta = false;
        let mut refused = false;

        let stream_result =
            read_sse_stream(response, cancel, deadline, self.timeouts.chunk, |sse| {
                let trimmed = sse.data.trim();
                if trimmed == "[DONE]" {
                    return Ok(false);
                }
                let value: Value =
                    serde_json::from_str(trimmed).map_err(|_| ProviderError::MalformedResponse)?;
                let kind = sse
                    .event
                    .as_deref()
                    .or_else(|| value.get("type").and_then(Value::as_str))
                    .unwrap_or("");

                match kind {
                    "response.output_text.delta" => {
                        let delta = value
                            .get("delta")
                            .and_then(Value::as_str)
                            .ok_or(ProviderError::MalformedResponse)?;
                        if !delta.is_empty() {
                            saw_delta = true;
                            if is_ocr {
                                append_bounded(&mut ocr_buffer, delta, MAX_OCR_RESPONSE_BYTES)?;
                            } else {
                                text_bytes = text_bytes.saturating_add(delta.len());
                                if text_bytes > MAX_TEXT_RESPONSE_BYTES {
                                    return Err(ProviderError::MalformedResponse);
                                }
                                emit(Event::TextDelta {
                                    seq,
                                    text: delta.to_owned(),
                                });
                                seq = seq.saturating_add(1);
                            }
                        }
                    }
                    "response.refusal.delta" | "response.refusal.done" => {
                        refused = true;
                    }
                    "response.completed" => {
                        let resp = value
                            .get("response")
                            .ok_or(ProviderError::MalformedResponse)?;
                        if let Some(usage) = extract_usage(resp, estimate.image_units, true) {
                            final_usage = Some(usage);
                        }
                        if resp.get("status").and_then(Value::as_str) != Some("completed") {
                            return Err(ProviderError::MalformedResponse);
                        }
                        stop_reason = Some(StopReason::Complete);
                        return Ok(false);
                    }
                    "response.incomplete" => {
                        let resp = value
                            .get("response")
                            .ok_or(ProviderError::MalformedResponse)?;
                        if let Some(usage) = extract_usage(resp, estimate.image_units, true) {
                            final_usage = Some(usage);
                        }
                        let reason = resp
                            .pointer("/incomplete_details/reason")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        if reason == "content_filter" {
                            return Err(ProviderError::Refused);
                        }
                        if resp.get("status").and_then(Value::as_str) != Some("incomplete")
                            || reason != "max_output_tokens"
                        {
                            return Err(ProviderError::MalformedResponse);
                        }
                        stop_reason = Some(StopReason::OutputLimit);
                        return Ok(false);
                    }
                    "response.failed" | "error" => {
                        final_usage = value
                            .get("response")
                            .and_then(|resp| extract_usage(resp, estimate.image_units, true));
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

        if let Some(usage) = final_usage {
            emit(Event::Usage(usage));
        }
        if is_ocr && !ocr_buffer.is_empty() {
            emit(Event::OcrRaw(ocr_buffer.clone()));
        }
        stream_result?;
        if refused {
            return Err(ProviderError::Refused);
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

fn extract_usage(response: &Value, image_units: Option<u32>, final_report: bool) -> Option<Usage> {
    let usage = response.get("usage")?;
    let input_tokens = usage
        .get("input_tokens")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok());
    let reported_output = usage
        .get("output_tokens")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok());
    let total = usage.get("total_tokens").and_then(Value::as_u64);
    let consistent_total = input_tokens
        .zip(reported_output)
        .is_some_and(|(input, output)| total == Some(u64::from(input) + u64::from(output)));
    let total_output = total
        .and_then(|total| total.checked_sub(u64::from(input_tokens.unwrap_or(0))))
        .and_then(|value| u32::try_from(value).ok());
    let output_tokens = reported_output.max(total_output);
    if input_tokens.is_none() && output_tokens.is_none() {
        return None;
    }
    Some(Usage {
        input_tokens,
        output_tokens,
        image_units,
        final_report: final_report
            && consistent_total
            && usage
                .pointer("/input_tokens_details/cache_write_tokens")
                .is_none_or(|value| value.as_u64() == Some(0)),
    })
}

fn vision_limits() -> ImageLimits {
    ImageLimits {
        max_images: 1,
        max_bytes: ocr::MAX_BYTES,
        max_edge: ocr::MAX_EDGE,
        max_pixels: ocr::MAX_PIXELS,
        media_types: vec![ImageMediaType::Png, ImageMediaType::Jpeg],
        token_model: ImageTokenModel::OpenAiPatches32,
    }
}

fn catalog_models() -> Vec<ModelSpec> {
    let spec = |id: &str, input_m: u64, output_m: u64| ModelSpec {
        provider_id: PROVIDER_ID.into(),
        recipient_id: RECIPIENT_ID.into(),
        model_id: id.into(),
        model_version: Some("2026-12".into()),
        execution: Execution::Remote,
        input_window: 128_000,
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
        spec("gpt-6.2-sol", 2_000_000, 10_000_000),
        spec("gpt-6.1-terra", 1_000_000, 5_000_000),
        spec("gpt-6-luna", 100_000, 500_000),
        spec("gpt-6.3-astra", 8_000_000, 40_000_000),
    ]
}

impl Provider for OpenAiProvider {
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
