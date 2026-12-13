import type {
  LocalOcrAdapter,
  OcrCostEstimate,
  OcrImageSource,
  OcrModelOption,
  OcrProposal,
} from "../contracts/ocr";

export const DEFAULT_OCR_OUTPUT_CAP = 1024;
// Mirrors Rust `ocr::POLICY` + `http_stream::OCR_JSON_FORMAT_INSTRUCTION` + prompt bytes (~1.9 KiB -> ~920 tok + framing).
const OCR_PROMPT_AND_SCHEMA_TOKENS = 920;

// Mirrors Rust `ocr_commands::default_registry()` catalog (exact provider/recipient/model IDs & pricing).
export const defaultOcrCatalog: readonly OcrModelOption[] = [
  {
    providerId: "deterministic",
    recipientId: "local-test-fixture",
    modelId: "scripted-reference-v1",
    label: "deterministic · scripted-reference-v1 (lokalny testowy · wizja · deterministyczny)",
    modelVersion: "1",
    execution: "local",
    supportsVision: true,
    requiresCredential: false,
    priceVersion: "scripted-cost-v1",
    liveEnabled: true,
  },
  {
    providerId: "deterministic",
    recipientId: "local-test-fixture",
    modelId: "scripted-text-v1",
    label: "deterministic · scripted-text-v1 (lokalny testowy · tylko tekst · brak wizji)",
    modelVersion: "1",
    execution: "local",
    supportsVision: false,
    requiresCredential: false,
    priceVersion: "scripted-cost-v1",
    liveEnabled: true,
  },
  {
    providerId: "ollama",
    recipientId: "127.0.0.1",
    modelId: "qwen2.5vl:7b",
    label: "ollama · qwen2.5vl:7b (kandydat lokalny Ollama · niezweryfikowany — użyj wykrywania)",
    execution: "local",
    supportsVision: true,
    requiresCredential: false,
    priceVersion: "local-free",
    liveEnabled: false,
  },
  {
    providerId: "ollama",
    recipientId: "127.0.0.1",
    modelId: "qwen3-vl:8b",
    label: "ollama · qwen3-vl:8b (kandydat lokalny Ollama · niezweryfikowany — użyj wykrywania)",
    execution: "local",
    supportsVision: true,
    requiresCredential: false,
    priceVersion: "local-free",
    liveEnabled: false,
  },
  {
    providerId: "ollama",
    recipientId: "127.0.0.1",
    modelId: "llama3.2-vision:11b",
    label: "ollama · llama3.2-vision:11b (kandydat lokalny Ollama · niezweryfikowany — użyj wykrywania)",
    execution: "local",
    supportsVision: true,
    requiresCredential: false,
    priceVersion: "local-free",
    liveEnabled: false,
  },
  {
    providerId: "openai",
    recipientId: "api.openai.com",
    modelId: "gpt-6.2-sol",
    label: "openai · gpt-6.2-sol (wizja · zdalny zablokowany do O03)",
    modelVersion: "2026-12",
    execution: "remote",
    supportsVision: true,
    requiresCredential: true,
    priceVersion: "2026-12-12",
    inputMicrousdPerMillion: 2_000_000,
    outputMicrousdPerMillion: 10_000_000,
    liveEnabled: false,
  },
  {
    providerId: "openai",
    recipientId: "api.openai.com",
    modelId: "gpt-6.1-terra",
    label: "openai · gpt-6.1-terra (wizja · zdalny zablokowany do O03)",
    modelVersion: "2026-12",
    execution: "remote",
    supportsVision: true,
    requiresCredential: true,
    priceVersion: "2026-12-12",
    inputMicrousdPerMillion: 1_000_000,
    outputMicrousdPerMillion: 5_000_000,
    liveEnabled: false,
  },
  {
    providerId: "openai",
    recipientId: "api.openai.com",
    modelId: "gpt-6-luna",
    label: "openai · gpt-6-luna (wizja · zdalny zablokowany do O03)",
    modelVersion: "2026-12",
    execution: "remote",
    supportsVision: true,
    requiresCredential: true,
    priceVersion: "2026-12-12",
    inputMicrousdPerMillion: 100_000,
    outputMicrousdPerMillion: 500_000,
    liveEnabled: false,
  },
  {
    providerId: "openai",
    recipientId: "api.openai.com",
    modelId: "gpt-6.3-astra",
    label: "openai · gpt-6.3-astra (wizja · zdalny zablokowany do O03)",
    modelVersion: "2026-12",
    execution: "remote",
    supportsVision: true,
    requiresCredential: true,
    priceVersion: "2026-12-12",
    inputMicrousdPerMillion: 8_000_000,
    outputMicrousdPerMillion: 40_000_000,
    liveEnabled: false,
  },
  {
    providerId: "anthropic",
    recipientId: "api.anthropic.com",
    modelId: "claude-sonnet-5-5",
    label: "anthropic · claude-sonnet-5-5 (wizja · zdalny zablokowany do O03)",
    modelVersion: "2026-12",
    execution: "remote",
    supportsVision: true,
    requiresCredential: true,
    priceVersion: "2026-12-12",
    inputMicrousdPerMillion: 2_000_000,
    outputMicrousdPerMillion: 10_000_000,
    liveEnabled: false,
  },
  {
    providerId: "anthropic",
    recipientId: "api.anthropic.com",
    modelId: "claude-opus-5-5",
    label: "anthropic · claude-opus-5-5 (wizja · zdalny zablokowany do O03)",
    modelVersion: "2026-12",
    execution: "remote",
    supportsVision: true,
    requiresCredential: true,
    priceVersion: "2026-12-12",
    inputMicrousdPerMillion: 4_000_000,
    outputMicrousdPerMillion: 20_000_000,
    liveEnabled: false,
  },
  {
    providerId: "anthropic",
    recipientId: "api.anthropic.com",
    modelId: "claude-haiku-5-5",
    label: "anthropic · claude-haiku-5-5 (wizja · zdalny zablokowany do O03)",
    modelVersion: "2026-12",
    execution: "remote",
    supportsVision: true,
    requiresCredential: true,
    priceVersion: "2026-12-12",
    inputMicrousdPerMillion: 100_000,
    outputMicrousdPerMillion: 500_000,
    liveEnabled: false,
  },
  {
    providerId: "gemini",
    recipientId: "generativelanguage.googleapis.com",
    modelId: "gemini-4-neon",
    label: "gemini · gemini-4-neon (wizja · zdalny zablokowany do O03)",
    modelVersion: "2026-12",
    execution: "remote",
    supportsVision: true,
    requiresCredential: true,
    priceVersion: "2026-12-12",
    inputMicrousdPerMillion: 3_000_000,
    outputMicrousdPerMillion: 15_000_000,
    liveEnabled: false,
  },
  {
    providerId: "gemini",
    recipientId: "generativelanguage.googleapis.com",
    modelId: "gemini-4-hydrogen",
    label: "gemini · gemini-4-hydrogen (wizja · zdalny zablokowany do O03)",
    modelVersion: "2026-12",
    execution: "remote",
    supportsVision: true,
    requiresCredential: true,
    priceVersion: "2026-12-12",
    inputMicrousdPerMillion: 1_500_000,
    outputMicrousdPerMillion: 7_500_000,
    liveEnabled: false,
  },
  {
    providerId: "gemini",
    recipientId: "generativelanguage.googleapis.com",
    modelId: "gemini-3.8-flash",
    label: "gemini · gemini-3.8-flash (wizja · zdalny zablokowany do O03)",
    modelVersion: "2026-12",
    execution: "remote",
    supportsVision: true,
    requiresCredential: true,
    priceVersion: "2026-12-12-intro",
    inputMicrousdPerMillion: 750_000,
    outputMicrousdPerMillion: 3_750_000,
    liveEnabled: false,
  },
  {
    providerId: "gemini",
    recipientId: "generativelanguage.googleapis.com",
    modelId: "gemini-3.5-flash-lite",
    label: "gemini · gemini-3.5-flash-lite (wizja · zdalny zablokowany do O03)",
    modelVersion: "2026-12",
    execution: "remote",
    supportsVision: true,
    requiresCredential: true,
    priceVersion: "2026-12-12",
    inputMicrousdPerMillion: 300_000,
    outputMicrousdPerMillion: 2_500_000,
    liveEnabled: false,
  },
];

