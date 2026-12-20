export type OcrRotation = 0 | 90 | 180 | 270;

export type OcrStrategy = "full_page" | "block_segmented" | "hybrid_refine";

export interface OcrHistoryEntry {
  readonly id: string;
  readonly createdAt: string;
  readonly strategy: OcrStrategy;
  readonly strategyLabel: string;
  readonly modelId: string;
  readonly modelVersion?: string;
  readonly imageSha256: string;
  readonly width: number;
  readonly height: number;
  readonly rotation: OcrRotation;
  readonly crop?: OcrPixelRect;
  readonly durationMs: number;
  readonly latex: string;
  readonly rawLatex: string;
  readonly normalizationNotes: readonly string[];
  readonly uncertaintyCount: number;
  readonly illegibleCount: number;
  readonly proposal: OcrProposal;
}

export interface OcrPixelRect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export interface OcrImageSource {
  readonly sha256: string;
  readonly mediaType: "image/png" | "image/jpeg" | "image/webp";
  readonly width: number;
  readonly height: number;
  readonly byteLength: number;
  readonly exifOrientationApplied?: number;
}

export interface OcrPageRef {
  readonly pageIndex: number;
  readonly totalPages: number;
  readonly imageSha256: string;
}

export interface OcrBlock {
  readonly kind: "text" | "math" | "illegible";
  readonly content: string;
}

export interface OcrUncertainty {
  readonly label: string;
  // Normalized against the prepared image, with the origin at its upper-left corner.
  readonly bounds?: { x: number; y: number; width: number; height: number };
}

export interface OcrModelOption {
  readonly providerId: string;
  readonly recipientId: string;
  readonly modelId: string;
  readonly label: string;
  readonly modelVersion?: string;
  readonly execution: "local" | "remote";
  readonly supportsVision: boolean;
  readonly structuredOutput?: boolean;
  readonly outputLimit?: number;
  readonly requiresCredential: boolean;
  readonly priceVersion?: string;
  readonly inputMicrousdPerMillion?: number;
  readonly outputMicrousdPerMillion?: number;
  readonly liveEnabled: boolean;
}

export interface OcrCostEstimate {
  readonly inputTokens: number;
  readonly outputCap: number;
  readonly imageUnits?: number;
  readonly costEstimateMicrousd?: number;
  readonly budgetDebitMicrousd?: number;
  readonly currency?: string;
  readonly priceVersion?: string;
}

export interface OcrProposal {
  readonly latex: string;
  readonly rawLatex?: string;
  readonly rawModelResponse?: string;
  readonly normalizationNotes?: readonly string[];
  readonly blocks?: readonly OcrBlock[];
  readonly uncertainties: readonly OcrUncertainty[];
  readonly origin: {
    readonly adapterId: string;
    readonly providerId?: string;
    readonly modelId?: string;
    readonly modelVersion?: string;
    readonly sourceSha256: string;
    readonly fixtureId: string;
    readonly fixtureVersion: string;
  };
}

export interface LocalOcrAdapter {
  readonly execution: "local";
  transcribe(source: OcrImageSource, signal: AbortSignal): Promise<OcrProposal | null>;
  catalog?(): readonly OcrModelOption[];
  estimate?(source: OcrImageSource, model: OcrModelOption, outputCap?: number): OcrCostEstimate;
}

export interface OllamaOcrManifest {
  readonly attemptId: string;
  readonly manifestHash: string;
  readonly providerId: string;
  readonly recipientId: string;
  readonly modelId: string;
  readonly modelVersion: string;
  readonly imageSha256: string;
  readonly mediaType: string;
  readonly width: number;
  readonly height: number;
  readonly byteLength: number;
  readonly outputCap: number;
  readonly inputTokensEstimate: number;
  readonly imageUnitsEstimate?: number;
  readonly costEstimateMicrousd: number;
  readonly reservedMicrousd?: number;
  readonly priceVersion?: string;
  readonly policyVersion: string;
  readonly schemaVersion: string;
  readonly requestVersion?: string | null;
}

