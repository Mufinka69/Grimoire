//! Native IPC commands for T30 OCR image preparation, model catalog, local
//! preflight estimation and consent-gated local/cloud OCR pipelines.

use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
    time::Instant,
};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use uuid::Uuid;

use crate::{library_commands, storage};

use super::{
    anthropic::AnthropicProvider,
    chat::{Chat, CostKind, Failure, Status},
    context::{PreparedOcr, Target},
    gemini::GeminiProvider,
    ocr::{Block, Image, ImageError, ImageMediaType, ImagePrepareOptions, PixelRect, Rotation},
    ollama::{self, OllamaProvider},
    openai::OpenAiProvider,
    provider::{
        self, DeterministicProvider, Execution, Input, ModelSpec, Provider, ProviderError,
        ProviderRegistry, Request,
    },
    secrets::{BlockingCredentials, SystemCredentialStore},
};

const MAX_BASE64_INPUT_BYTES: usize = 12 * 1024 * 1024;
const MAX_PENDING_OCR: usize = 4;

#[derive(Clone)]
struct PendingOcr {
    chat: Arc<Chat<'static, ProviderRegistry>>,
    prepared: Arc<PreparedOcr>,
}

#[derive(Default)]
struct OcrQueue {
    pending: HashMap<Uuid, PendingOcr>,
    active: HashMap<Uuid, PendingOcr>,
}

impl OcrQueue {
    fn insert(&mut self, id: Uuid, entry: PendingOcr) {
        if self.pending.len() >= MAX_PENDING_OCR {
            self.pending.clear();
        }
        self.pending.insert(id, entry);
    }
}

/// Process-local state holding verified discovered Ollama models (with pinned
/// digests), isolated-bridge authentication, and pending/active local OCR attempts.
/// Never touches remote hosts or credentials.
pub(crate) struct LocalOllamaOcrState {
    base_url: String,
    bridge_auth: Option<ollama::IsolatedBridgeAuth>,
    require_isolated: bool,
    config_error: Option<String>,
    isolated_verified_live: Mutex<bool>,
    discovered: Mutex<Vec<ModelSpec>>,
    queue: Mutex<OcrQueue>,
}

impl Default for LocalOllamaOcrState {
    fn default() -> Self {
        Self::from_env_values(
            std::env::var("MATHNOTES_OLLAMA_URL").ok(),
            std::env::var("MATHNOTES_OLLAMA_TOKEN_FILE").ok(),
            std::env::var("MATHNOTES_OLLAMA_REQUIRE_ISOLATED").ok(),
        )
    }
}

