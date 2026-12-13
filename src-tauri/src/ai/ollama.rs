//! Local Ollama vision & text adapter (T38b / R12) behind the common `Provider` port.
//!
//! Security properties:
//! - Strictly literal loopback only (`127.0.0.1` / `[::1]`), zero proxy, zero redirects.
//! - Never trusts model names or cached `/api/tags` alone: verifies BOTH `/api/tags`
//!   (presence, local size, exact pinned digest) AND `/api/show` (capabilities, modelfile,
//!   absence of remote/cloud markers) with bounded response sizes directly before every
//!   authorized inference call.
//! - Rejects unverified models, digest mismatches, remote/cloud proxies, and metadata
//!   read errors fail-closed.
//! - Note: Loopback transport alone does NOT prove the external `ollama` daemon cannot
//!   reach the internet; private notes require OS-level network isolation (e.g. dedicated
//!   network namespace / bubblewrap `--unshare-net` or firewall policy) as documented in
//!   `docs/P4_FOUNDATION.md` and `reports/ARCHITECT.md`.

use std::{fs, path::Path, time::Duration};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use reqwest::header::HeaderMap;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::time::Instant;
use uuid::Uuid;
use zeroize::Zeroizing;

use super::{
    http_stream::{
        MAX_OCR_RESPONSE_BYTES, MAX_TEXT_RESPONSE_BYTES, OCR_JSON_FORMAT_INSTRUCTION, Timeouts,
        append_bounded, build_client, map_http_error, ocr_response_json_schema,
        parse_ocr_transcript_json, race_cancel, read_bounded_body, read_ndjson_stream, run_async,
        validate_endpoint,
    },
    ocr::{self, ImageMediaType, OcrDraft},
    provider::{
        AuthorizedRequest, Cancellation, Estimate, Event, EvidenceContent, Execution, HistoryRole,
        ImageLimits, ImageTokenModel, Input, ModelSpec, Provider, ProviderError, Request,
        StopReason, Usage, estimate_with_pricing,
    },
};

pub const PROVIDER_ID: &str = "ollama";
pub const RECIPIENT_ID: &str = "127.0.0.1";
pub const DEFAULT_BASE_URL: &str = "http://127.0.0.1:11434";
const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(2);
const LOCAL_OLLAMA_TOTAL_TIMEOUT: Duration = Duration::from_secs(180);
const MAX_DISCOVERED_MODELS: usize = 64;
const MAX_TOKEN_FILE_BYTES: u64 = 1024;
pub(crate) const BRIDGE_TOKEN_HEADER: &str = "x-mathnotes-bridge-token";
pub(crate) const BRIDGE_NONCE_HEADER: &str = "x-mathnotes-bridge-nonce";
pub(crate) const BRIDGE_PROOF_HEADER: &str = "x-mathnotes-bridge-proof";
pub(super) const MAX_TAGS_BYTES: usize = 1024 * 1024;
pub(super) const MAX_SHOW_BYTES: usize = 512 * 1024;

/// Per-session secret for mutual authentication with `tools/ocr/isolated-ollama-bridge.py`.
/// Zeroized on drop; never logged or exposed to the frontend.
#[derive(Clone)]
pub struct IsolatedBridgeAuth {
    token: Zeroizing<String>,
}

