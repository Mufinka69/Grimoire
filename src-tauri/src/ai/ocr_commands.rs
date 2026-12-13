//! Native IPC commands for T30 OCR image preparation, model catalog, local
//! preflight cost estimation, and the local-only Ollama loopback OCR pipeline.
//! Performs zero external network calls.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use uuid::Uuid;

use crate::{library_commands, storage};

use super::{
    anthropic::AnthropicProvider,
    chat::{Chat, Failure, Status},
    context::{PreparedOcr, Target},
    gemini::GeminiProvider,
    ocr::{Block, Image, ImageError, ImageMediaType, ImagePrepareOptions, PixelRect, Rotation},
    ollama::{self, OllamaProvider},
    openai::OpenAiProvider,
    provider::{
        self, DeterministicProvider, Execution, Input, ModelSpec, Provider, ProviderError,
        ProviderRegistry, Request,
    },
};

const MAX_BASE64_INPUT_BYTES: usize = 12 * 1024 * 1024;
const MAX_PENDING_LOCAL_OCR: usize = 4;

struct PendingLocalOcr {
    chat: Arc<Chat<'static, ProviderRegistry>>,
    prepared: Arc<PreparedOcr>,
}

/// Process-local state holding verified discovered Ollama models (with pinned
/// digests) and pending/active local OCR attempts. Never touches remote hosts
/// or credentials.
pub(crate) struct LocalOllamaOcrState {
    base_url: String,
    discovered: Mutex<Vec<ModelSpec>>,
    pending: Mutex<HashMap<Uuid, PendingLocalOcr>>,
    active: Mutex<HashMap<Uuid, PendingLocalOcr>>,
}

impl Default for LocalOllamaOcrState {
    fn default() -> Self {
        let base_url = std::env::var("MATHNOTES_OLLAMA_URL")
            .ok()
            .filter(|url| {
                let chat_url = format!("{}/api/chat", url.trim_end_matches('/'));
                super::http_stream::validate_endpoint(&chat_url, ollama::RECIPIENT_ID, true).is_ok()
            })
            .unwrap_or_else(|| ollama::DEFAULT_BASE_URL.to_owned());
        Self::with_base_url(base_url)
    }
}