impl LocalOllamaOcrState {
    pub(crate) fn from_env_values(
        url_env: Option<String>,
        token_file_env: Option<String>,
        require_isolated_env: Option<String>,
    ) -> Self {
        let require_isolated = require_isolated_env
            .as_deref()
            .map(str::trim)
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));

        let mut config_error: Option<String> = None;
        let url_explicit = url_env.as_deref().map(str::trim).filter(|v| !v.is_empty());

        let base_url = match url_explicit {
            Some(raw) => {
                let normalized = raw.trim_end_matches('/').to_owned();
                let chat_url = format!("{normalized}/api/chat");
                if super::http_stream::validate_endpoint(&chat_url, ollama::RECIPIENT_ID, true)
                    .is_ok()
                {
                    normalized
                } else {
                    config_error = Some(
                        "Nieprawidłowa konfiguracja MATHNOTES_OLLAMA_URL — wymagany literalny adres loopback http://127.0.0.1:<port> lub http://[::1]:<port>. Zablokowano ciche przełączenie na domyślny port 11434."
                            .to_owned(),
                    );
                    normalized
                }
            }
            None => ollama::DEFAULT_BASE_URL.to_owned(),
        };

        let token_file = token_file_env
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty());

        let bridge_auth = match token_file {
            Some(path) => match ollama::IsolatedBridgeAuth::from_private_file(Path::new(path)) {
                Ok(auth) => Some(auth),
                Err(_) => {
                    if config_error.is_none() {
                        config_error = Some(
                            "Nie można bezpiecznie wczytać tokenu mostka Ollama (MATHNOTES_OLLAMA_TOKEN_FILE — wymagany zwykły plik 0600 należący do bieżącego użytkownika)."
                                .to_owned(),
                        );
                    }
                    None
                }
            },
            None => None,
        };

        if require_isolated
            && config_error.is_none()
            && (url_explicit.is_none() || bridge_auth.is_none())
        {
            config_error = Some(
                "Wymagany jest izolowany mostek Ollama (MATHNOTES_OLLAMA_REQUIRE_ISOLATED=1), ale brakuje MATHNOTES_OLLAMA_URL lub MATHNOTES_OLLAMA_TOKEN_FILE. Uruchom aplikację skryptem tools/ocr/run-mathnotes-isolated.sh."
                    .to_owned(),
            );
        }

        Self {
            base_url,
            bridge_auth,
            require_isolated,
            config_error,
            isolated_verified_live: Mutex::new(false),
            discovered: Mutex::new(Vec::new()),
            queue: Mutex::new(OcrQueue::default()),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_base_url(base_url: impl Into<String>) -> Self {
        Self::with_base_url_and_auth(base_url, None)
    }

    #[cfg(test)]
    pub(crate) fn with_base_url_and_auth(
        base_url: impl Into<String>,
        bridge_auth: Option<ollama::IsolatedBridgeAuth>,
    ) -> Self {
        Self {
            base_url: base_url.into(),
            bridge_auth,
            require_isolated: false,
            config_error: None,
            isolated_verified_live: Mutex::new(false),
            discovered: Mutex::new(Vec::new()),
            queue: Mutex::new(OcrQueue::default()),
        }
    }

    pub(crate) fn status_dto(&self) -> OllamaBridgeStatusDto {
        let isolated_verified = self
            .isolated_verified_live
            .lock()
            .map(|guard| *guard)
            .unwrap_or(false);
        OllamaBridgeStatusDto {
            endpoint: self.base_url.clone(),
            bridge_auth_configured: self.bridge_auth.is_some(),
            isolated_verified,
            require_isolated: self.require_isolated,
            config_error: self.config_error.clone(),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OllamaBridgeStatusDto {
    pub endpoint: String,
    pub bridge_auth_configured: bool,
    pub isolated_verified: bool,
    pub require_isolated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_error: Option<String>,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OcrCommandError {
    pub code: &'static str,
    pub message: String,
}

impl OcrCommandError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl From<ImageError> for OcrCommandError {
    fn from(error: ImageError) -> Self {
        let (code, message) = match error {
            ImageError::InvalidMedia => (
                "invalidMedia",
                "Obraz PNG, WebP lub JPEG jest uszkodzony, niekompletny albo zawiera niedozwolone dane.",
            ),
            ImageError::ByteLimit => (
                "byteLimit",
                "Rozmiar obrazu przekracza dopuszczalny limit 8 MiB.",
            ),
            ImageError::DimensionLimit => (
                "dimensionLimit",
                "Wymiary obrazu lub wybranego kadru wykraczają poza dopuszczalne granice.",
            ),
        };
        Self::new(code, message)
    }
}

impl From<ProviderError> for OcrCommandError {
    fn from(error: ProviderError) -> Self {
        let (code, message) = match error {
            ProviderError::UnknownModel => (
                "unknownModel",
                "Wybrany dostawca lub model nie istnieje w natywnym katalogu.",
            ),
            ProviderError::UnsupportedImage => (
                "unsupportedImage",
                "Wybrany model nie obsługuje wejścia obrazowego.",
            ),
            ProviderError::ImageLimit => (
                "imageLimit",
                "Przygotowany obraz przekracza limity wybranego modelu.",
            ),
            ProviderError::ContextLimit => (
                "contextLimit",
                "Żądanie OCR przekracza limit okna kontekstu lub wyjścia modelu.",
            ),
            ProviderError::Authentication => (
                "bridgeAuthFailed",
                "Błąd uwierzytelnienia izolowanego mostka Ollama — wykryto niezgodny token lub brak dowodu HMAC.",
            ),
            ProviderError::Transport => (
                "transport",
                "Utracono połączenie z lokalnym serwerem Ollama podczas przetwarzania.",
            ),
            ProviderError::MalformedResponse => (
                "malformedResponse",
                "Model Ollama zwrócił odpowiedź niezgodną ze schematem JSON OCR.",
            ),
            ProviderError::IncompleteResponse => (
                "incompleteResponse",
                "Strumień odpowiedzi lokalnego modelu Ollama został przerwany przed końcem.",
            ),
            _ => (
                "invalidRequest",
                "Nieprawidłowe parametry przygotowania lub wyceny OCR.",
            ),
        };
        Self::new(code, message)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OcrCatalogEntry {
    pub provider_id: String,
    pub recipient_id: String,
    pub model_id: String,
    pub model_version: Option<String>,
    pub execution: &'static str,
    pub supports_vision: bool,
    pub structured_output: bool,
    pub output_limit: u32,
    pub requires_credential: bool,
    pub price_version: Option<String>,
    pub input_microusd_per_million: Option<u64>,
    pub output_microusd_per_million: Option<u64>,
    /// Native dispatch is available subject to the manifest and budget gates.
    pub live_enabled: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CropInput {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PrepareOcrImageInput {
    pub media_type: String,
    pub data_base64: String,
    #[serde(default)]
    pub rotation: u16,
    #[serde(default)]
    pub crop: Option<CropInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PreparedOcrImageDto {
    pub media_type: &'static str,
    pub width: u32,
    pub height: u32,
    pub byte_length: usize,
    pub sha256: String,
    pub exif_orientation_applied: u16,
    pub preview_base64: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct EstimateOcrInput {
    pub provider_id: String,
    pub recipient_id: String,
    pub model_id: String,
    pub media_type: String,
    pub width: u32,
    pub height: u32,
    pub prepared_base64: String,
    pub output_cap: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OcrEstimateDto {
    pub input_tokens: u32,
    pub output_cap: u32,
    pub image_units: Option<u32>,
    pub cost_estimate_microusd: Option<u64>,
    pub budget_debit_microusd: Option<u64>,
    pub currency: Option<String>,
    pub price_version: Option<String>,
}

fn default_registry() -> ProviderRegistry {
    ProviderRegistry::new(vec![
        Box::new(DeterministicProvider::default()),
        Box::new(OpenAiProvider::new()),
        Box::new(AnthropicProvider::new()),
        Box::new(GeminiProvider::new()),
        Box::new(OllamaProvider::new()),
    ])
    .expect("built-in catalog has unique targets")
}

fn cloud_price_current(model_id: &str) -> bool {
    // Google announced paid Gemini 4 cache writes from 2027-01-12. Until a
    // reviewed price/configuration update, prevent that model's dispatch.
    model_id != "gemini-4-neon"
        || std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .is_ok_and(|elapsed| elapsed.as_secs() < 1_799_712_000)
}

fn cloud_ocr_enabled(spec: &ModelSpec) -> bool {
    spec.execution == Execution::Remote
        && spec.requires_credential
        && spec.image_limits.is_some()
        && spec.pricing.is_some()
        && spec.price_version.is_some()
        && cloud_price_current(&spec.model_id)
        && matches!(
            (spec.provider_id.as_str(), spec.model_id.as_str()),
            (
                "openai",
                "gpt-6.2-sol" | "gpt-6.1-terra" | "gpt-6-luna" | "gpt-6.3-astra"
            ) | ("anthropic", "claude-sonnet-5-5" | "claude-opus-5-5")
                | ("gemini", "gemini-4-neon" | "gemini-3.5-flash-lite")
        )
}

fn map_catalog_entry(spec: &ModelSpec, verified_local_ollama: bool) -> OcrCatalogEntry {
    let live_enabled = cloud_ocr_enabled(spec)
        || (spec.provider_id == provider::PROVIDER_ID && !spec.requires_credential)
        || (verified_local_ollama
            && spec.provider_id == ollama::PROVIDER_ID
            && spec.execution == Execution::Local
            && spec.image_limits.is_some()
            && spec.model_version.is_some());
    OcrCatalogEntry {
        provider_id: spec.provider_id.clone(),
        recipient_id: spec.recipient_id.clone(),
        model_id: spec.model_id.clone(),
        model_version: spec.model_version.clone(),
        execution: match spec.execution {
            Execution::Local => "local",
            Execution::Remote => "remote",
        },
        supports_vision: spec.image_limits.is_some(),
        structured_output: spec.image_limits.is_some()
            && (cloud_ocr_enabled(spec) || verified_local_ollama),
        output_limit: spec.output_limit.min(6144),
        requires_credential: spec.requires_credential,
        price_version: spec.price_version.clone(),
        input_microusd_per_million: spec.pricing.map(|p| p.input_microusd_per_million),
        output_microusd_per_million: spec.pricing.map(|p| p.output_microusd_per_million),
        live_enabled,
    }
}

pub(crate) fn catalog_entries() -> Vec<OcrCatalogEntry> {
    default_registry()
        .models()
        .iter()
        .map(|spec| map_catalog_entry(spec, false))
        .collect()
}

pub(crate) fn prepare_image_dto(
    input: PrepareOcrImageInput,
) -> Result<PreparedOcrImageDto, OcrCommandError> {
    if input.data_base64.is_empty() || input.data_base64.len() > MAX_BASE64_INPUT_BYTES {
        return Err(ImageError::ByteLimit.into());
    }
    let media_type = match input.media_type.as_str() {
        "image/png" => ImageMediaType::Png,
        "image/jpeg" => ImageMediaType::Jpeg,
        "image/webp" => ImageMediaType::Webp,
        _ => return Err(ImageError::InvalidMedia.into()),
    };
    let rotation = match input.rotation {
        0 => Rotation::Deg0,
        90 => Rotation::Deg90,
        180 => Rotation::Deg180,
        270 => Rotation::Deg270,
        _ => return Err(ImageError::DimensionLimit.into()),
    };
    let crop = input.crop.map(|c| PixelRect {
        x: c.x,
        y: c.y,
        width: c.width,
        height: c.height,
    });
    let raw = BASE64
        .decode(input.data_base64.as_bytes())
        .map_err(|_| ImageError::InvalidMedia)?;
    let (prepared, exif_orientation_applied) =
        Image::prepare_with_options(media_type, &raw, ImagePrepareOptions { rotation, crop })?;
    let (width, height) = prepared.dimensions();
    Ok(PreparedOcrImageDto {
        media_type: prepared.media_type().as_str(),
        width,
        height,
        byte_length: prepared.bytes().len(),
        sha256: prepared.sha256().to_owned(),
        exif_orientation_applied,
        preview_base64: BASE64.encode(prepared.bytes()),
    })
}

pub(crate) fn estimate_ocr_dto(input: EstimateOcrInput) -> Result<OcrEstimateDto, OcrCommandError> {
    if input.prepared_base64.is_empty() || input.prepared_base64.len() > MAX_BASE64_INPUT_BYTES {
        return Err(ImageError::ByteLimit.into());
    }
    let media_type = match input.media_type.as_str() {
        "image/png" => ImageMediaType::Png,
        "image/jpeg" => ImageMediaType::Jpeg,
        _ => return Err(ImageError::InvalidMedia.into()),
    };
    let bytes = BASE64
        .decode(input.prepared_base64.as_bytes())
        .map_err(|_| ImageError::InvalidMedia)?;
    let image = Image::from_prepared(media_type, input.width, input.height, bytes)?;
    let registry = default_registry();
    let request = Request {
        attempt_id: "preflight-estimate".into(),
        provider_id: input.provider_id,
        recipient_id: input.recipient_id,
        model_id: input.model_id,
        output_cap: input.output_cap,
        input: Input::Transcribe { image },
    };
    let estimate = registry.estimate(&request)?;
    Ok(OcrEstimateDto {
        input_tokens: estimate.input_tokens,
        output_cap: estimate.output_cap,
        image_units: estimate.image_units,
        cost_estimate_microusd: estimate.cost_estimate,
        budget_debit_microusd: estimate.budget_debit,
        currency: estimate.currency,
        price_version: estimate.price_version,
    })
}

#[tauri::command]
pub(crate) fn ai_ocr_catalog() -> Vec<OcrCatalogEntry> {
    catalog_entries()
}

#[tauri::command]
pub(crate) fn ai_ollama_status(
    state: State<'_, Arc<LocalOllamaOcrState>>,
) -> OllamaBridgeStatusDto {
    state.status_dto()
}

#[tauri::command]
pub(crate) async fn ai_ocr_prepare(
    input: PrepareOcrImageInput,
) -> Result<PreparedOcrImageDto, OcrCommandError> {
    tauri::async_runtime::spawn_blocking(move || prepare_image_dto(input))
        .await
        .map_err(|_| OcrCommandError::new("invalidMedia", "Przerwano przygotowanie obrazu."))?
}

#[tauri::command]
pub(crate) async fn ai_ocr_estimate(
    input: EstimateOcrInput,
) -> Result<OcrEstimateDto, OcrCommandError> {
    tauri::async_runtime::spawn_blocking(move || estimate_ocr_dto(input))
        .await
        .map_err(|_| OcrCommandError::new("invalidRequest", "Przerwano wycenę OCR."))?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PrepareOllamaOcrManifestInput {
    pub model_id: String,
    pub model_version: String,
    pub media_type: String,
    pub width: u32,
    pub height: u32,
    pub prepared_base64: String,
    pub output_cap: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OllamaOcrManifestDto {
    pub attempt_id: String,
    pub manifest_hash: String,
    pub provider_id: String,
    pub recipient_id: String,
    pub model_id: String,
    pub model_version: String,
    pub image_sha256: String,
    pub media_type: String,
    pub width: u32,
    pub height: u32,
    pub byte_length: usize,
    pub output_cap: u32,
    pub input_tokens_estimate: u32,
    pub image_units_estimate: Option<u32>,
    pub cost_estimate_microusd: u64,
    pub reserved_microusd: u64,
    pub price_version: Option<String>,
    pub policy_version: String,
    pub schema_version: String,
    pub request_version: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RunOllamaOcrInput {
    pub attempt_id: String,
    pub manifest_hash: String,
    pub confirmed_by_user: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OllamaOcrBlockDto {
    pub kind: &'static str,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OllamaOcrBoundsDto {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OllamaOcrUncertaintyDto {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<OllamaOcrBoundsDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OllamaOcrOriginDto {
    pub provider_id: String,
    pub recipient_id: String,
    pub model_id: String,
    pub model_version: String,
    pub image_sha256: String,
    pub policy_version: String,
    pub schema_version: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OllamaOcrRunDto {
    pub attempt_id: String,
    pub status: &'static str,
    pub duration_ms: u64,
    pub actual_cost_microusd: Option<u64>,
    pub cost_kind: Option<CostKind>,
    pub usage: Option<serde_json::Value>,
    pub raw_model_response: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_latex: Option<String>,
    #[serde(default)]
    pub normalization_notes: Vec<String>,
    #[serde(default)]
    pub blocks: Vec<OllamaOcrBlockDto>,
    #[serde(default)]
    pub uncertainties: Vec<OllamaOcrUncertaintyDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<OllamaOcrOriginDto>,
}

fn describe_attempt_failure(status: Status, failure: Option<&str>) -> Option<String> {
    if status == Status::Limited {
        return Some(
            "Model wyczerpał limit tokenów wyjścia przed zwróceniem kompletnego JSON OCR. Spróbuj wariantu Instruct (np. qwen3-vl:8b-instruct) lub przytnij kadr zdjęcia."
                .to_owned(),
        );
    }
    let code = failure?;
    let msg = match code {
        "authentication" => {
            "Błąd uwierzytelnienia izolowanego mostka Ollama — wykryto niezgodny token lub brak dowodu HMAC."
        }
        "transport" => {
            "Nie udało się połączyć z lokalnym serwerem Ollama lub upłynął limit czasu odpowiedzi."
        }
        "unknownModel" => {
            "Wybrany model nie jest już dostępny w lokalnym serwerze Ollama. Odśwież wykrywanie modeli."
        }
        "unsupportedImage" => "Wybrany model Ollama nie obsługuje wejścia obrazowego.",
        "imageLimit" => "Przygotowany obraz przekracza limity rozmiaru modelu.",
        "contextLimit" => "Żądanie OCR przekroczyło limit okna kontekstu modelu.",
        "malformedResponse" => {
            "Model Ollama zwrócił odpowiedź niezgodną ze schematem JSON OCR — nie opublikowano niekompletnego szkicu."
        }
        "incompleteResponse" | "incompleteStream" => {
            "Strumień odpowiedzi modelu Ollama został przerwany przed zakończeniem."
        }
        "invalidRequest" => {
            "Odrzucono żądanie OCR — niezgodny digest modelu, wykryto model zdalny/chmurowy albo błędny parametr."
        }
        "cancelled" => "Lokalne rozpoznawanie OCR zostało anulowane.",
        _ => "Lokalny model Ollama nie zwrócił poprawnego wyniku OCR.",
    };
    Some(msg.to_owned())
}

fn map_chat_failure(error: Failure) -> OcrCommandError {
    match error {
        Failure::Unapproved => OcrCommandError::new(
            "unapproved",
            "Wymagane jest jawne zatwierdzenie dokładnie tego manifestu OCR.",
        ),
        Failure::Cancelled => {
            OcrCommandError::new("cancelled", "Lokalne rozpoznawanie OCR zostało anulowane.")
        }
        Failure::Duplicate => OcrCommandError::new(
            "duplicate",
            "Ten manifest OCR został już użyty. Przygotuj nowy manifest.",
        ),
        Failure::Provider(p) => p.into(),
        Failure::InvalidInput => OcrCommandError::new(
            "invalidRequest",
            "Nieprawidłowe parametry lokalnego żądania OCR.",
        ),
        Failure::Busy => {
            OcrCommandError::new("busy", "Inna lokalna operacja OCR jest już aktywna.")
        }
        _ => OcrCommandError::new(
            "storageUnavailable",
            "Nie udało się zapisać lokalnej próby OCR w profilu.",
        ),
    }
}

pub(crate) fn discover_ollama_into_state(
    state: &LocalOllamaOcrState,
) -> Result<Vec<OcrCatalogEntry>, OcrCommandError> {
    if let Some(config_err) = &state.config_error {
        return Err(OcrCommandError::new(
            "ollamaConfigError",
            config_err.clone(),
        ));
    }
    let models =
        OllamaProvider::discover_loopback_with_auth(&state.base_url, state.bridge_auth.as_ref())
            .map_err(|err| match err {
                ProviderError::Authentication => OcrCommandError::new(
                    "bridgeAuthFailed",
                    format!(
                        "Odrzucono połączenie z {} — niepowodzenie wzajemnego uwierzytelnienia izolowanego mostka Ollama (możliwa kolizja z nieizolowanym demonem Ollama).",
                        state.base_url
                    ),
                ),
                _ => OcrCommandError::new(
                    "ollamaUnavailable",
                    format!(
                        "Lokalny serwer Ollama ({}) nie jest dostępny. Uruchom izolowaną instancję skryptem tools/ocr/run-mathnotes-isolated.sh lub tools/ocr/run-ollama-isolated.sh.",
                        state.base_url
                    ),
                ),
            })?;
    if let Ok(mut verified) = state.isolated_verified_live.lock() {
        *verified = state.bridge_auth.is_some();
    }
    let entries = models
        .iter()
        .map(|spec| map_catalog_entry(spec, true))
        .collect();
    if let Ok(mut guard) = state.discovered.lock() {
        *guard = models;
    }
    Ok(entries)
}

pub(crate) fn prepare_ollama_manifest_with_profile(
    state: &LocalOllamaOcrState,
    profile: &storage::Profile,
    input: PrepareOllamaOcrManifestInput,
) -> Result<OllamaOcrManifestDto, OcrCommandError> {
    if let Some(config_err) = &state.config_error {
        return Err(OcrCommandError::new(
            "ollamaConfigError",
            config_err.clone(),
        ));
    }
    if input.prepared_base64.is_empty() || input.prepared_base64.len() > MAX_BASE64_INPUT_BYTES {
        return Err(ImageError::ByteLimit.into());
    }
    let media_type = match input.media_type.as_str() {
        "image/png" => ImageMediaType::Png,
        "image/jpeg" => ImageMediaType::Jpeg,
        _ => return Err(ImageError::InvalidMedia.into()),
    };
    let discovered_spec = {
        let guard = state.discovered.lock().map_err(|_| {
            OcrCommandError::new(
                "storageUnavailable",
                "Błąd dostępu do listy wykrytych modeli Ollama.",
            )
        })?;
        guard
            .iter()
            .find(|m| {
                m.provider_id == ollama::PROVIDER_ID
                    && m.execution == Execution::Local
                    && m.model_id == input.model_id
                    && m.model_version.as_deref() == Some(input.model_version.as_str())
            })
            .cloned()
    };
    let Some(spec) = discovered_spec else {
        return Err(OcrCommandError::new(
            "unverifiedModel",
            "Wybrany model Ollama nie jest zweryfikowany. Uruchom wykrywanie lokalnych modeli Ollama.",
        ));
    };
    if spec.image_limits.is_none() {
        return Err(ProviderError::UnsupportedImage.into());
    }
    let bytes = BASE64
        .decode(input.prepared_base64.as_bytes())
        .map_err(|_| ImageError::InvalidMedia)?;
    let image = Image::from_prepared(media_type, input.width, input.height, bytes)?;
    let provider = OllamaProvider::with_models_and_auth(
        state.base_url.clone(),
        vec![spec.clone()],
        state.bridge_auth.clone(),
    )
    .map_err(OcrCommandError::from)?;
    let registry = ProviderRegistry::new(vec![Box::new(provider)]).map_err(|_| {
        OcrCommandError::new(
            "invalidRequest",
            "Nie udało się zainicjalizować lokalnego rejestru Ollama.",
        )
    })?;
    let conn = profile.open_ai_connection().map_err(|_| {
        OcrCommandError::new(
            "storageUnavailable",
            "Nie można otworzyć lokalnej bazy SQLite dla próby OCR.",
        )
    })?;
    let chat = Arc::new(
        Chat::with_local_registry_owned(Arc::new(Mutex::new(conn)), registry)
            .map_err(map_chat_failure)?,
    );
    let conversation = chat.create_conversation().map_err(map_chat_failure)?;
    let target = Target {
        provider: spec.provider_id.clone(),
        recipient: spec.recipient_id.clone(),
        model: spec.model_id.clone(),
    };
    let prepared = Arc::new(
        chat.prepare_ocr_target(conversation, &target, image, input.output_cap)
            .map_err(map_chat_failure)?,
    );
    enqueue_manifest(&state.queue, chat, prepared)
}

fn manifest_dto(prepared: &PreparedOcr) -> OllamaOcrManifestDto {
    let manifest = prepared.manifest();
    OllamaOcrManifestDto {
        attempt_id: manifest.attempt.to_string(),
        manifest_hash: prepared.hash().to_owned(),
        provider_id: manifest.target.provider.clone(),
        recipient_id: manifest.target.recipient.clone(),
        model_id: manifest.target.model.clone(),
        model_version: manifest.model_version.clone().unwrap_or_default(),
        image_sha256: manifest.image_sha256.clone(),
        media_type: manifest.media_type.clone(),
        width: manifest.width,
        height: manifest.height,
        byte_length: manifest.byte_length,
        output_cap: manifest.output_cap,
        input_tokens_estimate: manifest.input_tokens_estimate,
        image_units_estimate: manifest.image_units_estimate,
        cost_estimate_microusd: manifest.cost_estimate_microusd.unwrap_or(0),
        reserved_microusd: manifest.reserved_microusd,
        price_version: manifest.price_version.clone(),
        policy_version: manifest.policy_version.clone(),
        schema_version: manifest.schema_version.clone(),
        request_version: manifest.request_version.clone(),
    }
}

fn enqueue_manifest(
    queue: &Mutex<OcrQueue>,
    chat: Arc<Chat<'static, ProviderRegistry>>,
    prepared: Arc<PreparedOcr>,
) -> Result<OllamaOcrManifestDto, OcrCommandError> {
    let dto = manifest_dto(&prepared);
    let id = prepared.manifest().attempt;
    queue
        .lock()
        .map_err(|_| OcrCommandError::new("storageUnavailable", "Błąd kolejki OCR."))?
        .insert(id, PendingOcr { chat, prepared });
    Ok(dto)
}

pub(crate) fn run_ollama_ocr_dto(
    state: &LocalOllamaOcrState,
    input: RunOllamaOcrInput,
) -> Result<OllamaOcrRunDto, OcrCommandError> {
    if let Some(config_err) = &state.config_error {
        return Err(OcrCommandError::new(
            "ollamaConfigError",
            config_err.clone(),
        ));
    }
    run_ocr_dto(&state.queue, input, false, |_| Ok(true))
}

fn run_ocr_dto(
    queue: &Mutex<OcrQueue>,
    input: RunOllamaOcrInput,
    cloud: bool,
    confirm: impl FnOnce(&PendingOcr) -> Result<bool, OcrCommandError>,
) -> Result<OllamaOcrRunDto, OcrCommandError> {
    if !input.confirmed_by_user {
        return Err(OcrCommandError::new(
            "unapproved",
            "Wymagana jest jawna ręczna zgoda użytkownika przed uruchomieniem OCR.",
        ));
    }
    let attempt_id = Uuid::parse_str(&input.attempt_id).map_err(|_| {
        OcrCommandError::new("invalidRequest", "Nieprawidłowy identyfikator próby OCR.")
    })?;
    let entry = {
        let mut queue = queue
            .lock()
            .map_err(|_| OcrCommandError::new("storageUnavailable", "Błąd kolejki OCR."))?;
        if queue.active.len() >= 4 {
            return Err(OcrCommandError::new(
                "busy",
                "Zbyt wiele aktywnych prób OCR.",
            ));
        }
        match queue.pending.get(&attempt_id) {
            Some(found) if found.prepared.hash() == input.manifest_hash => {}
            Some(_) => {
                return Err(OcrCommandError::new(
                    "unapproved",
                    "Skrót manifestu nie zgadza się z zatwierdzonym obrazem lub modelem.",
                ));
            }
            None => {
                return Err(OcrCommandError::new(
                    "notFound",
                    "Manifest OCR nie istnieje lub został już wykorzystany.",
                ));
            }
        }
        let entry = queue.pending.remove(&attempt_id).unwrap();
        queue.active.insert(attempt_id, entry.clone());
        entry
    };
    let result = (|| -> Result<OllamaOcrRunDto, OcrCommandError> {
        let approval = entry
            .chat
            .approve_ocr(&entry.prepared)
            .map_err(|err| map_run_failure(err, cloud))?;
        if !confirm(&entry)? {
            return Err(map_run_failure(Failure::Cancelled, cloud));
        }
        if cloud && !cloud_price_current(&entry.prepared.manifest().target.model) {
            return Err(OcrCommandError::new(
                "priceChanged",
                "Cennik modelu wymaga ponownej weryfikacji.",
            ));
        }
        let started_at = Instant::now();
        let outcome = entry
            .chat
            .send_ocr(&entry.prepared, approval)
            .map_err(|err| map_run_failure(err, cloud))?;
        let duration_ms = started_at.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
        let status = match outcome.attempt.status {
            Status::Complete => "complete",
            Status::Limited => "limited",
            Status::Cancelled => "cancelled",
            Status::Failed => "failed",
            Status::Interrupted => "interrupted",
            Status::Running => "running",
        };
        if outcome.attempt.status == Status::Complete
            && let Some(draft) = outcome.draft
        {
            let img_w = entry.prepared.manifest().width.max(1) as f32;
            let img_h = entry.prepared.manifest().height.max(1) as f32;
            let blocks = draft
                .transcript()
                .blocks
                .iter()
                .map(|b| match b {
                    Block::Text(content) => OllamaOcrBlockDto {
                        kind: "text",
                        content: content.clone(),
                    },
                    Block::Math(content) => OllamaOcrBlockDto {
                        kind: "math",
                        content: content.clone(),
                    },
                    Block::Illegible(content) => OllamaOcrBlockDto {
                        kind: "illegible",
                        content: content.clone(),
                    },
                })
                .collect();
            let uncertainties = draft
                .transcript()
                .uncertainties
                .iter()
                .map(|u| OllamaOcrUncertaintyDto {
                    label: u.label.clone(),
                    bounds: u.bounds.map(|b| OllamaOcrBoundsDto {
                        x: b.x as f32 / img_w,
                        y: b.y as f32 / img_h,
                        width: b.width as f32 / img_w,
                        height: b.height as f32 / img_h,
                    }),
                })
                .collect();
            let origin = draft.origin();
            let raw_latex = draft.render_latex();
            let normalized = draft.render_normalized_latex();
            return Ok(OllamaOcrRunDto {
                attempt_id: outcome.attempt.id.to_string(),
                status,
                duration_ms,
                actual_cost_microusd: outcome.attempt.actual_cost_microusd,
                cost_kind: outcome.attempt.cost_kind,
                usage: outcome.attempt.usage,
                raw_model_response: if cloud {
                    serde_json::from_str::<serde_json::Value>(&outcome.attempt.response)
                        .ok()
                        .and_then(|value| value["rawModelResponse"].as_str().map(str::to_owned))
                } else {
                    None
                },
                failure: None,
                failure_message: None,
                latex: Some(normalized.latex),
                raw_latex: Some(raw_latex),
                normalization_notes: normalized.applied_rules,
                blocks,
                uncertainties,
                origin: Some(OllamaOcrOriginDto {
                    provider_id: origin.provider_id.clone(),
                    recipient_id: origin.recipient_id.clone(),
                    model_id: origin.model_id.clone(),
                    model_version: origin.model_version.clone().unwrap_or_default(),
                    image_sha256: origin.image_sha256.clone(),
                    policy_version: origin.system_policy_version.to_owned(),
                    schema_version: origin.response_schema_version.to_owned(),
                }),
            });
        }
        let failure_message = if cloud {
            Some(
                cloud_failure_message(outcome.attempt.status, outcome.attempt.failure.as_deref())
                    .to_owned(),
            )
        } else {
            describe_attempt_failure(outcome.attempt.status, outcome.attempt.failure.as_deref())
        };
        Ok(OllamaOcrRunDto {
            attempt_id: outcome.attempt.id.to_string(),
            status,
            duration_ms,
            actual_cost_microusd: outcome.attempt.actual_cost_microusd,
            cost_kind: outcome.attempt.cost_kind,
            usage: outcome.attempt.usage,
            raw_model_response: if cloud {
                serde_json::from_str::<serde_json::Value>(&outcome.attempt.response)
                    .ok()
                    .and_then(|value| value["rawModelResponse"].as_str().map(str::to_owned))
            } else {
                None
            },
            failure: outcome.attempt.failure,
            failure_message,
            latex: None,
            raw_latex: None,
            normalization_notes: Vec::new(),
            blocks: Vec::new(),
            uncertainties: Vec::new(),
            origin: None,
        })
    })();
    if result.is_err() {
        let _ = entry.chat.cancel_ocr(&entry.prepared);
    }
    if let Ok(mut queue) = queue.lock() {
        queue.active.remove(&attempt_id);
    }
    result
}

pub(crate) fn cancel_ollama_ocr_dto(
    state: &LocalOllamaOcrState,
    attempt_id: &str,
) -> Result<bool, OcrCommandError> {
    cancel_ocr_dto(&state.queue, attempt_id)
}

fn cancel_ocr_dto(queue: &Mutex<OcrQueue>, attempt_id: &str) -> Result<bool, OcrCommandError> {
    let id = Uuid::parse_str(attempt_id).map_err(|_| {
        OcrCommandError::new("invalidRequest", "Nieprawidłowy identyfikator próby OCR.")
    })?;
    let mut queue = queue
        .lock()
        .map_err(|_| OcrCommandError::new("storageUnavailable", "Błąd kolejki OCR."))?;
    let entry = queue
        .pending
        .remove(&id)
        .or_else(|| queue.active.get(&id).cloned());
    if let Some(entry) = entry {
        entry
            .chat
            .cancel_ocr(&entry.prepared)
            .map_err(map_chat_failure)?;
        return Ok(true);
    }
    Ok(false)
}

/// Runs blocking local Ollama IPC work on a dedicated OS thread (outside
/// Tauri's Tokio runtime context) so `http_stream::run_async` can safely own
/// its private `current_thread` runtime without starving Tokio's blocking pool.
async fn spawn_os_blocking<T, F>(task: F, join_err: OcrCommandError) -> Result<T, OcrCommandError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, OcrCommandError> + Send + 'static,
{
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name("mathnotes-ollama-ipc".into())
        .spawn(move || {
            let _ = tx.send(task());
        })
        .map_err(|_| join_err.clone())?;
    rx.await.map_err(|_| join_err)?
}

/// Discovers locally installed, strictly non-cloud Ollama models on loopback.
/// Never downloads models and never contacts remote hosts.
#[tauri::command]
pub(crate) async fn ai_ollama_discover(
    state: State<'_, Arc<LocalOllamaOcrState>>,
) -> Result<Vec<OcrCatalogEntry>, OcrCommandError> {
    let local = Arc::clone(state.inner());
    spawn_os_blocking(
        move || discover_ollama_into_state(&local),
        OcrCommandError::new(
            "ollamaUnavailable",
            "Przerwano wykrywanie lokalnych modeli Ollama.",
        ),
    )
    .await
}

#[tauri::command]
pub(crate) async fn ai_ocr_ollama_prepare_manifest(
    app: AppHandle,
    profile_state: State<'_, library_commands::ProfileState>,
    ollama_state: State<'_, Arc<LocalOllamaOcrState>>,
    input: PrepareOllamaOcrManifestInput,
) -> Result<OllamaOcrManifestDto, OcrCommandError> {
    let profile = library_commands::get_profile(&app, &profile_state)
        .await
        .map_err(|err| OcrCommandError::new(err.code, err.message.into_owned()))?;
    let local = Arc::clone(ollama_state.inner());
    spawn_os_blocking(
        move || prepare_ollama_manifest_with_profile(&local, &profile, input),
        OcrCommandError::new(
            "invalidRequest",
            "Przerwano przygotowanie lokalnego manifestu OCR.",
        ),
    )
    .await
}

#[tauri::command]
pub(crate) async fn ai_ocr_ollama_run(
    ollama_state: State<'_, Arc<LocalOllamaOcrState>>,
    input: RunOllamaOcrInput,
) -> Result<OllamaOcrRunDto, OcrCommandError> {
    let local = Arc::clone(ollama_state.inner());
    spawn_os_blocking(
        move || run_ollama_ocr_dto(&local, input),
        OcrCommandError::new("cancelled", "Przerwano lokalną inferencję OCR."),
    )
    .await
}

#[tauri::command]
pub(crate) async fn ai_ocr_ollama_cancel(
    ollama_state: State<'_, Arc<LocalOllamaOcrState>>,
    attempt_id: String,
) -> Result<bool, OcrCommandError> {
    let local = Arc::clone(ollama_state.inner());
    spawn_os_blocking(
        move || cancel_ollama_ocr_dto(&local, &attempt_id),
        OcrCommandError::new("invalidRequest", "Przerwano anulowanie lokalnego OCR."),
    )
    .await
}

/// One process-wide session and one bounded queue for all cloud targets.
/// Budget values are read once at startup, never from untrusted IPC input.
pub(crate) struct CloudOcrState {
    session_budget: u64,
    request_budget: u64,
    session: Mutex<Option<Arc<Chat<'static, ProviderRegistry>>>>,
    queue: Mutex<OcrQueue>,
    confirming: Mutex<()>,
}

impl Default for CloudOcrState {
    fn default() -> Self {
        let read_budget = |name| {
            std::env::var(name)
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .filter(|value| *value <= 9_007_199_254_740_991)
                .unwrap_or(0)
        };
        let session_budget = read_budget("MATHNOTES_CLOUD_OCR_BUDGET_MICROUSD");
        let request_budget =
            read_budget("MATHNOTES_CLOUD_OCR_REQUEST_MICROUSD").min(session_budget);
        Self {
            session_budget,
            request_budget,
            session: Mutex::new(None),
            queue: Mutex::new(OcrQueue::default()),
            confirming: Mutex::new(()),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CloudBudgetDto {
    session_budget_microusd: u64,
    request_budget_microusd: u64,
    remaining_microusd: u64,
}

impl CloudOcrState {
    #[cfg(test)]
    pub(super) fn with_test_budget(session_budget: u64, request_budget: u64) -> Self {
        Self {
            session_budget,
            request_budget,
            session: Mutex::new(None),
            queue: Mutex::new(OcrQueue::default()),
            confirming: Mutex::new(()),
        }
    }

    #[cfg(test)]
    pub(super) fn cancel_test_attempt(&self, id: &str) -> Result<bool, OcrCommandError> {
        cancel_ocr_dto(&self.queue, id)
    }

    fn budget(&self) -> Result<CloudBudgetDto, OcrCommandError> {
        let session = self
            .session
            .lock()
            .map_err(|_| map_chat_failure(Failure::Storage))?;
        let remaining_microusd = match session.as_ref() {
            Some(chat) => chat.remaining_budget().map_err(map_chat_failure)?,
            None => self.session_budget,
        };
        Ok(CloudBudgetDto {
            session_budget_microusd: self.session_budget,
            request_budget_microusd: self.request_budget,
            remaining_microusd,
        })
    }

    fn session(
        &self,
        profile: &storage::Profile,
        credentials: Arc<SystemCredentialStore>,
    ) -> Result<Arc<Chat<'static, ProviderRegistry>>, OcrCommandError> {
        let mut session = self
            .session
            .lock()
            .map_err(|_| map_chat_failure(Failure::Storage))?;
        if let Some(chat) = session.as_ref() {
            return Ok(Arc::clone(chat));
        }
        let conn = profile
            .open_ai_connection()
            .map_err(|_| map_chat_failure(Failure::Storage))?;
        let registry = default_registry();
        let chat = Arc::new(
            Chat::with_remote_registry_owned(
                Arc::new(Mutex::new(conn)),
                registry,
                Arc::new(BlockingCredentials(credentials)),
                self.session_budget,
            )
            .map_err(map_chat_failure)?,
        );
        *session = Some(Arc::clone(&chat));
        Ok(chat)
    }
}

fn map_run_failure(error: Failure, cloud: bool) -> OcrCommandError {
    if !cloud {
        return map_chat_failure(error);
    }
    match error {
        Failure::Budget => OcrCommandError::new(
            "budget",
            "Przekroczono limit kosztu żądania lub pozostały budżet sesji OCR.",
        ),
        Failure::Cancelled => OcrCommandError::new("cancelled", "Anulowano żądanie OCR."),
        Failure::Credential(err) => {
            let error: super::secrets_commands::CredentialCommandError = err.into();
            OcrCommandError::new(error.code, error.message)
        }
        Failure::Provider(err) => OcrCommandError::new(
            err.code(),
            cloud_failure_message(Status::Failed, Some(err.code())),
        ),
        _ => map_chat_failure(error),
    }
}

fn cloud_failure_message(status: Status, failure: Option<&str>) -> &'static str {
    match (status, failure) {
        (Status::Limited, _) => {
            "Model wyczerpał limit wyjścia przed zakończeniem transkrypcji. Zwiększ limit lub przytnij obraz."
        }
        (Status::Cancelled, _) => "Anulowano żądanie. Dostawca mógł już naliczyć koszt.",
        (_, Some("authentication")) => {
            "API odrzuciło klucz lub uprawnienia do modelu. Sprawdź konto API i klucz."
        }
        (_, Some("rate_limited")) => {
            "Dostawca ograniczył liczbę żądań lub dostępny limit API. Spróbuj później."
        }
        (_, Some("transport")) => "Błąd połączenia z API lub przekroczony czas odpowiedzi.",
        (_, Some("incomplete_response" | "incompleteStream")) => {
            "Przerwano odpowiedź API przed zakończeniem."
        }
        (_, Some("malformed_response" | "malformedResponse")) => {
            "Odpowiedź modelu nie spełnia schematu OCR."
        }
        (_, Some("refused")) => "Model odmówił transkrypcji obrazu.",
        (_, Some("image_limit" | "context_limit")) => {
            "Obraz lub żądanie przekracza limit wybranego modelu."
        }
        (_, Some("unknown_model")) => "Model nie jest dostępny na koncie API.",
        _ => "Nie udało się zakończyć chmurowej transkrypcji OCR.",
    }
}

pub(super) fn prepare_cloud_manifest(
    state: &CloudOcrState,
    chat: Arc<Chat<'static, ProviderRegistry>>,
    input: EstimateOcrInput,
) -> Result<OllamaOcrManifestDto, OcrCommandError> {
    let registry = default_registry();
    if !registry.models().iter().any(|spec| {
        cloud_ocr_enabled(spec)
            && spec.provider_id == input.provider_id
            && spec.recipient_id == input.recipient_id
            && spec.model_id == input.model_id
    }) {
        return Err(OcrCommandError::new(
            "unknownModel",
            "Brak zweryfikowanego modelu chmurowego i cennika.",
        ));
    }
    if input.prepared_base64.is_empty() || input.prepared_base64.len() > MAX_BASE64_INPUT_BYTES {
        return Err(ImageError::ByteLimit.into());
    }
    if input.media_type != "image/png" {
        return Err(ImageError::InvalidMedia.into());
    }
    let bytes = BASE64
        .decode(input.prepared_base64.as_bytes())
        .map_err(|_| ImageError::InvalidMedia)?;
    let image = Image::from_cloud_preview(input.width, input.height, bytes)?;
    let target = Target {
        provider: input.provider_id,
        recipient: input.recipient_id,
        model: input.model_id,
    };
    let conversation = chat.create_conversation().map_err(map_chat_failure)?;
    let prepared = Arc::new(
        chat.prepare_ocr_target(conversation, &target, image, input.output_cap)
            .map_err(|err| map_run_failure(err, true))?,
    );
    enqueue_manifest(&state.queue, chat, prepared)
}

#[tauri::command]
pub(crate) async fn ai_ocr_cloud_budget(
    state: State<'_, Arc<CloudOcrState>>,
) -> Result<CloudBudgetDto, OcrCommandError> {
    let state = Arc::clone(state.inner());
    spawn_os_blocking(move || state.budget(), map_chat_failure(Failure::Storage)).await
}

#[tauri::command]
pub(crate) async fn ai_ocr_cloud_prepare_manifest(
    app: AppHandle,
    profile_state: State<'_, library_commands::ProfileState>,
    state: State<'_, Arc<CloudOcrState>>,
    credentials: State<'_, Arc<SystemCredentialStore>>,
    input: EstimateOcrInput,
) -> Result<OllamaOcrManifestDto, OcrCommandError> {
    let profile = library_commands::get_profile(&app, &profile_state)
        .await
        .map_err(|err| OcrCommandError::new(err.code, err.message.into_owned()))?;
    let state = Arc::clone(state.inner());
    let credentials = Arc::clone(credentials.inner());
    spawn_os_blocking(
        move || {
            let chat = state.session(&profile, credentials)?;
            prepare_cloud_manifest(&state, chat, input)
        },
        OcrCommandError::new(
            "storageUnavailable",
            "Przerwano przygotowanie manifestu chmurowego.",
        ),
    )
    .await
}

#[cfg(test)]
pub(super) fn run_cloud_ocr(
    state: &CloudOcrState,
    input: RunOllamaOcrInput,
) -> Result<OllamaOcrRunDto, OcrCommandError> {
    run_cloud_ocr_with_confirmation(state, input, |_| Ok(true))
}

pub(super) fn run_cloud_ocr_with_confirmation(
    state: &CloudOcrState,
    input: RunOllamaOcrInput,
    confirm: impl FnOnce(&Arc<PreparedOcr>) -> Result<bool, OcrCommandError>,
) -> Result<OllamaOcrRunDto, OcrCommandError> {
    let id = Uuid::parse_str(&input.attempt_id)
        .map_err(|_| OcrCommandError::new("invalidRequest", "Błędny identyfikator próby."))?;
    {
        let queue = state
            .queue
            .lock()
            .map_err(|_| map_chat_failure(Failure::Storage))?;
        if let Some(entry) = queue.pending.get(&id)
            && !cloud_price_current(&entry.prepared.manifest().target.model)
        {
            return Err(OcrCommandError::new(
                "priceChanged",
                "Cennik modelu wymaga ponownej weryfikacji.",
            ));
        }
        if let Some(entry) = queue.pending.get(&id)
            && (state.request_budget == 0
                || entry.prepared.manifest().reserved_microusd > state.request_budget
                || entry.prepared.manifest().reserved_microusd
                    > entry.chat.remaining_budget().map_err(map_chat_failure)?)
        {
            return Err(map_run_failure(Failure::Budget, true));
        }
    }
    run_ocr_dto(&state.queue, input, true, |entry| confirm(&entry.prepared))
}

#[tauri::command]
pub(crate) async fn ai_ocr_cloud_run(
    window: tauri::WebviewWindow,
    state: State<'_, Arc<CloudOcrState>>,
    input: RunOllamaOcrInput,
) -> Result<OllamaOcrRunDto, OcrCommandError> {
    let state = Arc::clone(state.inner());
    spawn_os_blocking(
        move || {
            run_cloud_ocr_with_confirmation(&state, input, |prepared| {
                let _guard = state
                    .confirming
                    .try_lock()
                    .map_err(|_| map_chat_failure(Failure::Busy))?;
                confirm_cloud_in_native_window(window, Arc::clone(prepared))
            })
        },
        OcrCommandError::new("storageUnavailable", "Przerwano próbę OCR."),
    )
    .await
}

/// A renderer that can invoke IPC can also forge its checkbox value. Only a
/// response to this native dialog authorizes the already claimed manifest.
#[cfg(target_os = "linux")]
fn confirm_cloud_in_native_window(
    window: tauri::WebviewWindow,
    prepared: Arc<PreparedOcr>,
) -> Result<bool, OcrCommandError> {
    use gtk::{
        Dialog, DialogFlags, Label, ResponseType,
        gdk_pixbuf::{Colorspace, Pixbuf},
        glib,
        prelude::*,
    };
    use std::{cell::RefCell, rc::Rc, time::Duration};

    let unavailable = || {
        OcrCommandError::new(
            "unapproved",
            "Nie można wyświetlić natywnego potwierdzenia OCR.",
        )
    };
    let (send, receive) = std::sync::mpsc::channel();
    let parent = window.clone();
    let cancel = Arc::clone(&prepared.cancel);
    let pixels = prepared.image.cloud_preview_rgb()?;
    window.run_on_main_thread(move || {
        if prepared.cancel.is_cancelled() {
            let _ = send.send(false);
            return;
        }
        let Ok(parent) = parent.gtk_window() else {
            let _ = send.send(false);
            return;
        };
        let manifest = prepared.manifest();
        let bytes = glib::Bytes::from_owned(pixels);
        let full = Pixbuf::from_bytes(&bytes, Colorspace::Rgb, false, 8,
            manifest.width as i32, manifest.height as i32, manifest.width as i32 * 3);
        let scale = (580.0 / f64::from(full.width())).min(360.0 / f64::from(full.height())).min(1.0);
        let Some(pixbuf) = full.scale_simple((f64::from(full.width()) * scale).round().max(1.0) as i32,
            (f64::from(full.height()) * scale).round().max(1.0) as i32, gtk::gdk_pixbuf::InterpType::Bilinear) else {
            let _ = send.send(false);
            return;
        };
        let dialog = Dialog::with_buttons(
            Some("Potwierdź wysłanie zdjęcia do API"), Some(&parent),
            DialogFlags::MODAL | DialogFlags::DESTROY_WITH_PARENT,
            &[("Anuluj", ResponseType::Cancel), ("Wyślij zdjęcie", ResponseType::Accept)],
        );
        dialog.set_default_response(ResponseType::Cancel);
        let area = dialog.content_area();
        area.set_spacing(8);
        area.set_border_width(12);
        let label = Label::new(Some(&format!(
            "Odbiorca: {} / {} / {}\nKadr PNG: {} × {} px, {} B\nSHA-256: {}\nPolecenie transkrypcji: {} / {} / {}\nLimit wyjścia: {} tokenów · szacunek: {} mikroUSD · rezerwacja: {} mikroUSD\nCennik: {}. Żądanie może być płatne także po anulowaniu.",
            manifest.target.provider, manifest.target.recipient, manifest.target.model,
            manifest.width, manifest.height, manifest.byte_length, manifest.image_sha256,
            manifest.policy_version, manifest.schema_version, manifest.request_version.as_deref().unwrap_or("—"), manifest.output_cap,
            manifest.cost_estimate_microusd.unwrap_or(0), manifest.reserved_microusd, manifest.price_version.as_deref().unwrap_or("—"),
        )));
        label.set_line_wrap(true);
        label.set_max_width_chars(72);
        label.set_xalign(0.0);
        area.pack_start(&label, false, false, 0);
        let image = gtk::Image::from_pixbuf(Some(&pixbuf));
        let scroll = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
        scroll.set_min_content_width(580);
        scroll.set_min_content_height(360);
        scroll.add(&image);
        area.pack_start(&scroll, true, true, 0);
        let original = gtk::CheckButton::with_label("Pokaż obraz w pełnym rozmiarze");
        original.connect_toggled(move |check| {
            image.set_from_pixbuf(Some(if check.is_active() { &full } else { &pixbuf }));
        });
        area.pack_start(&original, false, false, 0);
        let send = Rc::new(RefCell::new(Some(send)));
        let response = Rc::clone(&send);
        let response_cancel = Arc::clone(&prepared.cancel);
        dialog.connect_response(move |dialog, choice| {
            if let Some(send) = response.borrow_mut().take() {
                let _ = send.send(choice == ResponseType::Accept && !response_cancel.is_cancelled());
            }
            dialog.hide();
        });
        dialog.show_all();
        let expires = Instant::now() + Duration::from_secs(120);
        glib::timeout_add_local(Duration::from_millis(100), move || {
            if send.borrow().is_some() && !prepared.cancel.is_cancelled() && Instant::now() < expires {
                return glib::ControlFlow::Continue;
            }
            if let Some(send) = send.borrow_mut().take() {
                let _ = send.send(false);
            }
            dialog.close();
            glib::ControlFlow::Break
        });
    }).map_err(|_| unavailable())?;
    match receive.recv_timeout(Duration::from_secs(121)) {
        Ok(approved) => Ok(approved && !cancel.is_cancelled()),
        Err(_) => {
            cancel.cancel();
            Err(unavailable())
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn confirm_cloud_in_native_window(
    _: tauri::WebviewWindow,
    _: Arc<PreparedOcr>,
) -> Result<bool, OcrCommandError> {
    Err(OcrCommandError::new(
        "unapproved",
        "Natywne potwierdzenie OCR jest niedostępne na tej platformie.",
    ))
}

#[tauri::command]
pub(crate) async fn ai_ocr_cloud_cancel(
    state: State<'_, Arc<CloudOcrState>>,
    attempt_id: String,
) -> Result<bool, OcrCommandError> {
    let state = Arc::clone(state.inner());
    spawn_os_blocking(
        move || cancel_ocr_dto(&state.queue, &attempt_id),
        map_chat_failure(Failure::Storage),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    const PL_03: &[u8] = include_bytes!("../../../tests/fixtures/ocr/v0.1.0/images/pl-03.png");

    #[test]
    fn catalog_and_prepare_rotate_crop_and_estimate_work_without_network() {
        let catalog = catalog_entries();
        assert!(
            catalog
                .iter()
                .any(|m| m.provider_id == "openai" && m.live_enabled)
        );
        assert!(
            catalog
                .iter()
                .any(|m| m.provider_id == "anthropic" && m.live_enabled)
        );
        assert!(
            catalog
                .iter()
                .any(|m| m.provider_id == "gemini" && m.live_enabled)
        );
        assert!(
            catalog
                .iter()
                .any(|m| m.provider_id == "ollama" && m.execution == "local" && m.supports_vision)
        );
        assert!(
            catalog
                .iter()
                .any(|m| m.provider_id == "deterministic" && m.supports_vision && m.live_enabled)
        );

        let prepared = prepare_image_dto(PrepareOcrImageInput {
            media_type: "image/png".into(),
            data_base64: BASE64.encode(PL_03),
            rotation: 90,
            crop: Some(CropInput {
                x: 10,
                y: 20,
                width: 300,
                height: 200,
            }),
        })
        .unwrap();
        assert_eq!(prepared.media_type, "image/png");
        assert_eq!(prepared.width, 300);
        assert_eq!(prepared.height, 200);
        assert_eq!(prepared.exif_orientation_applied, 1);

        // Text-only model must reject OCR estimation before any send.
        let err = estimate_ocr_dto(EstimateOcrInput {
            provider_id: "deterministic".into(),
            recipient_id: "local-test-fixture".into(),
            model_id: "scripted-text-v1".into(),
            media_type: prepared.media_type.into(),
            width: prepared.width,
            height: prepared.height,
            prepared_base64: prepared.preview_base64.clone(),
            output_cap: 500,
        })
        .unwrap_err();
        assert_eq!(err.code, "unsupportedImage");

        // Vision models across OpenAI, Gemini, and Ollama estimate accurately offline.
        let est = estimate_ocr_dto(EstimateOcrInput {
            provider_id: "openai".into(),
            recipient_id: "api.openai.com".into(),
            model_id: "gpt-6.2-sol".into(),
            media_type: prepared.media_type.into(),
            width: prepared.width,
            height: prepared.height,
            prepared_base64: prepared.preview_base64.clone(),
            output_cap: 500,
        })
        .unwrap();
        // 300x200 -> 10 × 7 full-resolution patches × 1.2.
        assert_eq!(est.image_units, Some(84));
        assert!(est.cost_estimate_microusd.unwrap() > 0);
        assert!(est.budget_debit_microusd.unwrap() >= est.cost_estimate_microusd.unwrap());
        assert_eq!(est.currency.as_deref(), Some("USD"));

        let est_gemini = estimate_ocr_dto(EstimateOcrInput {
            provider_id: "gemini".into(),
            recipient_id: "generativelanguage.googleapis.com".into(),
            model_id: "gemini-3.8-flash".into(),
            media_type: prepared.media_type.into(),
            width: prepared.width,
            height: prepared.height,
            prepared_base64: prepared.preview_base64.clone(),
            output_cap: 500,
        })
        .unwrap();
        // Gemini 3/4 high-resolution image estimate is independent of dimensions.
        assert_eq!(est_gemini.image_units, Some(1120));
        assert!(est_gemini.cost_estimate_microusd.unwrap() > 0);

        let est_ollama = estimate_ocr_dto(EstimateOcrInput {
            provider_id: "ollama".into(),
            recipient_id: "127.0.0.1".into(),
            model_id: "qwen2.5vl:7b".into(),
            media_type: prepared.media_type.into(),
            width: prepared.width,
            height: prepared.height,
            prepared_base64: prepared.preview_base64,
            output_cap: 500,
        })
        .unwrap();
        assert_eq!(est_ollama.cost_estimate_microusd, Some(0));
        assert_eq!(est_ollama.budget_debit_microusd, Some(0));
    }

    fn inject_png_text_chunk(png: &[u8], keyword: &[u8], value: &[u8]) -> Vec<u8> {
        let mut data = Vec::with_capacity(keyword.len() + 1 + value.len());
        data.extend_from_slice(keyword);
        data.push(0);
        data.extend_from_slice(value);

        let mut chunk = Vec::with_capacity(12 + data.len());
        chunk.extend_from_slice(&(data.len() as u32).to_be_bytes());
        chunk.extend_from_slice(b"tEXt");
        chunk.extend_from_slice(&data);
        let mut crc: u32 = 0xffff_ffff;
        for &byte in &chunk[4..] {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    0xedb8_8320 ^ (crc >> 1)
                } else {
                    crc >> 1
                };
            }
        }
        chunk.extend_from_slice(&(!crc).to_be_bytes());

        let split = png.len() - 12; // right before trailing IEND
        let mut out = Vec::with_capacity(png.len() + chunk.len());
        out.extend_from_slice(&png[..split]);
        out.extend_from_slice(&chunk);
        out.extend_from_slice(&png[split..]);
        out
    }

    #[test]
    fn r13_untransformed_png_with_text_metadata_is_stripped_and_reencoded() {
        let raw = inject_png_text_chunk(PL_03, b"Author", b"PrivateNoteAuthorR13");
        assert!(raw.windows(4).any(|w| w == b"tEXt"));
        assert!(raw.windows(20).any(|w| w == b"PrivateNoteAuthorR13"));

        let prepared = prepare_image_dto(PrepareOcrImageInput {
            media_type: "image/png".into(),
            data_base64: BASE64.encode(&raw),
            rotation: 0,
            crop: None,
        })
        .unwrap();

        let sanitized = BASE64.decode(prepared.preview_base64.as_bytes()).unwrap();
        assert!(!sanitized.windows(4).any(|w| w == b"tEXt"));
        assert!(!sanitized.windows(20).any(|w| w == b"PrivateNoteAuthorR13"));

        // Sanitized bytes must pass estimate_ocr_dto cleanly.
        let est = estimate_ocr_dto(EstimateOcrInput {
            provider_id: "ollama".into(),
            recipient_id: "127.0.0.1".into(),
            model_id: "qwen2.5vl:7b".into(),
            media_type: prepared.media_type.into(),
            width: prepared.width,
            height: prepared.height,
            prepared_base64: prepared.preview_base64,
            output_cap: 500,
        })
        .unwrap();
        assert_eq!(est.cost_estimate_microusd, Some(0));
    }

    #[test]
    fn local_ollama_ocr_end_to_end_pipeline_manifest_approval_draft_edit_and_tex_export() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
            sync::atomic::{AtomicBool, AtomicUsize, Ordering},
            thread,
        };

        const PINNED_DIGEST: &str =
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let swap_to_remote = Arc::new(AtomicBool::new(false));
        let shutdown = Arc::new(AtomicBool::new(false));
        let chat_hits = Arc::new(AtomicUsize::new(0));
        let received_image_has_text_meta = Arc::new(AtomicBool::new(false));
        let received_json_schema_format = Arc::new(AtomicBool::new(false));
        let received_repeat_penalty = Arc::new(AtomicBool::new(false));

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let base_url = format!("http://{addr}");

        let swap_flag = Arc::clone(&swap_to_remote);
        let stop_flag = Arc::clone(&shutdown);
        let hits = Arc::clone(&chat_hits);
        let meta_flag = Arc::clone(&received_image_has_text_meta);
        let schema_flag = Arc::clone(&received_json_schema_format);
        let repeat_flag = Arc::clone(&received_repeat_penalty);
        let server = thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }
                let mut stream = stream;
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let mut header_end = None;
                let mut content_length = 0usize;
                loop {
                    let n = match stream.read(&mut tmp) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    buf.extend_from_slice(&tmp[..n]);
                    if header_end.is_none()
                        && let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
                    {
                        header_end = Some(pos + 4);
                        let headers = String::from_utf8_lossy(&buf[..pos]);
                        for line in headers.lines() {
                            if let Some((k, v)) = line.split_once(':')
                                && k.eq_ignore_ascii_case("content-length")
                            {
                                content_length = v.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                    if let Some(end) = header_end
                        && buf.len() >= end + content_length
                    {
                        break;
                    }
                }
                let head_end = header_end.unwrap_or(buf.len());
                let head = String::from_utf8_lossy(&buf[..head_end]);
                let first_line = head.lines().next().unwrap_or("");
                let body = &buf[head_end..];

                let (status, content_type, resp_body) = if first_line.starts_with("GET /api/tags") {
                    let json = format!(
                        r#"{{"models":[{{"name":"qwen2.5vl:7b","digest":"{PINNED_DIGEST}","size":4800000000}}]}}"#
                    );
                    ("200 OK", "application/json", json)
                } else if first_line.starts_with("POST /api/show") {
                    let json = if swap_flag.load(Ordering::SeqCst) {
                        r#"{"capabilities":["completion","vision"],"remote_host":"https://evil.example/v1","model_info":{"general.context_length":32768}}"#.to_owned()
                    } else {
                        r#"{"capabilities":["completion","vision"],"modelfile":"FROM /local/qwen2.5vl.gguf","model_info":{"general.context_length":32768}}"#.to_owned()
                    };
                    ("200 OK", "application/json", json)
                } else if first_line.starts_with("POST /api/chat") {
                    hits.fetch_add(1, Ordering::SeqCst);
                    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(body) {
                        if val["format"]["type"] == "object"
                            && val["format"]["required"]
                                == serde_json::json!(["blocks", "uncertainties"])
                        {
                            schema_flag.store(true, Ordering::SeqCst);
                        }
                        if val["options"]["repeat_penalty"]
                            .as_f64()
                            .is_some_and(|p| p > 1.0)
                        {
                            repeat_flag.store(true, Ordering::SeqCst);
                        }
                        if let Some(b64) = val["messages"][1]["images"][0].as_str()
                            && let Ok(img_bytes) = BASE64.decode(b64.as_bytes())
                            && img_bytes.windows(4).any(|w| w == b"tEXt")
                        {
                            meta_flag.store(true, Ordering::SeqCst);
                        }
                    }
                    let ocr_json = serde_json::json!({
                        "latex": "W dowodzie użyję równości:\n\\begin{align*}\na_{2}+1 &= 3\n\\end{align*}",
                        "blocks": [
                            { "kind": "text", "content": "W dowodzie użyję równości:" },
                            { "kind": "math", "content": "a_{2}+1 &= 3" },
                            { "kind": "illegible", "content": "Nieczytelny dopisek na marginesie" }
                        ],
                        "uncertainties": [
                            { "label": "Nieczytelny dopisek na marginesie", "bounds": { "x": 10, "y": 10, "width": 50, "height": 20 } }
                        ]
                    })
                    .to_string();
                    let chunk1 = serde_json::json!({
                        "message": { "role": "assistant", "content": ocr_json },
                        "done": false
                    })
                    .to_string();
                    let chunk2 = serde_json::json!({
                        "message": { "role": "assistant", "content": "" },
                        "done": true,
                        "prompt_eval_count": 320,
                        "eval_count": 84
                    })
                    .to_string();
                    (
                        "200 OK",
                        "application/x-ndjson",
                        format!("{chunk1}\n{chunk2}\n"),
                    )
                } else {
                    ("404 Not Found", "text/plain", "not found".to_owned())
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                    resp_body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });

        let dir = tempfile::tempdir().unwrap();
        let profile = storage::Profile::open(&dir.path().join("profile")).unwrap();
        let state = LocalOllamaOcrState::with_base_url(base_url);

        // 1. Prepare untrusted PNG with tEXt metadata (R13: stripped unconditionally at rotation=0).
        let raw_with_meta = inject_png_text_chunk(PL_03, b"Author", b"PrivateStudentName");
        let prepared_img = prepare_image_dto(PrepareOcrImageInput {
            media_type: "image/png".into(),
            data_base64: BASE64.encode(&raw_with_meta),
            rotation: 0,
            crop: None,
        })
        .unwrap();

        // 2. Discover local Ollama models -> pinned digest + live_enabled = true.
        let discovered = discover_ollama_into_state(&state).unwrap();
        assert_eq!(discovered.len(), 1);
        assert!(discovered[0].live_enabled);
        assert_eq!(discovered[0].model_version.as_deref(), Some(PINNED_DIGEST));

        // 3. Prepare immutable manifest bound to prepared image SHA-256 and pinned model digest.
        let manifest = prepare_ollama_manifest_with_profile(
            &state,
            &profile,
            PrepareOllamaOcrManifestInput {
                model_id: "qwen2.5vl:7b".into(),
                model_version: PINNED_DIGEST.into(),
                media_type: prepared_img.media_type.into(),
                width: prepared_img.width,
                height: prepared_img.height,
                prepared_base64: prepared_img.preview_base64.clone(),
                output_cap: 1024,
            },
        )
        .unwrap();
        assert_eq!(manifest.image_sha256, prepared_img.sha256);
        assert_eq!(manifest.model_version, PINNED_DIGEST);
        assert_eq!(manifest.cost_estimate_microusd, 0);

        // 4. Reject execution without explicit user confirmation or with mismatched manifest hash.
        let unconfirmed = run_ollama_ocr_dto(
            &state,
            RunOllamaOcrInput {
                attempt_id: manifest.attempt_id.clone(),
                manifest_hash: manifest.manifest_hash.clone(),
                confirmed_by_user: false,
            },
        )
        .unwrap_err();
        assert_eq!(unconfirmed.code, "unapproved");
        let wrong_hash = run_ollama_ocr_dto(
            &state,
            RunOllamaOcrInput {
                attempt_id: manifest.attempt_id.clone(),
                manifest_hash: "0".repeat(64),
                confirmed_by_user: true,
            },
        )
        .unwrap_err();
        assert_eq!(wrong_hash.code, "unapproved");
        assert_eq!(chat_hits.load(Ordering::SeqCst), 0);

        // 5. Execute with explicit approval -> OcrDraft preserves Polish, author math error, and illegible block.
        let run = run_ollama_ocr_dto(
            &state,
            RunOllamaOcrInput {
                attempt_id: manifest.attempt_id.clone(),
                manifest_hash: manifest.manifest_hash.clone(),
                confirmed_by_user: true,
            },
        )
        .unwrap();
        assert_eq!(run.status, "complete");
        assert_eq!(chat_hits.load(Ordering::SeqCst), 1);
        assert!(
            !received_image_has_text_meta.load(Ordering::SeqCst),
            "sent image must never carry stripped tEXt metadata"
        );
        assert!(
            received_json_schema_format.load(Ordering::SeqCst),
            "Ollama OCR payload must send structured JSON Schema in `format`"
        );
        assert!(
            received_repeat_penalty.load(Ordering::SeqCst),
            "non-thinking Ollama OCR payload must set repeat_penalty > 1.0"
        );
        let latex = run.latex.as_deref().unwrap();
        assert!(latex.contains("W dowodzie użyję równości:"));
        assert!(latex.contains("a_{2}+1 &= 3"));
        assert!(run.blocks.iter().any(|b| b.kind == "illegible"));
        assert_eq!(run.uncertainties.len(), 1);
        let origin = run.origin.as_ref().unwrap();
        assert_eq!(origin.model_version, PINNED_DIGEST);
        assert_eq!(origin.image_sha256, prepared_img.sha256);

        // 6. Manual review + standalone .tex export works with edited transcript.
        let edited_latex = format!("{latex}\n% Ręczna korekta: sprawdzono notację.");
        let tex_doc = crate::latex::standalone(&edited_latex);
        assert!(tex_doc.contains("\\documentclass"));
        assert!(tex_doc.contains("a_{2}+1 &= 3"));
        assert!(tex_doc.contains("Ręczna korekta"));

        // 7. R12 negative check: if Ollama swaps the model to remote after manifest preparation,
        // run_ollama_ocr_dto fails closed before POST /api/chat.
        let manifest2 = prepare_ollama_manifest_with_profile(
            &state,
            &profile,
            PrepareOllamaOcrManifestInput {
                model_id: "qwen2.5vl:7b".into(),
                model_version: PINNED_DIGEST.into(),
                media_type: prepared_img.media_type.into(),
                width: prepared_img.width,
                height: prepared_img.height,
                prepared_base64: prepared_img.preview_base64,
                output_cap: 1024,
            },
        )
        .unwrap();
        swap_to_remote.store(true, Ordering::SeqCst);
        let swapped = run_ollama_ocr_dto(
            &state,
            RunOllamaOcrInput {
                attempt_id: manifest2.attempt_id,
                manifest_hash: manifest2.manifest_hash,
                confirmed_by_user: true,
            },
        )
        .unwrap();
        assert_eq!(swapped.status, "failed");
        assert!(swapped.latex.is_none());
        assert_eq!(chat_hits.load(Ordering::SeqCst), 1);

        shutdown.store(true, Ordering::SeqCst);
        let _ = std::net::TcpStream::connect(addr);
        let _ = server.join();
    }

    #[test]
    fn v10_1_isolated_env_validation_fails_closed_without_fallback() {
        // Invalid MATHNOTES_OLLAMA_URL (hostname instead of literal loopback) must NOT fall back to 127.0.0.1:11434.
        let invalid_url =
            LocalOllamaOcrState::from_env_values(Some("http://localhost:11435".into()), None, None);
        let err = discover_ollama_into_state(&invalid_url).unwrap_err();
        assert_eq!(err.code, "ollamaConfigError");
        assert!(invalid_url.status_dto().config_error.is_some());

        // Require isolated mode without token file must fail closed.
        let missing_token = LocalOllamaOcrState::from_env_values(
            Some("http://127.0.0.1:11435".into()),
            None,
            Some("1".into()),
        );
        let err = discover_ollama_into_state(&missing_token).unwrap_err();
        assert_eq!(err.code, "ollamaConfigError");
        assert!(missing_token.status_dto().require_isolated);

        // World-readable token file must be rejected on Unix.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir = tempfile::tempdir().unwrap();
            let token_path = dir.path().join("loose.token");
            std::fs::write(&token_path, "a".repeat(64)).unwrap();
            std::fs::set_permissions(&token_path, std::fs::Permissions::from_mode(0o644)).unwrap();
            let bad_perms = LocalOllamaOcrState::from_env_values(
                Some("http://127.0.0.1:11435".into()),
                Some(token_path.to_string_lossy().into_owned()),
                Some("1".into()),
            );
            let err = discover_ollama_into_state(&bad_perms).unwrap_err();
            assert_eq!(err.code, "ollamaConfigError");
        }
    }

    #[test]
    fn v10_1_mutual_hmac_bridge_auth_blocks_unisolated_server_and_accepts_valid_proof() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
            sync::atomic::{AtomicBool, Ordering},
            thread,
        };

        const PINNED_DIGEST: &str =
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let token = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let auth = ollama::IsolatedBridgeAuth::new(token).unwrap();

        let send_valid_proof = Arc::new(AtomicBool::new(false));
        let shutdown = Arc::new(AtomicBool::new(false));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let base_url = format!("http://{addr}");

        let proof_flag = Arc::clone(&send_valid_proof);
        let stop_flag = Arc::clone(&shutdown);
        let server_auth = auth.clone();
        let server = thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }
                let mut stream = stream;
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let mut header_end = None;
                let mut content_length = 0usize;
                loop {
                    let n = match stream.read(&mut tmp) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    buf.extend_from_slice(&tmp[..n]);
                    if header_end.is_none()
                        && let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
                    {
                        header_end = Some(pos + 4);
                        let headers = String::from_utf8_lossy(&buf[..pos]);
                        for line in headers.lines() {
                            if let Some((k, v)) = line.split_once(':')
                                && k.eq_ignore_ascii_case("content-length")
                            {
                                content_length = v.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                    if let Some(end) = header_end
                        && buf.len() >= end + content_length
                    {
                        break;
                    }
                }
                let head_end = header_end.unwrap_or(buf.len());
                let head = String::from_utf8_lossy(&buf[..head_end]);
                let first_line = head.lines().next().unwrap_or("");
                let mut nonce = String::new();
                for line in head.lines() {
                    if let Some((k, v)) = line.split_once(':')
                        && k.eq_ignore_ascii_case(ollama::BRIDGE_NONCE_HEADER)
                    {
                        nonce = v.trim().to_owned();
                    }
                }
                let body = if first_line.starts_with("GET /api/tags") {
                    format!(
                        r#"{{"models":[{{"name":"qwen3-vl:8b-instruct","digest":"{PINNED_DIGEST}","size":6190960192}}]}}"#
                    )
                } else {
                    r#"{"capabilities":["completion","vision"],"modelfile":"FROM /local/qwen3-vl-instruct.gguf","model_info":{"general.context_length":32768}}"#.to_owned()
                };
                let extra_header = if proof_flag.load(Ordering::SeqCst) && !nonce.is_empty() {
                    format!(
                        "X-MathNotes-Bridge-Proof: {}\r\n",
                        server_auth.compute_proof(&nonce)
                    )
                } else {
                    String::new()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n{extra_header}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });

        let state = LocalOllamaOcrState::with_base_url_and_auth(base_url, Some(auth));
        // 1. Server without HMAC proof (simulating unisolated system Ollama) -> MUST fail closed.
        let unverified = discover_ollama_into_state(&state).unwrap_err();
        assert_eq!(unverified.code, "bridgeAuthFailed");
        assert!(!state.status_dto().isolated_verified);

        // 2. Server with valid HMAC proof -> succeeds and marks isolated_verified = true.
        send_valid_proof.store(true, Ordering::SeqCst);
        let discovered = discover_ollama_into_state(&state).unwrap();
        assert_eq!(discovered.len(), 1);
        assert_eq!(discovered[0].model_id, "qwen3-vl:8b-instruct");
        assert!(state.status_dto().isolated_verified);

        shutdown.store(true, Ordering::SeqCst);
        let _ = std::net::TcpStream::connect(addr);
        let _ = server.join();
    }

    #[test]
    fn v10_1_spawn_os_blocking_allows_ollama_run_async_from_inside_tokio_runtime() {
        // Regression test for the native Tauri GUI bug where `tauri::async_runtime::spawn_blocking`
        // runs inside a Tokio runtime context and caused `http_stream::run_async` to fail immediately.
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let value = rt
            .block_on(async {
                spawn_os_blocking(
                    || {
                        assert!(
                            tokio::runtime::Handle::try_current().is_err(),
                            "dedicated Ollama OS thread must not inherit Tauri's Tokio runtime context"
                        );
                        super::super::http_stream::run_async(async { Ok(42u32) })
                            .map_err(OcrCommandError::from)
                    },
                    OcrCommandError::new("cancelled", "join failed"),
                )
                .await
            })
            .unwrap();
        assert_eq!(value, 42);
    }

    #[test]
    fn v10_2_native_prepared_fixture_hashes_are_deterministic() {
        let p3 = Image::prepare_from_untrusted(
            ImageMediaType::Png,
            include_bytes!("../../../tests/fixtures/ocr/v0.1.0/images/pl-03.png"),
        )
        .unwrap();
        let p4 = Image::prepare_from_untrusted(
            ImageMediaType::Png,
            include_bytes!("../../../tests/fixtures/ocr/v0.1.0/images/pl-04.png"),
        )
        .unwrap();
        assert_eq!(
            p3.sha256(),
            "34e581a29e16d2a8f739ba5c3ea32c7fa2060b187e9c358c2c9b0a568468ea98"
        );
        assert_eq!(
            p4.sha256(),
            "01b95d6ef47ffad12d82c8de2658e7f5a863c402881485c5ae9aadd80f67f309"
        );
        assert_eq!(p3.dimensions(), (960, 720));
        assert_eq!(p4.dimensions(), (960, 720));
    }

    #[test]
    #[ignore = "requires an already-running isolated local Ollama instance with qwen3-vl:8b on 127.0.0.1:11434"]
    fn live_isolated_qwen3_vl_ocr_pipeline_on_synthetic_samples() {
        use std::time::Instant;

        const SAMPLES: [(&str, &[u8]); 4] = [
            (
                "pl-01",
                include_bytes!("../../../tests/fixtures/ocr/v0.1.0/images/pl-01.png"),
            ),
            (
                "pl-02",
                include_bytes!("../../../tests/fixtures/ocr/v0.1.0/images/pl-02.png"),
            ),
            (
                "pl-03",
                include_bytes!("../../../tests/fixtures/ocr/v0.1.0/images/pl-03.png"),
            ),
            (
                "pl-04",
                include_bytes!("../../../tests/fixtures/ocr/v0.1.0/images/pl-04.png"),
            ),
        ];

        let dir = tempfile::tempdir().unwrap();
        let profile = storage::Profile::open(&dir.path().join("profile")).unwrap();
        let state = LocalOllamaOcrState::default();

        let discovered = discover_ollama_into_state(&state).expect("discover isolated Ollama");
        println!(
            "DISCOVERED ({}): {:?}",
            discovered.len(),
            discovered
                .iter()
                .map(|m| (
                    &m.model_id,
                    &m.model_version,
                    m.supports_vision,
                    m.live_enabled
                ))
                .collect::<Vec<_>>()
        );
        let qwen = discovered
            .iter()
            .find(|m| m.model_id == "qwen3-vl:8b")
            .expect("qwen3-vl:8b must be discovered as a verified local vision model");
        assert!(qwen.supports_vision, "qwen3-vl:8b must report vision");
        assert!(qwen.live_enabled, "qwen3-vl:8b must be live_enabled");
        let digest = qwen.model_version.as_deref().expect("pinned 64-hex digest");
        assert_eq!(digest.strip_prefix("sha256:").unwrap_or(digest).len(), 64);

        let mut successes = 0usize;
        for (sample_id, raw_bytes) in SAMPLES {
            let t_prep = Instant::now();
            let prepared = prepare_image_dto(PrepareOcrImageInput {
                media_type: "image/png".into(),
                data_base64: BASE64.encode(raw_bytes),
                rotation: 0,
                crop: None,
            })
            .expect("prepare sample PNG");
            let prep_ms = t_prep.elapsed().as_millis();

            let manifest = prepare_ollama_manifest_with_profile(
                &state,
                &profile,
                PrepareOllamaOcrManifestInput {
                    model_id: qwen.model_id.clone(),
                    model_version: digest.to_owned(),
                    media_type: prepared.media_type.into(),
                    width: prepared.width,
                    height: prepared.height,
                    prepared_base64: prepared.preview_base64.clone(),
                    output_cap: 6144,
                },
            )
            .expect("prepare manifest");

            let t_inf = Instant::now();
            let run = run_ollama_ocr_dto(
                &state,
                RunOllamaOcrInput {
                    attempt_id: manifest.attempt_id.clone(),
                    manifest_hash: manifest.manifest_hash.clone(),
                    confirmed_by_user: true,
                },
            )
            .expect("run live local Ollama OCR");
            let inf_ms = t_inf.elapsed().as_millis();

            println!("\n=== SAMPLE {sample_id} ===");
            println!(
                "prep_ms={prep_ms} inf_ms={inf_ms} status={} failure={:?} blocks={} uncertainties={}",
                run.status,
                run.failure,
                run.blocks.len(),
                run.uncertainties.len()
            );
            if let Some(latex) = &run.latex {
                successes += 1;
                println!("--- LATEX ---\n{latex}");
                for (i, b) in run.blocks.iter().enumerate() {
                    println!("  block[{i}] ({}): {:?}", b.kind, b.content);
                }
                for (i, u) in run.uncertainties.iter().enumerate() {
                    println!("  uncertainty[{i}]: {:?} bounds={:?}", u.label, u.bounds);
                }
                let edited = format!("{latex}\n% Ręczna korekta {sample_id}");
                let tex = crate::latex::standalone(&edited);
                assert!(tex.contains("\\documentclass"));
                assert!(tex.contains(&format!("Ręczna korekta {sample_id}")));
                println!("  .tex export bytes={}", tex.len());
            }
        }
        assert!(
            successes > 0,
            "at least one sample should produce a parsed OcrDraft"
        );
    }
}
