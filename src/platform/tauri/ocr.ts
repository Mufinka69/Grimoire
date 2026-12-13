import { invoke } from "@tauri-apps/api/core";
import type {
  NativeOcrPreparePort,
  OcrCostEstimate,
  OcrModelOption,
  OllamaBridgeStatus,
  OllamaOcrManifest,
  OllamaOcrRunResult,
} from "../contracts/ocr";

interface RawCatalogEntry {
  providerId: string;
  recipientId: string;
  modelId: string;
  modelVersion?: string | null;
  execution: "local" | "remote";
  supportsVision: boolean;
  requiresCredential: boolean;
  priceVersion?: string | null;
  inputMicrousdPerMillion?: number | null;
  outputMicrousdPerMillion?: number | null;
  liveEnabled: boolean;
}

function toOption(entry: RawCatalogEntry): OcrModelOption {
  let mode: string;
  if (entry.providerId === "deterministic") {
    mode = entry.supportsVision
      ? "lokalny testowy · wizja · deterministyczny"
      : "lokalny testowy · tylko tekst · brak wizji";
  } else if (entry.providerId === "ollama") {
    if (!entry.modelVersion) {
      mode = "kandydat lokalny Ollama · niezweryfikowany — użyj wykrywania";
    } else if (entry.supportsVision && entry.liveEnabled) {
      mode = `lokalny Ollama loopback · digest ${entry.modelVersion.slice(0, 12)}… · wizja · 0 USD`;
    } else {
      mode = "lokalny Ollama loopback · tylko tekst · brak wizji";
    }
  } else {
    mode = entry.liveEnabled
      ? "zdalny · wizja"
      : "wizja · zdalny zablokowany do O03";
  }
  return {
    providerId: entry.providerId,
    recipientId: entry.recipientId,
    modelId: entry.modelId,
    label: `${entry.providerId} · ${entry.modelId} (${mode})`,
    modelVersion: entry.modelVersion ?? undefined,
    execution: entry.execution,
    supportsVision: entry.supportsVision,
    requiresCredential: entry.requiresCredential,
    priceVersion: entry.priceVersion ?? undefined,
    inputMicrousdPerMillion: entry.inputMicrousdPerMillion ?? undefined,
    outputMicrousdPerMillion: entry.outputMicrousdPerMillion ?? undefined,
    liveEnabled: entry.liveEnabled,
  };
}

function sortCatalog(entries: OcrModelOption[]): OcrModelOption[] {
  return [...entries].sort((a, b) => {
    const score = (m: OcrModelOption) =>
      m.providerId === "deterministic" && m.supportsVision ? 0
        : m.providerId === "deterministic" ? 1
        : m.providerId === "ollama" ? 2
        : 3;
    return score(a) - score(b);
  });
}

export function createDesktopOcrPreparePort(): NativeOcrPreparePort {
  return {
    async catalog() {
      const rows = await invoke<RawCatalogEntry[]>("ai_ocr_catalog");
      return sortCatalog(rows.map(toOption));
    },
    ollamaStatus: () => invoke<OllamaBridgeStatus>("ai_ollama_status"),
    async discoverOllama() {
      const rows = await invoke<RawCatalogEntry[]>("ai_ollama_discover");
      return rows.map(toOption);
    },
    prepare: (input) => invoke("ai_ocr_prepare", { input }),
    estimate: (input) => invoke<OcrCostEstimate>("ai_ocr_estimate", { input }),
    prepareOllamaManifest: (input) =>
      invoke<OllamaOcrManifest>("ai_ocr_ollama_prepare_manifest", { input }),
    runOllamaOcr: (input) => invoke<OllamaOcrRunResult>("ai_ocr_ollama_run", { input }),
    cancelOllamaOcr: (attemptId) => invoke<boolean>("ai_ocr_ollama_cancel", { attemptId }),
  };
}