impl LocalOllamaOcrState {
    pub(crate) fn with_base_url(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            discovered: Mutex::new(Vec::new()),
            pending: Mutex::new(HashMap::new()),
            active: Mutex::new(HashMap::new()),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OcrCommandError {
    pub code: &'static str,
    pub message: &'static str,
}

impl From<ImageError> for OcrCommandError {
    fn from(error: ImageError) -> Self {
        let (code, message) = match error {
            ImageError::InvalidMedia => (
                "invalidMedia",
                "Obraz PNG lub JPEG jest uszkodzony, niekompletny albo zawiera niedozwolone dane.",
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
        Self { code, message }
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
            _ => (
                "invalidRequest",
                "Nieprawidłowe parametry przygotowania lub wyceny OCR.",
            ),
        };
        Self { code, message }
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
    pub requires_credential: bool,
    pub price_version: Option<String>,
    pub input_microusd_per_million: Option<u64>,
    pub output_microusd_per_million: Option<u64>,
    /// Remote providers remain gated until R04 and O03 quality/budget approval.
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

fn map_catalog_entry(spec: &ModelSpec, verified_local_ollama: bool) -> OcrCatalogEntry {
    let live_enabled = (spec.provider_id == provider::PROVIDER_ID && !spec.requires_credential)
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
pub(crate) async fn ai_ocr_prepare(
    input: PrepareOcrImageInput,
) -> Result<PreparedOcrImageDto, OcrCommandError> {
    tauri::async_runtime::spawn_blocking(move || prepare_image_dto(input))
        .await
        .map_err(|_| OcrCommandError {
            code: "invalidMedia",
            message: "Przerwano przygotowanie obrazu.",
        })?
}

#[tauri::command]
pub(crate) async fn ai_ocr_estimate(
    input: EstimateOcrInput,
) -> Result<OcrEstimateDto, OcrCommandError> {
    tauri::async_runtime::spawn_blocking(move || estimate_ocr_dto(input))
        .await
        .map_err(|_| OcrCommandError {
            code: "invalidRequest",
            message: "Przerwano wycenę OCR.",
        })?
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
    pub policy_version: String,
    pub schema_version: String,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latex: Option<String>,
    #[serde(default)]
    pub blocks: Vec<OllamaOcrBlockDto>,
    #[serde(default)]
    pub uncertainties: Vec<OllamaOcrUncertaintyDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<OllamaOcrOriginDto>,
}

fn map_chat_failure(error: Failure) -> OcrCommandError {
    match error {
        Failure::Unapproved => OcrCommandError {
            code: "unapproved",
            message: "Wymagane jest jawne zatwierdzenie dokładnie tego manifestu OCR.",
        },
        Failure::Cancelled => OcrCommandError {
            code: "cancelled",
            message: "Lokalne rozpoznawanie OCR zostało anulowane.",
        },
        Failure::Duplicate => OcrCommandError {
            code: "duplicate",
            message: "Ten manifest OCR został już użyty. Przygotuj nowy manifest.",
        },
        Failure::Provider(p) => p.into(),
        Failure::InvalidInput => OcrCommandError {
            code: "invalidRequest",
            message: "Nieprawidłowe parametry lokalnego żądania OCR.",
        },
        Failure::Busy => OcrCommandError {
            code: "busy",
            message: "Inna lokalna operacja OCR jest już aktywna.",
        },
        _ => OcrCommandError {
            code: "storageUnavailable",
            message: "Nie udało się zapisać lokalnej próby OCR w profilu.",
        },
    }
}

pub(crate) fn discover_ollama_into_state(
    state: &LocalOllamaOcrState,
) -> Result<Vec<OcrCatalogEntry>, OcrCommandError> {
    let models =
        OllamaProvider::discover_loopback(&state.base_url).map_err(|_| OcrCommandError {
            code: "ollamaUnavailable",
            message: "Lokalny serwer Ollama (127.0.0.1:11434) nie jest dostępny.",
        })?;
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
    if input.prepared_base64.is_empty() || input.prepared_base64.len() > MAX_BASE64_INPUT_BYTES {
        return Err(ImageError::ByteLimit.into());
    }
    let media_type = match input.media_type.as_str() {
        "image/png" => ImageMediaType::Png,
        "image/jpeg" => ImageMediaType::Jpeg,
        _ => return Err(ImageError::InvalidMedia.into()),
    };
    let discovered_spec = {
        let guard = state.discovered.lock().map_err(|_| OcrCommandError {
            code: "storageUnavailable",
            message: "Błąd dostępu do listy wykrytych modeli Ollama.",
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
        return Err(OcrCommandError {
            code: "unverifiedModel",
            message: "Wybrany model Ollama nie jest zweryfikowany. Uruchom wykrywanie lokalnych modeli Ollama.",
        });
    };
    if spec.image_limits.is_none() {
        return Err(ProviderError::UnsupportedImage.into());
    }
    let bytes = BASE64
        .decode(input.prepared_base64.as_bytes())
        .map_err(|_| ImageError::InvalidMedia)?;
    let image = Image::from_prepared(media_type, input.width, input.height, bytes)?;
    let provider = OllamaProvider::with_models(state.base_url.clone(), vec![spec.clone()])
        .map_err(OcrCommandError::from)?;
    let registry =
        ProviderRegistry::new(vec![Box::new(provider)]).map_err(|_| OcrCommandError {
            code: "invalidRequest",
            message: "Nie udało się zainicjalizować lokalnego rejestru Ollama.",
        })?;
    let conn = profile.open_ai_connection().map_err(|_| OcrCommandError {
        code: "storageUnavailable",
        message: "Nie można otworzyć lokalnej bazy SQLite dla próby OCR.",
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
    let manifest = prepared.manifest();
    let dto = OllamaOcrManifestDto {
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
        policy_version: manifest.policy_version.clone(),
        schema_version: manifest.schema_version.clone(),
    };
    let attempt_id = manifest.attempt;
    let mut pending = state.pending.lock().map_err(|_| OcrCommandError {
        code: "storageUnavailable",
        message: "Błąd kolejki lokalnych manifestów OCR.",
    })?;
    if pending.len() >= MAX_PENDING_LOCAL_OCR {
        pending.clear();
    }
    pending.insert(attempt_id, PendingLocalOcr { chat, prepared });
    Ok(dto)
}

pub(crate) fn run_ollama_ocr_dto(
    state: &LocalOllamaOcrState,
    input: RunOllamaOcrInput,
) -> Result<OllamaOcrRunDto, OcrCommandError> {
    if !input.confirmed_by_user {
        return Err(OcrCommandError {
            code: "unapproved",
            message: "Wymagana jest jawna ręczna zgoda użytkownika przed uruchomieniem lokalnego OCR.",
        });
    }
    let attempt_id = Uuid::parse_str(&input.attempt_id).map_err(|_| OcrCommandError {
        code: "invalidRequest",
        message: "Nieprawidłowy identyfikator próby OCR.",
    })?;
    let entry = {
        let mut pending = state.pending.lock().map_err(|_| OcrCommandError {
            code: "storageUnavailable",
            message: "Błąd kolejki lokalnych manifestów OCR.",
        })?;
        match pending.get(&attempt_id) {
            Some(found) if found.prepared.hash() == input.manifest_hash => {
                pending.remove(&attempt_id).unwrap()
            }
            Some(_) => {
                return Err(OcrCommandError {
                    code: "unapproved",
                    message: "Skrót manifestu nie zgadza się z zatwierdzonym obrazem lub modelem.",
                });
            }
            None => {
                return Err(OcrCommandError {
                    code: "notFound",
                    message: "Manifest OCR nie istnieje lub został już wykorzystany.",
                });
            }
        }
    };
    {
        let mut active = state.active.lock().map_err(|_| OcrCommandError {
            code: "storageUnavailable",
            message: "Błąd rejestru aktywnych prób OCR.",
        })?;
        active.insert(
            attempt_id,
            PendingLocalOcr {
                chat: Arc::clone(&entry.chat),
                prepared: Arc::clone(&entry.prepared),
            },
        );
    }
    let result = (|| -> Result<OllamaOcrRunDto, OcrCommandError> {
        let approval = entry
            .chat
            .approve_ocr(&entry.prepared)
            .map_err(map_chat_failure)?;
        let outcome = entry
            .chat
            .send_ocr(&entry.prepared, approval)
            .map_err(map_chat_failure)?;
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
            return Ok(OllamaOcrRunDto {
                attempt_id: outcome.attempt.id.to_string(),
                status,
                failure: None,
                latex: Some(draft.render_latex()),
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
        Ok(OllamaOcrRunDto {
            attempt_id: outcome.attempt.id.to_string(),
            status,
            failure: outcome.attempt.failure,
            latex: None,
            blocks: Vec::new(),
            uncertainties: Vec::new(),
            origin: None,
        })
    })();
    if let Ok(mut active) = state.active.lock() {
        active.remove(&attempt_id);
    }
    result
}

pub(crate) fn cancel_ollama_ocr_dto(
    state: &LocalOllamaOcrState,
    attempt_id: &str,
) -> Result<bool, OcrCommandError> {
    let id = Uuid::parse_str(attempt_id).map_err(|_| OcrCommandError {
        code: "invalidRequest",
        message: "Nieprawidłowy identyfikator próby OCR.",
    })?;
    if let Ok(active) = state.active.lock()
        && let Some(entry) = active.get(&id)
    {
        let _ = entry.chat.cancel_ocr(&entry.prepared);
        return Ok(true);
    }
    if let Ok(mut pending) = state.pending.lock()
        && let Some(entry) = pending.remove(&id)
    {
        let _ = entry.chat.cancel_ocr(&entry.prepared);
        return Ok(true);
    }
    Ok(false)
}

/// Discovers locally installed, strictly non-cloud Ollama models on loopback
/// `127.0.0.1:11434`. Never downloads models and never contacts remote hosts.
#[tauri::command]
pub(crate) async fn ai_ollama_discover(
    state: State<'_, Arc<LocalOllamaOcrState>>,
) -> Result<Vec<OcrCatalogEntry>, OcrCommandError> {
    let local = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || discover_ollama_into_state(&local))
        .await
        .map_err(|_| OcrCommandError {
            code: "ollamaUnavailable",
            message: "Przerwano wykrywanie lokalnych modeli Ollama.",
        })?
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
        .map_err(|_| OcrCommandError {
            code: "storageUnavailable",
            message: "Nie można otworzyć lokalnego profilu MathNotes.",
        })?;
    let local = Arc::clone(ollama_state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        prepare_ollama_manifest_with_profile(&local, &profile, input)
    })
    .await
    .map_err(|_| OcrCommandError {
        code: "invalidRequest",
        message: "Przerwano przygotowanie lokalnego manifestu OCR.",
    })?
}

#[tauri::command]
pub(crate) async fn ai_ocr_ollama_run(
    ollama_state: State<'_, Arc<LocalOllamaOcrState>>,
    input: RunOllamaOcrInput,
) -> Result<OllamaOcrRunDto, OcrCommandError> {
    let local = Arc::clone(ollama_state.inner());
    tauri::async_runtime::spawn_blocking(move || run_ollama_ocr_dto(&local, input))
        .await
        .map_err(|_| OcrCommandError {
            code: "cancelled",
            message: "Przerwano lokalną inferencję OCR.",
        })?
}

#[tauri::command]
pub(crate) async fn ai_ocr_ollama_cancel(
    ollama_state: State<'_, Arc<LocalOllamaOcrState>>,
    attempt_id: String,
) -> Result<bool, OcrCommandError> {
    let local = Arc::clone(ollama_state.inner());
    tauri::async_runtime::spawn_blocking(move || cancel_ollama_ocr_dto(&local, &attempt_id))
        .await
        .map_err(|_| OcrCommandError {
            code: "invalidRequest",
            message: "Przerwano anulowanie lokalnego OCR.",
        })?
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
                .any(|m| m.provider_id == "openai" && !m.live_enabled)
        );
        assert!(
            catalog
                .iter()
                .any(|m| m.provider_id == "anthropic" && !m.live_enabled)
        );
        assert!(
            catalog
                .iter()
                .any(|m| m.provider_id == "gemini" && !m.live_enabled)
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
        // 300x200 -> 1 OpenAI tile: 85 + 170 = 255 image tokens.
        assert_eq!(est.image_units, Some(255));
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
        // 300x200 <= 384x384 -> flat 258 Gemini tokens.
        assert_eq!(est_gemini.image_units, Some(258));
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

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let base_url = format!("http://{addr}");

        let swap_flag = Arc::clone(&swap_to_remote);
        let stop_flag = Arc::clone(&shutdown);
        let hits = Arc::clone(&chat_hits);
        let meta_flag = Arc::clone(&received_image_has_text_meta);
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
                    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(body)
                        && let Some(b64) = val["messages"][1]["images"][0].as_str()
                        && let Ok(img_bytes) = BASE64.decode(b64.as_bytes())
                        && img_bytes.windows(4).any(|w| w == b"tEXt")
                    {
                        meta_flag.store(true, Ordering::SeqCst);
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
