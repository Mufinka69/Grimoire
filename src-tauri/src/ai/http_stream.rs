use std::{future::Future, pin::pin, task::Poll, time::Duration};

use reqwest::{Client, Response, StatusCode, header::HeaderMap, redirect::Policy};
use serde::Deserialize;

use super::{
    ocr::{Block, PixelRect, Transcript, Uncertainty},
    provider::{Cancellation, ProviderError},
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const CHUNK_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_SSE_EVENT_BYTES: usize = 1024 * 1024;
const MAX_ERROR_BODY_BYTES: usize = 16 * 1024;

pub(super) const OCR_JSON_FORMAT_INSTRUCTION: &str = r#"Zwróć wyłącznie poprawny obiekt JSON (bez dodatkowego komentarza) o strukturze:
{"blocks":[{"kind":"text"|"math"|"illegible","content":"..."}],"uncertainties":[{"label":"...","blockIndex":0,"bounds":{"x":0,"y":0,"width":10,"height":10}}]}.
Pole blockIndex i bounds mogą być pominięte lub null, jeśli nie dotyczą konkretnego bloku lub prostokąta. Zachowaj dokładnie oryginalną notację, polskie znaki oraz błędy matematyczne autora bez samowolnego poprawiania."#;

pub(super) struct SseEvent {
    pub event: Option<String>,
    pub data: String,
}

pub(super) fn build_client(allow_loopback_http: bool) -> Result<Client, ProviderError> {
    let mut builder = Client::builder()
        .redirect(Policy::none())
        .connect_timeout(CONNECT_TIMEOUT)
        .https_only(!allow_loopback_http);
    if allow_loopback_http {
        builder = builder.no_proxy();
    }
    builder.build().map_err(|_| ProviderError::Transport)
}

pub(super) fn validate_endpoint(
    url: &str,
    expected_host: &str,
    allow_loopback_http: bool,
) -> Result<(), ProviderError> {
    if url.contains('@') || url.contains('\r') || url.contains('\n') {
        return Err(ProviderError::InvalidRequest);
    }
    if let Some(rest) = url.strip_prefix("https://") {
        let host = rest.split('/').next().unwrap_or("");
        if host == expected_host {
            return Ok(());
        }
        return Err(ProviderError::InvalidRequest);
    }
    if allow_loopback_http && let Some(rest) = url.strip_prefix("http://") {
        let authority = rest.split('/').next().unwrap_or("");
        if authority.starts_with("127.0.0.1:") || authority.starts_with("[::1]:") {
            return Ok(());
        }
    }
    Err(ProviderError::InvalidRequest)
}

pub(super) fn parse_retry_after(headers: &HeaderMap) -> Option<u32> {
    headers
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .and_then(|text| text.trim().parse::<u32>().ok())
}

pub(super) async fn map_http_error(
    status: StatusCode,
    headers: &HeaderMap,
    response: Response,
) -> ProviderError {
    if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        return ProviderError::Authentication;
    }
    if status == StatusCode::TOO_MANY_REQUESTS {
        return ProviderError::RateLimited {
            retry_after_seconds: parse_retry_after(headers),
        };
    }
    if status.is_redirection() || status.is_server_error() {
        return ProviderError::Transport;
    }
    let body = read_bounded_error_body(response).await.to_ascii_lowercase();
    if status == StatusCode::PAYLOAD_TOO_LARGE
        || body.contains("context_length")
        || body.contains("maximum context")
        || body.contains("prompt is too long")
        || body.contains("too many tokens")
    {
        return ProviderError::ContextLimit;
    }
    if body.contains("image") && (body.contains("unsupported") || body.contains("media_type")) {
        return ProviderError::UnsupportedImage;
    }
    if body.contains("image") && (body.contains("too large") || body.contains("dimension")) {
        return ProviderError::ImageLimit;
    }
    if status.is_client_error() {
        return ProviderError::InvalidRequest;
    }
    ProviderError::Transport
}