export interface OllamaBridgeStatus {
  readonly endpoint: string;
  readonly bridgeAuthConfigured: boolean;
  readonly isolatedVerified: boolean;
  readonly requireIsolated: boolean;
  readonly configError?: string;
}

export interface OllamaOcrRunResult {
  readonly attemptId: string;
  readonly status: "complete" | "limited" | "cancelled" | "failed" | "interrupted" | "running";
  readonly durationMs?: number;
  readonly actualCostMicrousd?: number;
  readonly costKind?: "confirmed" | "conservative";
  readonly usage?: { inputTokens?: number; outputTokens?: number; final: boolean };
  readonly rawModelResponse?: string;
  readonly failure?: string;
  readonly failureMessage?: string;
  readonly latex?: string;
  readonly rawLatex?: string;
  readonly normalizationNotes?: readonly string[];
  readonly blocks: readonly OcrBlock[];
  readonly uncertainties: readonly OcrUncertainty[];
  readonly origin?: {
    readonly providerId: string;
    readonly recipientId: string;
    readonly modelId: string;
    readonly modelVersion: string;
    readonly imageSha256: string;
    readonly policyVersion: string;
    readonly schemaVersion: string;
  };
}

export interface CloudOcrBudget {
  readonly sessionBudgetMicrousd: number;
  readonly requestBudgetMicrousd: number;
  readonly remainingMicrousd: number;
}
export interface CredentialTarget {
  readonly providerId: string;
  readonly recipientId: string;
}

export interface NativeOcrPreparePort {
  cloudBudget?(): Promise<CloudOcrBudget>;
  credentialStatus?(input: CredentialTarget): Promise<{ status: "missing" | "configured" }>;
  setCredential?(input: CredentialTarget & { apiKey: string }): Promise<void>;
  removeCredential?(input: CredentialTarget): Promise<void>;
  prepareCloudManifest?(input: CredentialTarget & {
    modelId: string;
    mediaType: "image/png" | "image/jpeg";
    width: number;
    height: number;
    preparedBase64: string;
    outputCap: number;
  }): Promise<OllamaOcrManifest>;
  runCloudOcr?(input: { attemptId: string; manifestHash: string; confirmedByUser: boolean }): Promise<OllamaOcrRunResult>;
  cancelOcr?(attemptId: string): Promise<boolean>;
  catalog(): Promise<OcrModelOption[]>;
  ollamaStatus?(): Promise<OllamaBridgeStatus>;
  discoverOllama?(): Promise<OcrModelOption[]>;
  prepare(input: {
    mediaType: "image/png" | "image/jpeg" | "image/webp";
    dataBase64: string;
    rotation: OcrRotation;
    crop?: OcrPixelRect;
  }): Promise<{
    mediaType: "image/png" | "image/jpeg";
    width: number;
    height: number;
    byteLength: number;
    sha256: string;
    exifOrientationApplied: number;
    previewBase64: string;
  }>;
  estimate(input: {
    providerId: string;
    recipientId: string;
    modelId: string;
    mediaType: "image/png" | "image/jpeg";
    width: number;
    height: number;
    preparedBase64: string;
    outputCap: number;
  }): Promise<OcrCostEstimate>;
  prepareOllamaManifest?(input: {
    modelId: string;
    modelVersion: string;
    mediaType: "image/png" | "image/jpeg";
    width: number;
    height: number;
    preparedBase64: string;
    outputCap: number;
  }): Promise<OllamaOcrManifest>;
  runOllamaOcr?(input: {
    attemptId: string;
    manifestHash: string;
    confirmedByUser: boolean;
  }): Promise<OllamaOcrRunResult>;
  cancelOllamaOcr?(attemptId: string): Promise<boolean>;
}
