//! Google Gemini API adapter (T38a) behind the common `Provider` port.
//! Uses `streamGenerateContent?alt=sse`, API key strictly in `x-goog-api-key`
//! header (never URL query), no tools, strict TLS, no proxy, zero retries.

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

pub const PROVIDER_ID: &str = "gemini";
pub const RECIPIENT_ID: &str = "generativelanguage.googleapis.com";
pub const DEFAULT_BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta";
pub const PRICE_VERSION: &str = "2026-12-18";

pub struct GeminiProvider {
    models: Vec<ModelSpec>,
    base_url: String,
    allow_loopback_http: bool,
    timeouts: Timeouts,
}

impl Default for GeminiProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl GeminiProvider {
    pub fn new() -> Self {
        Self {
            models: catalog_models(),
            base_url: DEFAULT_BASE_URL.to_owned(),
            allow_loopback_http: false,
            timeouts: Timeouts::default(),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_test_base_url(base_url: String) -> Self {
        Self {
            models: catalog_models(),
            base_url,
            allow_loopback_http: true,
            timeouts: Timeouts::default(),
        }
    }

    #[cfg(test)]
    #[allow(dead_code)]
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

    fn endpoint_for(&self, model_id: &str) -> Result<String, ProviderError> {
        if model_id.is_empty()
            || !model_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            return Err(ProviderError::InvalidRequest);
        }
        let base = self.base_url.trim_end_matches('/');
        Ok(format!(
            "{base}/models/{model_id}:streamGenerateContent?alt=sse"
        ))
    }

    fn build_payload(&self, request: &Request) -> Value {
        let mut system_prompt = request.system_policy().instructions().to_owned();
        let mut contents = Vec::<Value>::new();

        match &request.input {
            Input::Explain {
                question,
                history,
                evidence,
            } => {
                for turn in history {
                    let role = match turn.role {
                        HistoryRole::User => "user",
                        HistoryRole::Assistant => "model",
                    };
                    contents.push(json!({
                        "role": role,
                        "parts": [{ "text": turn.text }],
                    }));
                }
                let mut parts = Vec::<Value>::new();
                for item in evidence {
                    match &item.content {
                        EvidenceContent::Text(text) => {
                            parts.push(json!({
                                "text": format!("[Materiał {}]\n{}", item.key, text),
                            }));
                        }
                        EvidenceContent::Image(image) => {
                            parts.push(json!({
                                "inlineData": {
                                    "mimeType": image.media_type().as_str(),
                                    "data": BASE64.encode(image.bytes()),
                                }
                            }));
                        }
                    }
                }
                parts.push(json!({ "text": question }));
                contents.push(json!({
                    "role": "user",
                    "parts": parts,
                }));
            }
            Input::Transcribe { image } => {
                system_prompt.push('\n');
                system_prompt.push_str(&cloud_ocr_instruction());
                contents.push(json!({
                    "role": "user",
                    "parts": [
                        {
                            "inlineData": {
                                "mimeType": image.media_type().as_str(),
                                "data": BASE64.encode(image.bytes()),
                            }
                        },
                        {
                            "text": format!(
                                "Przepisz ten przygotowany obraz (schemat {}).",
                                ocr::SCHEMA_VERSION
                            ),
                        }
                    ],
                }));
            }
        }

        // Stateless streaming call with explicit systemInstruction, no tools exposed.
        let mut payload = json!({
            "systemInstruction": {
                "parts": [{ "text": system_prompt }],
            },
            "contents": contents,
            "generationConfig": {
                "maxOutputTokens": request.output_cap,
            },
        });
        if matches!(request.input, Input::Transcribe { .. }) {
            payload["generationConfig"]["mediaResolution"] = json!("MEDIA_RESOLUTION_HIGH");
            payload["generationConfig"]["responseMimeType"] = json!("application/json");
            payload["generationConfig"]["responseJsonSchema"] =
                super::http_stream::cloud_ocr_json_schema();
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
        let endpoint = self.endpoint_for(&model.model_id)?;
        validate_endpoint(&endpoint, &model.recipient_id, self.allow_loopback_http)?;
        let api_key = authorized
            .credential()
            .map(|credential| credential.api_key())
            .filter(|key| !key.is_empty())
            .ok_or(ProviderError::Authentication)?;

        let payload = self.build_payload(request);
        let client = build_client(self.allow_loopback_http, self.timeouts)?;
        let deadline = Instant::now() + self.timeouts.total;

        // Final check directly before HTTP I/O; emit Started before transmitting bytes (R06).
        cancel.check()?;
        emit(Event::Started);

        let send_fut = client
            .post(&endpoint)
            .header("x-goog-api-key", api_key)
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

        let stream_result =
            read_sse_stream(response, cancel, deadline, self.timeouts.chunk, |sse| {
                let trimmed = sse.data.trim();
                if trimmed.is_empty() || trimmed == "[DONE]" {
                    return Ok(true);
                }
                let value: Value =
                    serde_json::from_str(trimmed).map_err(|_| ProviderError::MalformedResponse)?;

                if let Some(mut usage) = extract_usage(&value, estimate.image_units) {
                    usage.final_report &= stop_reason.is_some()
                        || value
                            .pointer("/candidates/0/finishReason")
                            .and_then(Value::as_str)
                            .is_some()
                        || value
                            .pointer("/promptFeedback/blockReason")
                            .and_then(Value::as_str)
                            .is_some();
                    if let Some(previous) = &final_usage
                        && (previous.input_tokens > usage.input_tokens
                            || previous.output_tokens > usage.output_tokens)
                    {
                        usage.final_report = false;
                        usage.input_tokens = usage.input_tokens.max(previous.input_tokens);
                        usage.output_tokens = usage.output_tokens.max(previous.output_tokens);
                    }
                    final_usage = Some(usage);
                }
                if value.get("error").is_some() {
                    return Err(if saw_delta {
                        ProviderError::IncompleteResponse
                    } else {
                        ProviderError::Transport
                    });
                }
                if value
                    .pointer("/promptFeedback/blockReason")
                    .and_then(Value::as_str)
                    .is_some()
                {
                    return Err(ProviderError::Refused);
                }

                if let Some(candidate) = value.pointer("/candidates/0") {
                    if is_ocr
                        && value["candidates"]
                            .as_array()
                            .is_some_and(|candidates| candidates.len() != 1)
                    {
                        return Err(ProviderError::MalformedResponse);
                    }
                    if stop_reason.is_some()
                        && (candidate.get("finishReason").is_some()
                            || candidate
                                .pointer("/content/parts")
                                .and_then(Value::as_array)
                                .is_some_and(|parts| !parts.is_empty()))
                    {
                        return Err(ProviderError::MalformedResponse);
                    }
                    if let Some(parts) = candidate
                        .pointer("/content/parts")
                        .and_then(Value::as_array)
                    {
                        for part in parts {
                            if part.get("thought").and_then(Value::as_bool) == Some(true) {
                                continue;
                            }
                            if let Some(text) = part.get("text").and_then(Value::as_str)
                                && !text.is_empty()
                            {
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
                    if let Some(reason) = candidate.get("finishReason").and_then(Value::as_str) {
                        stop_reason = Some(match reason {
                            "STOP" => StopReason::Complete,
                            "MAX_TOKENS" => StopReason::OutputLimit,
                            "SAFETY" | "RECITATION" | "PROHIBITED_CONTENT" | "BLOCKLIST"
                            | "SPII" => {
                                return Err(ProviderError::Refused);
                            }
                            _ => return Err(ProviderError::MalformedResponse),
                        });
                    }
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

fn extract_usage(payload: &Value, image_units: Option<u32>) -> Option<Usage> {
    let usage = payload.get("usageMetadata")?;
    let input_tokens = usage
        .get("promptTokenCount")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok());
    let candidate_tokens = usage.get("candidatesTokenCount").and_then(Value::as_u64);
    // Gemini bills thinking tokens under the output token rate alongside candidatesTokenCount.
    let thought_tokens = match usage.get("thoughtsTokenCount") {
        Some(value) => value.as_u64(),
        None => Some(0),
    };
    let component_output = candidate_tokens
        .zip(thought_tokens)
        .and_then(|(tokens, thoughts)| tokens.checked_add(thoughts));
    let total_output = usage
        .get("totalTokenCount")
        .and_then(Value::as_u64)
        .and_then(|total| total.checked_sub(u64::from(input_tokens.unwrap_or(0))));
    let tools_absent = usage
        .get("toolUsePromptTokenCount")
        .is_none_or(|v| v.as_u64() == Some(0));
    let complete = tools_absent && component_output.is_some() && component_output == total_output;
    // Keep the larger known counter for conservative settlement when a provider
    // supplies inconsistent cumulative usage. Never refund from such a report.
    let output_tokens = component_output
        .max(total_output)
        .or(candidate_tokens)
        .and_then(|tokens| u32::try_from(tokens).ok());
    if input_tokens.is_none() && output_tokens.is_none() {
        return None;
    }
    Some(Usage {
        input_tokens,
        output_tokens,
        image_units,
        final_report: complete,
    })
}

fn vision_limits() -> ImageLimits {
    ImageLimits {
        max_images: 1,
        max_bytes: ocr::MAX_BYTES,
        max_edge: ocr::MAX_EDGE,
        max_pixels: ocr::MAX_PIXELS,
        media_types: vec![ImageMediaType::Png, ImageMediaType::Jpeg],
        token_model: ImageTokenModel::GeminiHighResolution,
    }
}

fn catalog_models() -> Vec<ModelSpec> {
    let spec = |id: &str, price_ver: &str, input_m: u64, output_m: u64| ModelSpec {
        provider_id: PROVIDER_ID.into(),
        recipient_id: RECIPIENT_ID.into(),
        model_id: id.into(),
        model_version: Some("2026-12".into()),
        execution: Execution::Remote,
        input_window: 1_000_000,
        output_limit: 8_192,
        image_limits: Some(vision_limits()),
        price_version: Some(price_ver.into()),
        pricing: Some(Pricing {
            input_microusd_per_million: input_m,
            output_microusd_per_million: output_m,
            image_billing: ImageBilling::IncludedInInputTokens,
        }),
        requires_credential: true,
    };
    // Public Gemini API identifiers (independently verified against Google AI API docs,
    // distinct from AGY host labels). Verify account availability before O03.
    vec![
        spec("gemini-4-neon", PRICE_VERSION, 3_000_000, 15_000_000),
        spec("gemini-4-hydrogen", PRICE_VERSION, 1_500_000, 7_500_000),
        spec("gemini-3.8-flash", "2026-12-12-intro", 750_000, 3_750_000),
        spec("gemini-3.5-flash-lite", PRICE_VERSION, 300_000, 2_500_000),
    ]
}

impl Provider for GeminiProvider {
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