impl IsolatedBridgeAuth {
    pub fn new(token: impl Into<String>) -> Result<Self, ProviderError> {
        let trimmed = token.into().trim().to_owned();
        if trimmed.len() < 32
            || trimmed.len() > 256
            || !trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(ProviderError::Authentication);
        }
        Ok(Self {
            token: Zeroizing::new(trimmed),
        })
    }

    pub fn from_private_file(path: &Path) -> Result<Self, ProviderError> {
        let meta = fs::symlink_metadata(path).map_err(|_| ProviderError::Authentication)?;
        if !meta.file_type().is_file() || meta.len() > MAX_TOKEN_FILE_BYTES {
            return Err(ProviderError::Authentication);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let current_uid = rustix::process::getuid().as_raw();
            if meta.uid() != current_uid || (meta.mode() & 0o077) != 0 {
                return Err(ProviderError::Authentication);
            }
        }
        let raw = fs::read_to_string(path).map_err(|_| ProviderError::Authentication)?;
        Self::new(raw)
    }

    pub(crate) fn compute_proof(&self, nonce: &str) -> String {
        let msg = format!("mathnotes-isolated-ollama-v1:{nonce}");
        let mac = hmac_sha256(self.token.as_bytes(), msg.as_bytes());
        let mut hex = String::with_capacity(64);
        for byte in mac {
            use std::fmt::Write as _;
            let _ = write!(&mut hex, "{byte:02x}");
        }
        hex
    }

    pub(crate) fn verify_proof(&self, nonce: &str, candidate: &str) -> bool {
        let expected = self.compute_proof(nonce);
        constant_time_eq(expected.as_bytes(), candidate.trim().as_bytes())
    }
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;
    let mut key_block = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let digest = Sha256::digest(key);
        key_block[..32].copy_from_slice(&digest);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut o_key_pad = [0x5cu8; BLOCK_SIZE];
    let mut i_key_pad = [0x36u8; BLOCK_SIZE];
    for idx in 0..BLOCK_SIZE {
        o_key_pad[idx] ^= key_block[idx];
        i_key_pad[idx] ^= key_block[idx];
    }
    let mut inner = Sha256::new();
    inner.update(i_key_pad);
    inner.update(message);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(o_key_pad);
    outer.update(inner_hash);
    let out = outer.finalize();
    let mut bytes = [0u8; 32];
    bytes.copy_from_slice(&out);
    bytes
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn apply_bridge_headers(
    req: reqwest::RequestBuilder,
    auth: Option<&IsolatedBridgeAuth>,
) -> (reqwest::RequestBuilder, Option<String>) {
    let Some(auth) = auth else {
        return (req, None);
    };
    let nonce = Uuid::new_v4().simple().to_string();
    let req = req
        .header(BRIDGE_TOKEN_HEADER, auth.token.as_str())
        .header(BRIDGE_NONCE_HEADER, nonce.as_str());
    (req, Some(nonce))
}

fn verify_bridge_response(
    headers: &HeaderMap,
    auth: Option<&IsolatedBridgeAuth>,
    nonce: Option<&str>,
) -> Result<(), ProviderError> {
    let Some(auth) = auth else {
        return Ok(());
    };
    let nonce = nonce.ok_or(ProviderError::Authentication)?;
    let proof = headers
        .get(BRIDGE_PROOF_HEADER)
        .and_then(|v| v.to_str().ok())
        .ok_or(ProviderError::Authentication)?;
    if !auth.verify_proof(nonce, proof) {
        return Err(ProviderError::Authentication);
    }
    Ok(())
}

pub struct OllamaProvider {
    models: Vec<ModelSpec>,
    base_url: String,
    timeouts: Timeouts,
    bridge_auth: Option<IsolatedBridgeAuth>,
}

impl Default for OllamaProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl OllamaProvider {
    /// Static catalog of recommended local candidates for UI selection/preflight
    /// estimation (no network probe, no automatic downloads). These entries carry
    /// `model_version: None` (unverified) and CANNOT execute inference until
    /// replaced with live-discovered, digest-pinned specs from `discover_loopback`.
    pub fn new() -> Self {
        Self {
            models: default_local_models(),
            base_url: DEFAULT_BASE_URL.to_owned(),
            timeouts: Timeouts {
                total: LOCAL_OLLAMA_TOTAL_TIMEOUT,
                ..Timeouts::default()
            },
            bridge_auth: None,
        }
    }

    pub fn with_models(base_url: String, models: Vec<ModelSpec>) -> Result<Self, ProviderError> {
        Self::with_models_and_auth(base_url, models, None)
    }

    pub fn with_models_and_auth(
        base_url: String,
        models: Vec<ModelSpec>,
        bridge_auth: Option<IsolatedBridgeAuth>,
    ) -> Result<Self, ProviderError> {
        validate_endpoint(
            &format!("{}/api/chat", base_url.trim_end_matches('/')),
            RECIPIENT_ID,
            true,
        )?;
        Ok(Self {
            models,
            base_url,
            timeouts: Timeouts {
                total: LOCAL_OLLAMA_TOTAL_TIMEOUT,
                ..Timeouts::default()
            },
            bridge_auth,
        })
    }

    /// Probes a local loopback Ollama server (`GET /api/tags` + `POST /api/show`)
    /// with bounded body limits, distinguishing text vs vision models, pinning the
    /// exact model digest into `model_version`, and strictly excluding any remote,
    /// cloud-proxied, or unverifiable models fail-closed.
    pub fn discover_loopback(base_url: &str) -> Result<Vec<ModelSpec>, ProviderError> {
        Self::discover_loopback_with_auth(base_url, None)
    }