function estimateProviderImageTokens(providerId: string, width: number, height: number): number {
  const w = Math.max(1, width);
  const h = Math.max(1, height);
  if (providerId === "openai") {
    let sw = w;
    let sh = h;
    if (sw > 2048 || sh > 2048) {
      const scale = Math.min(2048 / sw, 2048 / sh);
      sw *= scale;
      sh *= scale;
    }
    const shortest = Math.min(sw, sh);
    if (shortest > 768) {
      const scale = 768 / shortest;
      sw *= scale;
      sh *= scale;
    }
    return 85 + Math.max(1, Math.ceil(sw / 512)) * Math.max(1, Math.ceil(sh / 512)) * 170;
  }
  if (providerId === "anthropic") {
    let sw = w;
    let sh = h;
    const maxEdge = Math.max(sw, sh);
    if (maxEdge > 1568) {
      const scale = 1568 / maxEdge;
      sw *= scale;
      sh *= scale;
    }
    const pixels = sw * sh;
    if (pixels > 1_150_000) {
      const scale = Math.sqrt(1_150_000 / pixels);
      sw *= scale;
      sh *= scale;
    }
    return Math.ceil(Math.ceil(sw) / 28) * Math.ceil(Math.ceil(sh) / 28);
  }
  if (providerId === "gemini") {
    if (w <= 384 && h <= 384) return 258;
    return Math.ceil(w / 768) * Math.ceil(h / 768) * 258;
  }
  return Math.ceil(w / 28) * Math.ceil(h / 28);
}

