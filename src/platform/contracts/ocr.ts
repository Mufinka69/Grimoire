export type OcrRotation = 0 | 90 | 180 | 270;

export interface OcrPixelRect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export interface OcrImageSource {
  readonly sha256: string;
  readonly mediaType: "image/png" | "image/jpeg";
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

export interface NativeOcrPreparePort {
  catalog(): Promise<OcrModelOption[]>;
  discoverOllama?(): Promise<OcrModelOption[]>;
  prepare(input: {
    mediaType: "image/png" | "image/jpeg";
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
}