    pub fn discover_loopback_with_auth(
        base_url: &str,
        bridge_auth: Option<&IsolatedBridgeAuth>,
    ) -> Result<Vec<ModelSpec>, ProviderError> {
        let base = base_url.trim_end_matches('/');
        let tags_url = format!("{base}/api/tags");
        let show_url = format!("{base}/api/show");
        validate_endpoint(&tags_url, RECIPIENT_ID, true)?;
        validate_endpoint(&show_url, RECIPIENT_ID, true)?;
        let auth = bridge_auth.cloned();

        run_async(async move {
            let timeouts = Timeouts {
                connect: DISCOVERY_TIMEOUT,
                chunk: DISCOVERY_TIMEOUT,
                total: Duration::from_secs(5),
            };
            let client = build_client(true, timeouts)?;
            let deadline = Instant::now() + timeouts.total;

            let tags = fetch_tags_bounded(&client, &tags_url, auth.as_ref(), deadline).await?;
            let entries = tags
                .get("models")
                .and_then(Value::as_array)
                .ok_or(ProviderError::MalformedResponse)?;

            let mut discovered = Vec::new();
            for entry in entries.iter().take(MAX_DISCOVERED_MODELS) {
                let Some(name) = entry.get("name").and_then(Value::as_str) else {
                    continue;
                };
                if is_remote_or_cloud_model(name, entry) {
                    continue;
                }
                let Some(digest) = extract_verified_digest(entry) else {
                    continue;
                };
                // Fail-closed: if `/api/show` cannot be read or validated, exclude the model.
                let show_info =
                    match fetch_show_bounded(&client, &show_url, name, auth.as_ref(), deadline)
                        .await
                    {
                        Ok(info) => info,
                        Err(ProviderError::Authentication) => {
                            return Err(ProviderError::Authentication);
                        }
                        Err(_) => continue,
                    };
                if is_remote_or_cloud_model(name, &show_info) {
                    continue;
                }
                let supports_vision = detect_vision_capability(&show_info);
                let input_window = extract_context_length(&show_info).unwrap_or(16_384);
                discovered.push(build_local_spec(
                    name,
                    Some(digest),
                    input_window,
                    supports_vision,
                ));
            }
            Ok(discovered)
        })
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

    fn build_payload(&self, request: &Request, is_thinking: bool) -> Value {
        let mut system_prompt = request.system_policy().instructions().to_owned();
        let mut messages = Vec::<Value>::new();

        match &request.input {
            Input::Explain {
                question,
                history,
                evidence,
            } => {
                messages.push(json!({ "role": "system", "content": system_prompt }));
                for turn in history {
                    let role = match turn.role {
                        HistoryRole::User => "user",
                        HistoryRole::Assistant => "assistant",
                    };
                    messages.push(json!({ "role": role, "content": turn.text }));
                }
                let mut text_parts = Vec::<String>::new();
                let mut images = Vec::<String>::new();
                for item in evidence {
                    match &item.content {
                        EvidenceContent::Text(text) => {
                            text_parts.push(format!("[Materiał {}]\n{}", item.key, text));
                        }
                        EvidenceContent::Image(image) => {
                            images.push(BASE64.encode(image.bytes()));
                        }
                    }
                }
                text_parts.push(question.clone());
                let mut user_msg = json!({
                    "role": "user",
                    "content": text_parts.join("\n\n"),
                });
                if !images.is_empty() {
                    user_msg["images"] = json!(images);
                }
                messages.push(user_msg);
            }
            Input::Transcribe { image } => {
                system_prompt.push('\n');
                system_prompt.push_str(OCR_JSON_FORMAT_INSTRUCTION);
                messages.push(json!({ "role": "system", "content": system_prompt }));
                messages.push(json!({
                    "role": "user",
                    "content": format!(
                        "Przepisz ten przygotowany obraz (schemat {}).",
                        ocr::SCHEMA_VERSION
                    ),
                    "images": [BASE64.encode(image.bytes())],
                }));
            }
        }

        // Local streaming inference only; no tools exposed.
        let is_ocr = matches!(request.input, Input::Transcribe { .. });
        let mut options = json!({
            "num_predict": request.output_cap,
        });
        if is_ocr {
            // Vision models exceed Ollama's default 4096 context once image tokens (~1.3k)
            // and structured output are combined; low non-zero temperature avoids greedy
            // decoding loops. For non-thinking (Instruct) models, repeat_penalty prevents
            // repetition loops on illegible scribbles without disturbing Thinking traces.
            options["num_ctx"] = json!(8_192);
            options["temperature"] = json!(0.2);
            options["top_p"] = json!(0.95);
            if !is_thinking {
                options["repeat_penalty"] = json!(1.15);
            }
        }
        let mut payload = json!({
            "model": request.model_id,
            "messages": messages,
            "stream": true,
            "options": options,
        });
        if is_ocr {
            payload["format"] = ocr_response_json_schema();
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
        if model.execution != Execution::Local || is_cloud_tag(&model.model_id) {
            return Err(ProviderError::InvalidRequest);
        }
        // R12: Refuse inference on unverified models lacking a pinned local digest.
        let expected_digest = model
            .model_version
            .as_deref()
            .filter(|d| valid_digest(d))
            .ok_or(ProviderError::InvalidRequest)?;

        let base = self.base_url.trim_end_matches('/');
        let tags_url = format!("{base}/api/tags");
        let show_url = format!("{base}/api/show");
        let chat_url = format!("{base}/api/chat");
        validate_endpoint(&tags_url, RECIPIENT_ID, true)?;
        validate_endpoint(&show_url, RECIPIENT_ID, true)?;
        validate_endpoint(&chat_url, RECIPIENT_ID, true)?;

        let client = build_client(true, self.timeouts)?;
        let deadline = Instant::now() + self.timeouts.total;

        // R12: Re-verify live model configuration & digest directly before sending
        // any user prompt or image payload to `/api/chat`.
        let needs_vision = matches!(request.input, Input::Transcribe { .. })
            || matches!(
                &request.input,
                Input::Explain { evidence, .. }
                    if evidence.iter().any(|e| matches!(e.content, EvidenceContent::Image(_)))
            );
        let is_thinking = race_cancel(
            cancel,
            verify_local_model_live(
                &client,
                &tags_url,
                &show_url,
                &model.model_id,
                expected_digest,
                needs_vision,
                self.bridge_auth.as_ref(),
                deadline,
            ),
        )
        .await??;

        let payload = self.build_payload(request, is_thinking);

        // Final check directly before inference HTTP I/O; emit Started before transmitting (R06).
        cancel.check()?;
        emit(Event::Started);

        let (chat_req, chat_nonce) = apply_bridge_headers(
            client.post(&chat_url).json(&payload),
            self.bridge_auth.as_ref(),
        );
        let send_fut = chat_req.send();
        let response = race_cancel(cancel, tokio::time::timeout_at(deadline, send_fut))
            .await?
            .map_err(|_| ProviderError::Transport)?
            .map_err(|_| ProviderError::Transport)?;

        let status = response.status();
        let headers = response.headers().clone();
        verify_bridge_response(&headers, self.bridge_auth.as_ref(), chat_nonce.as_deref())?;
        if status == reqwest::StatusCode::NOT_FOUND {
            return Err(ProviderError::UnknownModel);
        }
        if !status.is_success() {
            return Err(map_http_error(status, &headers, response, deadline).await);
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
            read_ndjson_stream(response, cancel, deadline, self.timeouts.chunk, |line| {
                let value: Value =
                    serde_json::from_str(line).map_err(|_| ProviderError::MalformedResponse)?;
                if let Some(err_msg) = value.get("error").and_then(Value::as_str) {
                    let lower = err_msg.to_ascii_lowercase();
                    if lower.contains("not found") || lower.contains("pull") {
                        return Err(ProviderError::UnknownModel);
                    }
                    return Err(if saw_delta {
                        ProviderError::IncompleteResponse
                    } else {
                        ProviderError::Transport
                    });
                }
                if let Some(text) = value.pointer("/message/content").and_then(Value::as_str)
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
                if value.get("done").and_then(Value::as_bool) == Some(true) {
                    let input_tokens = value
                        .get("prompt_eval_count")
                        .and_then(Value::as_u64)
                        .and_then(|v| u32::try_from(v).ok());
                    let output_tokens = value
                        .get("eval_count")
                        .and_then(Value::as_u64)
                        .and_then(|v| u32::try_from(v).ok());
                    if input_tokens.is_some() || output_tokens.is_some() {
                        final_usage = Some(Usage {
                            input_tokens,
                            output_tokens,
                            image_units: estimate.image_units,
                            final_report: true,
                        });
                    }
                    let done_reason = value
                        .get("done_reason")
                        .and_then(Value::as_str)
                        .unwrap_or("stop");
                    stop_reason = Some(match done_reason {
                        "length" => StopReason::OutputLimit,
                        _ => StopReason::Complete,
                    });
                    return Ok(false);
                }
                Ok(true)
            })
            .await;

        stream_result?;
        let reason = stop_reason.ok_or(if saw_delta {
            ProviderError::IncompleteResponse
        } else {
            ProviderError::MalformedResponse
        })?;

        if is_ocr && reason == StopReason::Complete {
            let transcript = parse_ocr_transcript_json(&ocr_buffer)?;
            let draft = OcrDraft::bind(transcript, authorized, model)
                .ok_or(ProviderError::MalformedResponse)?;
            cancel.check()?;
            emit(Event::OcrDraft(draft));
        }

        if let Some(usage) = final_usage {
            emit(Event::Usage(usage));
        }
        cancel.check()?;
        Ok(reason)
    }
}

async fn fetch_tags_bounded(
    client: &reqwest::Client,
    tags_url: &str,
    bridge_auth: Option<&IsolatedBridgeAuth>,
    deadline: Instant,
) -> Result<Value, ProviderError> {
    let (req, nonce) = apply_bridge_headers(client.get(tags_url), bridge_auth);
    let resp = tokio::time::timeout_at(deadline, req.send())
        .await
        .map_err(|_| ProviderError::Transport)?
        .map_err(|_| ProviderError::Transport)?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED
        || resp.status() == reqwest::StatusCode::FORBIDDEN
    {
        return Err(ProviderError::Authentication);
    }
    verify_bridge_response(resp.headers(), bridge_auth, nonce.as_deref())?;
    if !resp.status().is_success() {
        return Err(ProviderError::Transport);
    }
    let body = read_bounded_body(resp, deadline, MAX_TAGS_BYTES).await?;
    serde_json::from_slice(&body).map_err(|_| ProviderError::MalformedResponse)
}

async fn fetch_show_bounded(
    client: &reqwest::Client,
    show_url: &str,
    model_name: &str,
    bridge_auth: Option<&IsolatedBridgeAuth>,
    deadline: Instant,
) -> Result<Value, ProviderError> {
    let (req, nonce) = apply_bridge_headers(
        client.post(show_url).json(&json!({ "name": model_name })),
        bridge_auth,
    );
    let resp = tokio::time::timeout_at(deadline, req.send())
        .await
        .map_err(|_| ProviderError::Transport)?
        .map_err(|_| ProviderError::Transport)?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED
        || resp.status() == reqwest::StatusCode::FORBIDDEN
    {
        return Err(ProviderError::Authentication);
    }
    verify_bridge_response(resp.headers(), bridge_auth, nonce.as_deref())?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(ProviderError::UnknownModel);
    }
    if !resp.status().is_success() {
        return Err(ProviderError::Transport);
    }
    let body = read_bounded_body(resp, deadline, MAX_SHOW_BYTES).await?;
    serde_json::from_slice(&body).map_err(|_| ProviderError::MalformedResponse)
}

#[allow(clippy::too_many_arguments)]
async fn verify_local_model_live(
    client: &reqwest::Client,
    tags_url: &str,
    show_url: &str,
    model_id: &str,
    expected_digest: &str,
    needs_vision: bool,
    bridge_auth: Option<&IsolatedBridgeAuth>,
    deadline: Instant,
) -> Result<bool, ProviderError> {
    let tags = fetch_tags_bounded(client, tags_url, bridge_auth, deadline).await?;
    let entries = tags
        .get("models")
        .and_then(Value::as_array)
        .ok_or(ProviderError::MalformedResponse)?;
    let entry = entries
        .iter()
        .find(|item| item.get("name").and_then(Value::as_str) == Some(model_id))
        .ok_or(ProviderError::UnknownModel)?;
    if is_remote_or_cloud_model(model_id, entry) {
        return Err(ProviderError::InvalidRequest);
    }
    let current_digest = extract_verified_digest(entry).ok_or(ProviderError::InvalidRequest)?;
    if current_digest != expected_digest {
        return Err(ProviderError::InvalidRequest);
    }
    let show = fetch_show_bounded(client, show_url, model_id, bridge_auth, deadline).await?;
    if is_remote_or_cloud_model(model_id, &show) {
        return Err(ProviderError::InvalidRequest);
    }
    if needs_vision && !detect_vision_capability(&show) {
        return Err(ProviderError::UnsupportedImage);
    }
    Ok(detect_thinking_capability(&show))
}

fn detect_thinking_capability(show: &Value) -> bool {
    show.get("capabilities")
        .and_then(Value::as_array)
        .is_some_and(|caps| {
            caps.iter().any(|c| {
                c.as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case("thinking"))
            })
        })
}

fn valid_digest(digest: &str) -> bool {
    let hex = digest.strip_prefix("sha256:").unwrap_or(digest);
    hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

fn extract_verified_digest(entry: &Value) -> Option<String> {
    let digest = entry.get("digest")?.as_str()?.trim();
    valid_digest(digest).then(|| digest.to_owned())
}

/// Rejects any Ollama model that proxies inference to a remote/cloud host or
/// lacks verified local weights.
pub(crate) fn is_remote_or_cloud_model(name: &str, meta: &Value) -> bool {
    if is_cloud_tag(name) {
        return true;
    }
    if meta
        .get("remote_host")
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty())
    {
        return true;
    }
    if meta
        .get("remote_model")
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty())
    {
        return true;
    }
    if meta.get("size").and_then(Value::as_u64) == Some(0) {
        return true;
    }
    if let Some(modelfile) = meta.get("modelfile").and_then(Value::as_str) {
        for line in modelfile.lines() {
            let trimmed = line.trim();
            if let Some((directive, rest)) = trimmed.split_once(char::is_whitespace)
                && directive.eq_ignore_ascii_case("FROM")
            {
                let target = rest.trim().to_ascii_lowercase();
                if target.starts_with("http://")
                    || target.starts_with("https://")
                    || target.contains("ollama.com")
                    || target.ends_with(":cloud")
                    || target.contains("-cloud")
                {
                    return true;
                }
            }
        }
    }
    false
}

