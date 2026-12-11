export const PDF_MAX_RANGE_BYTES = 1024 * 1024;
export const PDF_MAX_INDEX_PAGE_BYTES = 64 * 1024;
export const PDF_MAX_INDEX_PAGES = 4;

export interface PdfInfo {
  id: string;
  folderId: string | null;
  title: string;
  updatedAt: string;
  documentVersion: string;
  byteLength: number;
}

export interface PdfRangePort {
  readRange(documentVersion: string, begin: number, end: number): Promise<ArrayBuffer>;
}

export interface PdfLibraryPort extends PdfRangePort {
  importPdf(input: { operationId: string; folderId: string | null }): Promise<PdfInfo | null>;
  cancelImport(operationId: string): Promise<void>;
  openPdf(documentId: string): Promise<PdfInfo>;
  updatePdf(input: { documentId: string; title: string; folderId: string | null }): Promise<PdfInfo>;
}

export interface PdfPosition {
  page: number;
  zoom: number;
  rotation: 0 | 90 | 180 | 270;
}

// Four points in reading order around the quad, normalized against the unrotated page.
export type PdfQuad = [number, number, number, number, number, number, number, number];

export interface PdfPageSelection {
  page: number;
  quote: string;
  quads: PdfQuad[];
}

export interface PdfAnchor extends PdfPageSelection {
  id: string;
}

export interface PdfReadingPort {
  getPosition(documentId: string): Promise<PdfPosition | null>;
  savePosition(documentId: string, position: PdfPosition): Promise<void>;
  listAnchors(documentId: string, page: number): Promise<PdfAnchor[]>;
  saveAnchors(input: {
    operationId: string;
    documentId: string;
    documentVersion: string;
    anchors: PdfPageSelection[];
  }): Promise<PdfAnchor[]>;
}

export interface PdfIndexPage {
  text: string;
  truncated?: boolean;
}

export interface PdfIndexState {
  documentId: string;
  pageCount: number;
  extractionVersion: number;
  completedPages: number;
  status: "pending" | "running" | "cancelled" | "complete";
  runId: string | null;
  hasText: boolean;
}

export interface PdfSearchHit {
  documentId: string;
  page: number;
  title: string;
  snippet?: string;
}

export interface PdfIndexPort {
  begin(input: { documentId: string; pageCount: number; operationId: string }): Promise<PdfIndexState>;
  append(input: {
    documentId: string;
    runId: string;
    firstPage: number;
    pages: PdfIndexPage[];
  }): Promise<PdfIndexState>;
  cancel(documentId: string, runId: string): Promise<PdfIndexState>;
  status(documentId: string): Promise<PdfIndexState | null>;
  search(query: string, offset?: number, documentId?: string): Promise<PdfSearchHit[]>;
}
