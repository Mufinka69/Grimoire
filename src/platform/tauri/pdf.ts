import { invoke } from "@tauri-apps/api/core";
import type { PdfIndexPort, PdfLibraryPort, PdfReadingPort } from "../contracts/pdf";

export function createDesktopPdfLibrary(): PdfLibraryPort {
  return {
    importPdf: (input) => invoke("pdf_import", { input }),
    cancelImport: (operationId) => invoke("pdf_cancel_import", { operationId }),
    openPdf: (documentId) => invoke("pdf_open", { documentId }),
    updatePdf: (input) => invoke("pdf_update_metadata", { input }),
    async readRange(documentVersion, begin, end) {
      const bytes = await invoke<ArrayBuffer>("pdf_read_range", { documentVersion, begin, end });
      if (!(bytes instanceof ArrayBuffer) || bytes.byteLength !== end - begin) {
        throw new Error("Niepełny odczyt PDF.");
      }
      return bytes;
    },
  };
}

export function createDesktopPdfReading(): PdfReadingPort {
  return {
    getPosition: (documentId) => invoke("pdf_get_position", { documentId }),
    savePosition: (documentId, position) => invoke("pdf_save_position", { input: { documentId, position } }),
    listAnchors: (documentId, page) => invoke("pdf_list_anchors", { documentId, page }),
    saveAnchors: (input) => invoke("pdf_save_anchors", { input }),
  };
}

export function createDesktopPdfIndex(): PdfIndexPort {
  return {
    begin: (input) => invoke("pdf_index_begin", { input }),
    append: (input) => invoke("pdf_index_append", { input }),
    cancel: (documentId, runId) => invoke("pdf_index_cancel", { documentId, runId }),
    status: (documentId) => invoke("pdf_index_status", { documentId }),
    search: (query, offset, documentId) => invoke("pdf_search", { query, offset, documentId }),
  };
}