fn is_cloud_tag(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(":cloud") || lower.contains("-cloud")
}

fn detect_vision_capability(show: &Value) -> bool {
    if let Some(caps) = show.get("capabilities").and_then(Value::as_array)
        && caps
            .iter()
            .any(|c| c.as_str().is_some_and(|s| s.eq_ignore_ascii_case("vision")))
    {
        return true;
    }
    if show
        .get("projector_info")
        .and_then(Value::as_object)
        .is_some_and(|obj| !obj.is_empty())
    {
        return true;
    }
    if let Some(info) = show.get("model_info").and_then(Value::as_object)
        && info.keys().any(|k| k.contains("vision."))
    {
        return true;
    }
    false
}

fn extract_context_length(show: &Value) -> Option<u32> {
    let info = show.get("model_info")?.as_object()?;
    for (key, value) in info {
        if key.ends_with(".context_length")
            && let Some(n) = value.as_u64()
        {
            return Some(n.min(u64::from(u32::MAX)) as u32);
        }
    }
    None
}

fn vision_limits() -> ImageLimits {
    ImageLimits {
        max_images: 1,
        max_bytes: ocr::MAX_BYTES,
        max_edge: ocr::MAX_EDGE,
        max_pixels: ocr::MAX_PIXELS,
        media_types: vec![ImageMediaType::Png, ImageMediaType::Jpeg],
        token_model: ImageTokenModel::LocalPatches28,
    }
}

fn build_local_spec(
    model_id: &str,
    verified_digest: Option<String>,
    input_window: u32,
    supports_vision: bool,
) -> ModelSpec {
    ModelSpec {
        provider_id: PROVIDER_ID.into(),
        recipient_id: RECIPIENT_ID.into(),
        model_id: model_id.into(),
        model_version: verified_digest,
        execution: Execution::Local,
        input_window,
        output_limit: 6_144,
        image_limits: supports_vision.then(vision_limits),
        price_version: Some("local-free".into()),
        pricing: None,
        requires_credential: false,
    }
}

fn default_local_models() -> Vec<ModelSpec> {
    // Candidate local vision models sized for AMD Radeon 16 GB VRAM / 32 GB RAM.
    // `model_version: None` marks them as unverified static recommendations so
    // inference is strictly blocked until live discovery verifies their local digest.
    vec![
        build_local_spec("qwen3-vl:8b-instruct", None, 32_768, true),
        build_local_spec("qwen2.5vl:7b", None, 32_768, true),
        build_local_spec("qwen3-vl:8b", None, 32_768, true),
        build_local_spec("llama3.2-vision:11b", None, 16_384, true),
    ]
}

impl Provider for OllamaProvider {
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
