import type {
  LocalOcrAdapter,
  OcrCostEstimate,
  OcrImageSource,
  OcrModelOption,
  OcrProposal,
} from "../contracts/ocr";

export const DEFAULT_OCR_OUTPUT_CAP = 1024;
const OCR_POLICY_TOKENS = 128;

export const defaultOcrCatalog: readonly OcrModelOption[] = [
  {
    providerId: "local-deterministic",
    recipientId: "local.test",
    modelId: "deterministic-vision-v1",
    label: "Lokalny adapter testowy (wizja · deterministyczny)",
    modelVersion: "0.1.0",
    execution: "local",
    supportsVision: true,
    requiresCredential: false,
    liveEnabled: true,
  },
  {
    providerId: "local-deterministic",
    recipientId: "local.test",
    modelId: "deterministic-text-v1",
    label: "Lokalny adapter testowy (tylko tekst · brak wizji)",
    modelVersion: "0.1.0",
    execution: "local",
    supportsVision: false,
    requiresCredential: false,
    liveEnabled: true,
  },
  {
    providerId: "openai",
    recipientId: "api.openai.com",
    modelId: "gpt-6.2-sol",
    label: "OpenAI · gpt-6.2-sol (wizja · zdalny zablokowany do R04/O03)",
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
    label: "OpenAI · gpt-6.1-terra (wizja · zdalny zablokowany do R04/O03)",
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
    providerId: "anthropic",
    recipientId: "api.anthropic.com",
    modelId: "claude-sonnet-5-5",
    label: "Anthropic · claude-sonnet-5-5 (wizja · zdalny zablokowany do R04/O03)",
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
    label: "Anthropic · claude-opus-5-5 (wizja · zdalny zablokowany do R04/O03)",
    modelVersion: "2026-12",
    execution: "remote",
    supportsVision: true,
    requiresCredential: true,
    priceVersion: "2026-12-12",
    inputMicrousdPerMillion: 4_000_000,
    outputMicrousdPerMillion: 20_000_000,
    liveEnabled: false,
  },
];

export function estimateOcrCostLocally(
  source: OcrImageSource,
  model: OcrModelOption,
  outputCap = DEFAULT_OCR_OUTPUT_CAP,
): OcrCostEstimate {
  const tilesX = Math.max(1, Math.ceil(source.width / 512));
  const tilesY = Math.max(1, Math.ceil(source.height / 512));
  const imageUnits = tilesX * tilesY;
  const inputTokens = OCR_POLICY_TOKENS + imageUnits * 170;
  if (
    model.inputMicrousdPerMillion === undefined ||
    model.outputMicrousdPerMillion === undefined
  ) {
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
  const inputMicro = Math.ceil((inputTokens * model.inputMicrousdPerMillion) / 1_000_000);
  const outputMicro = Math.ceil((outputCap * model.outputMicrousdPerMillion) / 1_000_000);
  const debit = inputMicro + outputMicro;
  return {
    inputTokens,
    outputCap,
    imageUnits,
    costEstimateMicrousd: debit,
    budgetDebitMicrousd: debit,
    currency: "USD",
    priceVersion: model.priceVersion,
  };
}

const fixtures = new Map<string, Omit<OcrProposal, "origin"> & { id: string }>([
  ["3a43d9b31a877c2d6e923a254e067b7746269e367a4261bac2dba5725124f7c7", {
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
  }],
  ["04c6da5f5d7d73338807961144a1c9918f9a146870c29c32aad4d2bf7ab8c92a", {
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
  }],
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
        providerId: "local-deterministic",
        modelId: "deterministic-vision-v1",
        modelVersion: "0.1.0",
        fixtureId: id,
        fixtureVersion: "0.1.0",
        sourceSha256: source.sha256,
      },
    };
  },
};
