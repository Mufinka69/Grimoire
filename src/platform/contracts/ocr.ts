export interface OcrImageSource {
  readonly sha256: string;
  readonly mediaType: "image/png" | "image/jpeg";
  readonly width: number;
  readonly height: number;
  readonly byteLength: number;
}

export interface OcrUncertainty {
  readonly label: string;
  // Normalized against the source, with the origin at its upper-left corner.
  readonly bounds?: { x: number; y: number; width: number; height: number };
}

export interface OcrProposal {
  readonly latex: string;
  readonly uncertainties: readonly OcrUncertainty[];
  readonly origin: {
    readonly adapterId: string;
    readonly sourceSha256: string;
    readonly fixtureId: string;
    readonly fixtureVersion: string;
  };
}

export interface LocalOcrAdapter {
  readonly execution: "local";
  transcribe(source: OcrImageSource, signal: AbortSignal): Promise<OcrProposal | null>;
}
