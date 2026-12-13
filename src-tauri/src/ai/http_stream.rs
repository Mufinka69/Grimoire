use std::{future::Future, net::IpAddr, pin::pin, task::Poll, time::Duration};

use reqwest::{Client, Response, StatusCode, Url, header::HeaderMap, redirect::Policy};
use serde::Deserialize;
use tokio::time::Instant;

use super::{
    ocr::{self, Block, PixelRect, Transcript, Uncertainty},
    provider::{Cancellation, ProviderError},
};

pub(super) const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
pub(super) const DEFAULT_CHUNK_TIMEOUT: Duration = Duration::from_secs(60);
pub(super) const DEFAULT_TOTAL_TIMEOUT: Duration = Duration::from_secs(90);

pub(super) const MAX_SSE_EVENT_BYTES: usize = 1024 * 1024;
pub(super) const MAX_SSE_EVENTS: usize = 8_192;
pub(super) const MAX_STREAM_BYTES: usize = 4 * 1024 * 1024;
pub(super) const MAX_OCR_RESPONSE_BYTES: usize = ocr::MAX_TRANSCRIPT_BYTES;
pub(super) const MAX_TEXT_RESPONSE_BYTES: usize = 512 * 1024;
const MAX_ERROR_BODY_BYTES: usize = 16 * 1024;
const ERROR_BODY_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy)]
pub(super) struct Timeouts {
    pub connect: Duration,
    pub chunk: Duration,
    pub total: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            connect: DEFAULT_CONNECT_TIMEOUT,
            chunk: DEFAULT_CHUNK_TIMEOUT,
            total: DEFAULT_TOTAL_TIMEOUT,
        }
    }
}

pub(super) const OCR_JSON_FORMAT_INSTRUCTION: &str = r#"Zwróć wyłącznie poprawny obiekt JSON (bez dodatkowego komentarza i bez znaczników markdown) o strukturze:
{"blocks":[{"kind":"text"|"math"|"illegible","content":"..."}],"uncertainties":[{"label":"...","blockIndex":0,"bounds":{"x":0,"y":0,"width":10,"height":10}}]}.
Pole blockIndex i bounds mogą być pominięte lub null, jeśli nie dotyczą konkretnego bloku lub prostokąta.
Zasady składni LaTeX zgodnej z podglądem KaTeX:
1) W blokach "math" zapisuj wyłącznie czysty LaTeX BEZ zewnętrznych ani wewnętrznych znaków $, $$, \[ ani \].
2) Tabele matematyczne zapisuj ZAWSZE jako \begin{array}{|c|c|...}\hline ... \\ \hline \end{array} w bloku "math" (NIGDY nie używaj \begin{tabular}, \begin{table} ani znaków $ lub $$ wewnątrz komórek tabeli). Zachowaj dokładnie wszystkie nagłówki kolumn i znaki nierówności (<, >, \le, \ge, \ne).
3) Macierze zapisuj przez \begin{pmatrix}...\end{pmatrix}, \begin{bmatrix}...\end{bmatrix} lub \begin{vmatrix}...\end{vmatrix}.
4) Funkcje przedziałowe i układy równań zapisuj przez \begin{cases}...\end{cases} lub \begin{aligned}...\end{aligned}.
5) Całki, sumy, granice, ułamki i indeksy zapisuj w standardowym LaTeX: \int_{a}^{b} ... \, dx, \sum_{k=1}^{n}, \lim_{n \to \infty}, \frac{a}{b}, a_{n}, x^{2}, \sqrt{...}, \mathbb{R}, \cancel{...}.
6) Polski tekst: zdania umieszczaj w blokach "text" (UTF-8 NFC, zachowaj też zdania pod wzorem lub tabelą); polskie słowa wewnątrz bloków "math" (np. nagłówki tabel, "dla", "lub", "oraz", "czyli", "maleje", "rośnie") ZAWSZE otaczaj poleceniem \text{...} (NIGDY nie używaj \mbox{...} ani gołych polskich znaków w trybie matematycznym).
7) W blokach "illegible" oraz w polu "label" wpisuj wyłącznie krótki opis tekstowy po polsku bez poleceń LaTeX. Zachowaj dokładnie błędy matematyczne autora bez samowolnego poprawiania i nie zgaduj zamazanych symboli."#;

/// JSON Schema enforced via Ollama structured outputs (`format: <schema>`) so
/// grammar-constrained decoding guarantees valid `RawOcrTranscript` keys and
/// block kinds (`text`, `math`, `illegible`) without markdown fences.
pub(super) fn ocr_response_json_schema() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "required": ["blocks", "uncertainties"],
        "additionalProperties": false,
        "properties": {
            "blocks": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["kind", "content"],
                    "additionalProperties": false,
                    "properties": {
                        "kind": { "type": "string", "enum": ["text", "math", "illegible"] },
                        "content": { "type": "string" }
                    }
                }
            },
            "uncertainties": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["label"],
                    "additionalProperties": false,
                    "properties": {
                        "label": { "type": "string" },
                        "blockIndex": { "type": ["integer", "null"], "minimum": 0 },
                        "bounds": {
                            "type": ["object", "null"],
                            "required": ["x", "y", "width", "height"],
                            "additionalProperties": false,
                            "properties": {
                                "x": { "type": "integer", "minimum": 0 },
                                "y": { "type": "integer", "minimum": 0 },
                                "width": { "type": "integer", "minimum": 1 },
                                "height": { "type": "integer", "minimum": 1 }
                            }
                        }
                    }
                }
            }
        }
    })
}