/**
 * Mirrors Rust `provider::estimate_with_pricing` for browser/memory mode:
 * provider-specific image tokenization, zero double-counting of images,
 * base cost + conservative (+20%) budget debit.
 */
export function estimateOcrCostLocally(
  source: OcrImageSource,
  model: OcrModelOption,
  outputCap = DEFAULT_OCR_OUTPUT_CAP,
): OcrCostEstimate {
  const imageUnits = estimateProviderImageTokens(model.providerId, source.width, source.height);
  const inputTokens = OCR_PROMPT_AND_SCHEMA_TOKENS + imageUnits;
  if (
    model.inputMicrousdPerMillion === undefined ||
    model.outputMicrousdPerMillion === undefined
  ) {
    if (model.execution === "local") {
      return {
        inputTokens,
        outputCap,
        imageUnits,
        costEstimateMicrousd: 0,
        budgetDebitMicrousd: 0,
        currency: "USD",
        priceVersion: model.priceVersion ?? "local-free",
      };
    }
    return {
      inputTokens,
      outputCap,
      imageUnits,
      priceVersion: model.priceVersion,
    };
  }
  // R07: Image tokens are included inside `inputTokens` — never billed a second time.
  const totalNano = inputTokens * model.inputMicrousdPerMillion + outputCap * model.outputMicrousdPerMillion;
  const costEstimateMicrousd = Math.ceil(totalNano / 1_000_000);
  const budgetDebitMicrousd = Math.ceil((costEstimateMicrousd * 12) / 10);
  return {
    inputTokens,
    outputCap,
    imageUnits,
    costEstimateMicrousd,
    budgetDebitMicrousd,
    currency: "USD",
    priceVersion: model.priceVersion,
  };
}

const pl03Fixture: Omit<OcrProposal, "origin"> & { id: string } = {
  id: "pl-03",
  blocks: [
    { kind: "text", content: "W dowodzie użyję dwóch równości." },
    { kind: "math", content: String.raw`\begin{aligned}a_{2}+1&=3\\a_{2}&=2\end{aligned}` },
    { kind: "text", content: "Łatwy fragment." },
    { kind: "illegible", content: "Nieczytelny znak na marginesie" },
  ],
  latex: String.raw`W dowodzie użyję dwóch równości.

\[\begin{aligned}a_{2}+1&=3\\a_{2}&=2\end{aligned}\]

Łatwy fragment.`,
  uncertainties: [{
    label: "Nieczytelny znak na marginesie",
    bounds: { x: 655 / 960, y: 249 / 720, width: 62 / 960, height: 49 / 720 },
  }],
};

const pl04Fixture: Omit<OcrProposal, "origin"> & { id: string } = {
  id: "pl-04",
  blocks: [
    { kind: "text", content: "Zapiszę ułamek i błędną równość." },
    { kind: "math", content: String.raw`\frac{1}{\frac{1}{2}}=3` },
    { kind: "text", content: "Łatwy fragment." },
  ],
  latex: String.raw`Zapiszę ułamek i błędną równość.

\[\frac{1}{\frac{1}{2}}=3\]

Łatwy fragment.`,
  uncertainties: [],
};

// Keys cover both original fixture PNG bytes (browser mode) and deterministic
// R13 native Rust clean-PNG re-encoding (desktop mode).
const fixtures = new Map<string, Omit<OcrProposal, "origin"> & { id: string }>([
  ["3a43d9b31a877c2d6e923a254e067b7746269e367a4261bac2dba5725124f7c7", pl03Fixture],
  ["34e581a29e16d2a8f739ba5c3ea32c7fa2060b187e9c358c2c9b0a568468ea98", pl03Fixture],
  ["04c6da5f5d7d73338807961144a1c9918f9a146870c29c32aad4d2bf7ab8c92a", pl04Fixture],
  ["01b95d6ef47ffad12d82c8de2658e7f5a863c402881485c5ae9aadd80f67f309", pl04Fixture],
]);

export const fixtureOcr: LocalOcrAdapter = {
  execution: "local",
  catalog: () => defaultOcrCatalog,
  estimate: estimateOcrCostLocally,
  async transcribe(source, signal) {
    signal.throwIfAborted();
    const fixture = fixtures.get(source.sha256);
    if (!fixture || source.mediaType !== "image/png" || source.width !== 960 || source.height !== 720) return null;
    const { id, blocks, latex, uncertainties } = fixture;
    return {
      latex,
      blocks,
      uncertainties,
      origin: {
        adapterId: "fixture-v7",
        providerId: "deterministic",
        modelId: "scripted-reference-v1",
        modelVersion: "1",
        fixtureId: id,
        fixtureVersion: "0.1.0",
        sourceSha256: source.sha256,
      },
    };
  },
};
