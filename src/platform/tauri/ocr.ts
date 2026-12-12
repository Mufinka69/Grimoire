import { invoke } from "@tauri-apps/api/core";
import type { NativeOcrPreparePort, OcrCostEstimate, OcrModelOption } from "../contracts/ocr";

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
  const mode = entry.execution === "local"
    ? (entry.supportsVision ? "lokalny testowy · wizja" : "lokalny testowy · tylko tekst")
    : (entry.liveEnabled ? "zdalny · wizja" : "wizja · zdalny zablokowany do R04/O03");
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

export function createDesktopOcrPreparePort(): NativeOcrPreparePort {
  return {
    async catalog() {
      const rows = await invoke<RawCatalogEntry[]>("ai_ocr_catalog");
      return rows.map(toOption);
    },
    prepare: (input) => invoke("ai_ocr_prepare", { input }),
    estimate: (input) => invoke<OcrCostEstimate>("ai_ocr_estimate", { input }),
  };
}
