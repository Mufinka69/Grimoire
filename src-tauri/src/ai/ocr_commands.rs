//! Native IPC commands for T30 OCR image preparation, model catalog and local
//! preflight cost estimation. Performs zero external network calls.

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use serde::{Deserialize, Serialize};

use super::{
    anthropic::AnthropicProvider,
    gemini::GeminiProvider,
    ocr::{Image, ImageError, ImageMediaType, ImagePrepareOptions, PixelRect, Rotation},
    ollama::{self, OllamaProvider},
    openai::OpenAiProvider,
    provider::{
        self, DeterministicProvider, Execution, Input, ModelSpec, Provider, ProviderError,
        ProviderRegistry, Request,
    },
};

const MAX_BASE64_INPUT_BYTES: usize = 12 * 1024 * 1024;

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

fn map_catalog_entry(spec: &ModelSpec) -> OcrCatalogEntry {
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
        live_enabled: spec.provider_id == provider::PROVIDER_ID && !spec.requires_credential,
    }
}

pub(crate) fn catalog_entries() -> Vec<OcrCatalogEntry> {
    default_registry()
        .models()
        .iter()
        .map(map_catalog_entry)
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

/// Discovers locally installed, strictly non-cloud Ollama models on loopback
/// `127.0.0.1:11434`. Never downloads models and never contacts remote hosts.
#[tauri::command]
pub(crate) async fn ai_ollama_discover() -> Result<Vec<OcrCatalogEntry>, OcrCommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        OllamaProvider::discover_loopback(ollama::DEFAULT_BASE_URL)
            .map(|models| models.iter().map(map_catalog_entry).collect())
            .map_err(|_| OcrCommandError {
                code: "ollamaUnavailable",
                message: "Lokalny serwer Ollama (127.0.0.1:11434) nie jest dostępny.",
            })
    })
    .await
    .map_err(|_| OcrCommandError {
        code: "ollamaUnavailable",
        message: "Przerwano wykrywanie lokalnych modeli Ollama.",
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
}