pub(super) struct SseEvent {
    pub event: Option<String>,
    pub data: String,
}

/// Builds a hardened HTTP client for provider adapters:
/// - No redirects (`Policy::none()`),
/// - No system proxy (`no_proxy()`), so `HTTP_PROXY`/`HTTPS_PROXY` cannot divert
///   credentials or local loopback traffic to an unapproved third party,
/// - No automatic retries,
/// - Strict `https_only(true)` outside loopback tests/local Ollama,
/// - Explicit connect timeout (paired with total deadline on every await).
pub(super) fn build_client(
    allow_loopback_http: bool,
    timeouts: Timeouts,
) -> Result<Client, ProviderError> {
    Client::builder()
        .redirect(Policy::none())
        .no_proxy()
        .retry(reqwest::retry::never())
        .connect_timeout(timeouts.connect)
        .https_only(!allow_loopback_http)
        .build()
        .map_err(|_| ProviderError::Transport)
}

/// Validates an endpoint URL using the standard `url` parser (`reqwest::Url`):
/// - Rejects control characters, credentials (`username`/`password`), and fragments.
/// - Production remote endpoints require `https`, exact `expected_host`, and default
///   HTTPS port (`None` or `443`).
/// - Loopback HTTP endpoints (tests and local Ollama) require `http`, a literal
///   loopback IP (`127.0.0.1` or `[::1]`, never `localhost` DNS or LAN/WAN IPs),
///   and an explicit port.
pub(super) fn validate_endpoint(
    raw_url: &str,
    expected_host: &str,
    allow_loopback_http: bool,
) -> Result<Url, ProviderError> {
    if raw_url.is_empty() || raw_url.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(ProviderError::InvalidRequest);
    }
    let url = Url::parse(raw_url).map_err(|_| ProviderError::InvalidRequest)?;
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err(ProviderError::InvalidRequest);
    }
    match url.scheme() {
        "https" if !allow_loopback_http => {
            if url.host_str() != Some(expected_host) {
                return Err(ProviderError::InvalidRequest);
            }
            if !matches!(url.port(), None | Some(443)) {
                return Err(ProviderError::InvalidRequest);
            }
            Ok(url)
        }
        "http" if allow_loopback_http => {
            let host_str = url.host_str().ok_or(ProviderError::InvalidRequest)?;
            let ip: IpAddr = host_str
                .trim_start_matches('[')
                .trim_end_matches(']')
                .parse()
                .map_err(|_| ProviderError::InvalidRequest)?;
            if !ip.is_loopback() || url.port().is_none() {
                return Err(ProviderError::InvalidRequest);
            }
            Ok(url)
        }
        _ => Err(ProviderError::InvalidRequest),
    }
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
    deadline: Instant,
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
    let body = read_bounded_error_body(response, deadline)
        .await
        .to_ascii_lowercase();
    if status == StatusCode::PAYLOAD_TOO_LARGE
        || body.contains("context_length")
        || body.contains("maximum context")
        || body.contains("prompt is too long")
        || body.contains("too many tokens")
        || body.contains("exceeds the maximum number of tokens")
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