async fn read_bounded_error_body(mut response: Response) -> String {
    let mut bytes = Vec::new();
    while bytes.len() < MAX_ERROR_BODY_BYTES {
        match tokio::time::timeout(Duration::from_secs(5), response.chunk()).await {
            Ok(Ok(Some(chunk))) => {
                let take = (MAX_ERROR_BODY_BYTES - bytes.len()).min(chunk.len());
                bytes.extend_from_slice(&chunk[..take]);
                if take < chunk.len() {
                    break;
                }
            }
            _ => break,
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

pub(super) async fn race_cancel<T, F: Future<Output = T>>(
    cancel: &Cancellation,
    future: F,
) -> Result<T, ProviderError> {
    if cancel.is_cancelled() {
        return Err(ProviderError::Cancelled);
    }
    let mut cancelled = pin!(cancel.cancelled());
    let mut future = pin!(future);
    std::future::poll_fn(|cx| {
        if cancelled.as_mut().poll(cx).is_ready() {
            return Poll::Ready(Err(ProviderError::Cancelled));
        }
        match future.as_mut().poll(cx) {
            Poll::Ready(value) => Poll::Ready(Ok(value)),
            Poll::Pending => Poll::Pending,
        }
    })
    .await
}

pub(super) async fn read_sse_stream<F>(
    mut response: Response,
    cancel: &Cancellation,
    mut on_event: F,
) -> Result<(), ProviderError>
where
    F: FnMut(SseEvent) -> Result<bool, ProviderError>,
{
    let mut buffer = Vec::<u8>::new();
    let mut saw_any_frame = false;

    loop {
        cancel.check()?;
        let next = race_cancel(
            cancel,
            tokio::time::timeout(CHUNK_TIMEOUT, response.chunk()),
        )
        .await?;
        let chunk = match next {
            Ok(Ok(Some(bytes))) => bytes,
            Ok(Ok(None)) => break,
            Ok(Err(_)) | Err(_) => {
                return Err(if saw_any_frame {
                    ProviderError::IncompleteResponse
                } else {
                    ProviderError::Transport
                });
            }
        };
        if buffer.len().saturating_add(chunk.len()) > MAX_SSE_EVENT_BYTES {
            return Err(ProviderError::MalformedResponse);
        }
        buffer.extend_from_slice(&chunk);

        while let Some((end, sep_len)) = find_sse_delimiter(&buffer) {
            let raw = buffer.drain(..end + sep_len).collect::<Vec<u8>>();
            let frame =
                std::str::from_utf8(&raw[..end]).map_err(|_| ProviderError::MalformedResponse)?;
            if let Some(event) = parse_sse_frame(frame) {
                saw_any_frame = true;
                cancel.check()?;
                let keep_going = on_event(event)?;
                if !keep_going {
                    return Ok(());
                }
            }
        }
    }

    if !buffer.is_empty() {
        let frame = std::str::from_utf8(&buffer).map_err(|_| ProviderError::MalformedResponse)?;
        if let Some(event) = parse_sse_frame(frame) {
            cancel.check()?;
            let _ = on_event(event)?;
        }
    }
    Ok(())
}

fn find_sse_delimiter(buf: &[u8]) -> Option<(usize, usize)> {
    for idx in 0..buf.len() {
        if idx + 1 < buf.len() && buf[idx] == b'\n' && buf[idx + 1] == b'\n' {
            return Some((idx, 2));
        }
        if idx + 3 < buf.len()
            && buf[idx] == b'\r'
            && buf[idx + 1] == b'\n'
            && buf[idx + 2] == b'\r'
            && buf[idx + 3] == b'\n'
        {
            return Some((idx, 4));
        }
    }
    None
}

fn parse_sse_frame(frame: &str) -> Option<SseEvent> {
    let mut event_name: Option<String> = None;
    let mut data_lines = Vec::new();
    for raw_line in frame.lines() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line.is_empty() || line.starts_with(':') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("event:") {
            event_name = Some(rest.trim().to_owned());
        } else if let Some(rest) = line.strip_prefix("data:") {
            let value = rest.strip_prefix(' ').unwrap_or(rest);
            data_lines.push(value);
        }
    }
    if data_lines.is_empty() {
        return None;
    }
    Some(SseEvent {
        event: event_name,
        data: data_lines.join("\n"),
    })
}

pub(super) fn run_async<T, F>(future: F) -> Result<T, ProviderError>
where
    F: std::future::Future<Output = Result<T, ProviderError>>,
{
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err(ProviderError::Transport);
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| ProviderError::Transport)?;
    rt.block_on(future)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawOcrTranscript {
    #[serde(default)]
    blocks: Vec<RawOcrBlock>,
    #[serde(default)]
    uncertainties: Vec<RawOcrUncertainty>,
}

#[derive(Deserialize)]
struct RawOcrBlock {
    kind: String,
    content: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawOcrUncertainty {
    label: String,
    #[serde(default)]
    block_index: Option<usize>,
    #[serde(default)]
    bounds: Option<RawPixelRect>,
}

#[derive(Deserialize)]
struct RawPixelRect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

/// Parses provider OCR JSON (stripping optional markdown code fences) into a
/// `Transcript` ready for strict validation by `OcrDraft::bind`.
pub(super) fn parse_ocr_transcript_json(raw: &str) -> Result<Transcript, ProviderError> {
    let trimmed = raw.trim();
    let json_str = if let Some(rest) = trimmed.strip_prefix("```") {
        let rest = rest
            .strip_prefix("json")
            .or_else(|| rest.strip_prefix("JSON"))
            .unwrap_or(rest);
        let rest = rest.trim_start_matches(['\r', '\n']);
        rest.strip_suffix("```").unwrap_or(rest).trim()
    } else {
        trimmed
    };
    let parsed: RawOcrTranscript =
        serde_json::from_str(json_str).map_err(|_| ProviderError::MalformedResponse)?;
    let mut blocks = Vec::with_capacity(parsed.blocks.len());
    for block in parsed.blocks {
        let mapped = match block.kind.as_str() {
            "text" => Block::Text(block.content),
            "math" => Block::Math(block.content),
            "illegible" => Block::Illegible(block.content),
            _ => return Err(ProviderError::MalformedResponse),
        };
        blocks.push(mapped);
    }
    let uncertainties = parsed
        .uncertainties
        .into_iter()
        .map(|u| Uncertainty {
            label: u.label,
            block_index: u.block_index,
            bounds: u.bounds.map(|r| PixelRect {
                x: r.x,
                y: r.y,
                width: r.width,
                height: r.height,
            }),
        })
        .collect();
    Ok(Transcript {
        blocks,
        uncertainties,
    })
}
