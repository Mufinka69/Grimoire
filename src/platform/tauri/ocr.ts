import { invoke } from "@tauri-apps/api/core";
import type {
  NativeOcrPreparePort,
  CloudOcrBudget,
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
  structuredOutput: boolean;
  outputLimit: number;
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
      ? "chmurowy · wejście obrazowe"
      : "chmurowy · niedostępny";
  }
  return {
    providerId: entry.providerId,
    recipientId: entry.recipientId,
    modelId: entry.modelId,
    label: `${entry.providerId} · ${entry.modelId} (${mode})`,
    modelVersion: entry.modelVersion ?? undefined,
    execution: entry.execution,
    supportsVision: entry.supportsVision,
    structuredOutput: entry.structuredOutput,
    outputLimit: entry.outputLimit,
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
  const cloudAttempts = new Set<string>();
  const activeCloudAttempts = new Set<string>();
  return {
    cloudBudget: () => invoke<CloudOcrBudget>("ai_ocr_cloud_budget"),
    credentialStatus: (input) => invoke("ai_credential_status", { input }),
    setCredential: (input) => invoke("ai_credential_set", { input }),
    removeCredential: (input) => invoke("ai_credential_remove", { input }),
    async prepareCloudManifest(input) {
      const manifest = await invoke<OllamaOcrManifest>("ai_ocr_cloud_prepare_manifest", { input });
      cloudAttempts.add(manifest.attemptId);
      return manifest;
    },
    async runCloudOcr(input) {
      if (activeCloudAttempts.has(input.attemptId)) throw new Error("Ta próba OCR jest już uruchomiona.");
      activeCloudAttempts.add(input.attemptId);
      try {
        return await invoke<OllamaOcrRunResult>("ai_ocr_cloud_run", { input });
      } catch (error) {
        await invoke("ai_ocr_cloud_cancel", { attemptId: input.attemptId }).catch(() => {});
        throw error;
      } finally {
        activeCloudAttempts.delete(input.attemptId);
        cloudAttempts.delete(input.attemptId);
      }
    },
    async cancelOcr(attemptId) {
      if (cloudAttempts.has(attemptId) || activeCloudAttempts.has(attemptId)) {
        const cancelled = await invoke<boolean>("ai_ocr_cloud_cancel", { attemptId });
        if (!activeCloudAttempts.has(attemptId)) cloudAttempts.delete(attemptId);
        return cancelled;
      }
      return invoke<boolean>("ai_ocr_ollama_cancel", { attemptId });
    },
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