async fn read_bounded_error_body(mut response: Response, deadline: Instant) -> String {
    let mut bytes = Vec::new();
    let cap_deadline = deadline.min(Instant::now() + ERROR_BODY_TIMEOUT);
    while bytes.len() < MAX_ERROR_BODY_BYTES {
        match tokio::time::timeout_at(cap_deadline, response.chunk()).await {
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

/// Reads an entire HTTP response body strictly bounded by `max_bytes` and `deadline`.
/// Fails closed with `MalformedResponse` if the body exceeds `max_bytes`.
pub(super) async fn read_bounded_body(
    mut response: Response,
    deadline: Instant,
    max_bytes: usize,
) -> Result<Vec<u8>, ProviderError> {
    let mut bytes = Vec::new();
    loop {
        let next = tokio::time::timeout_at(deadline, response.chunk())
            .await
            .map_err(|_| ProviderError::Transport)?
            .map_err(|_| ProviderError::Transport)?;
        let Some(chunk) = next else {
            break;
        };
        if bytes.len().saturating_add(chunk.len()) > max_bytes {
            return Err(ProviderError::MalformedResponse);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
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

/// Appends a text delta to a bounded buffer, failing with `MalformedResponse`
/// before allocating beyond `max_bytes`.
pub(super) fn append_bounded(
    buf: &mut String,
    delta: &str,
    max_bytes: usize,
) -> Result<(), ProviderError> {
    if buf.len().saturating_add(delta.len()) > max_bytes {
        return Err(ProviderError::MalformedResponse);
    }
    buf.push_str(delta);
    Ok(())
}

/// Reads an SSE stream with per-chunk timeout, total request deadline, total byte
/// cap (`MAX_STREAM_BYTES`), single-event byte cap (`MAX_SSE_EVENT_BYTES`), and
/// event count cap (`MAX_SSE_EVENTS`).
pub(super) async fn read_sse_stream<F>(
    mut response: Response,
    cancel: &Cancellation,
    deadline: Instant,
    chunk_timeout: Duration,
    mut on_event: F,
) -> Result<(), ProviderError>
where
    F: FnMut(SseEvent) -> Result<bool, ProviderError>,
{
    let mut buffer = Vec::<u8>::new();
    let mut saw_any_frame = false;
    let mut total_bytes: usize = 0;
    let mut event_count: usize = 0;

    loop {
        cancel.check()?;
        let step_deadline = deadline.min(Instant::now() + chunk_timeout);
        let next = race_cancel(
            cancel,
            tokio::time::timeout_at(step_deadline, response.chunk()),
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
        total_bytes = total_bytes.saturating_add(chunk.len());
        if total_bytes > MAX_STREAM_BYTES
            || buffer.len().saturating_add(chunk.len()) > MAX_SSE_EVENT_BYTES
        {
            return Err(ProviderError::MalformedResponse);
        }
        buffer.extend_from_slice(&chunk);

        while let Some((end, sep_len)) = find_sse_delimiter(&buffer) {
            let raw = buffer.drain(..end + sep_len).collect::<Vec<u8>>();
            let frame =
                std::str::from_utf8(&raw[..end]).map_err(|_| ProviderError::MalformedResponse)?;
            if let Some(event) = parse_sse_frame(frame) {
                saw_any_frame = true;
                event_count += 1;
                if event_count > MAX_SSE_EVENTS {
                    return Err(ProviderError::MalformedResponse);
                }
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
            event_count += 1;
            if event_count > MAX_SSE_EVENTS {
                return Err(ProviderError::MalformedResponse);
            }
            cancel.check()?;
            let _ = on_event(event)?;
        }
    }
    Ok(())
}

/// Reads an NDJSON stream (used by Ollama `/api/chat`) under the exact same
/// deadline, byte cap, and line/event count cap as SSE.
pub(super) async fn read_ndjson_stream<F>(
    mut response: Response,
    cancel: &Cancellation,
    deadline: Instant,
    chunk_timeout: Duration,
    mut on_line: F,
) -> Result<(), ProviderError>
where
    F: FnMut(&str) -> Result<bool, ProviderError>,
{
    let mut buffer = Vec::<u8>::new();
    let mut saw_any_line = false;
    let mut total_bytes: usize = 0;
    let mut line_count: usize = 0;

    loop {
        cancel.check()?;
        let step_deadline = deadline.min(Instant::now() + chunk_timeout);
        let next = race_cancel(
            cancel,
            tokio::time::timeout_at(step_deadline, response.chunk()),
        )
        .await?;
        let chunk = match next {
            Ok(Ok(Some(bytes))) => bytes,
            Ok(Ok(None)) => break,
            Ok(Err(_)) | Err(_) => {
                return Err(if saw_any_line {
                    ProviderError::IncompleteResponse
                } else {
                    ProviderError::Transport
                });
            }
        };
        total_bytes = total_bytes.saturating_add(chunk.len());
        if total_bytes > MAX_STREAM_BYTES
            || buffer.len().saturating_add(chunk.len()) > MAX_SSE_EVENT_BYTES
        {
            return Err(ProviderError::MalformedResponse);
        }
        buffer.extend_from_slice(&chunk);

        while let Some(pos) = buffer.iter().position(|&b| b == b'\n') {
            let raw = buffer.drain(..=pos).collect::<Vec<u8>>();
            let line = std::str::from_utf8(&raw[..pos])
                .map_err(|_| ProviderError::MalformedResponse)?
                .trim();
            if line.is_empty() {
                continue;
            }
            saw_any_line = true;
            line_count += 1;
            if line_count > MAX_SSE_EVENTS {
                return Err(ProviderError::MalformedResponse);
            }
            cancel.check()?;
            if !on_line(line)? {
                return Ok(());
            }
        }
    }

    if !buffer.is_empty() {
        let line = std::str::from_utf8(&buffer)
            .map_err(|_| ProviderError::MalformedResponse)?
            .trim();
        if !line.is_empty() {
            line_count += 1;
            if line_count > MAX_SSE_EVENTS {
                return Err(ProviderError::MalformedResponse);
            }
            cancel.check()?;
            let _ = on_line(line)?;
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
/// `Transcript` with strict size and block/uncertainty count bounds prior to
/// provenance & pixel-rect validation in `OcrDraft::bind`.
pub(super) fn parse_ocr_transcript_json(raw: &str) -> Result<Transcript, ProviderError> {
    if raw.len() > MAX_OCR_RESPONSE_BYTES {
        return Err(ProviderError::MalformedResponse);
    }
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
    if parsed.blocks.len() > ocr::MAX_BLOCKS || parsed.uncertainties.len() > ocr::MAX_UNCERTAINTIES
    {
        return Err(ProviderError::MalformedResponse);
    }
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
