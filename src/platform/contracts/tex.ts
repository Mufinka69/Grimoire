export interface TexExportPort {
  exportTex(input: { title: string; source: string }): Promise<"saved" | "cancelled">;
}

export type TexPhase = "preparing" | "compiling" | "checkingPdf";

export interface TexArtifact {
  id: string;
  noteId: string;
  generation: number;
  byteLength: number;
}

export interface TexCompilePort {
  available(): Promise<boolean>;
  compile(input: { operationId: string; noteId: string; generation: number }, onProgress: (phase: TexPhase) => void): Promise<TexArtifact>;
  cancel(operationId: string): Promise<void>;
  readRange(artifactId: string, begin: number, end: number): Promise<ArrayBuffer>;
}
