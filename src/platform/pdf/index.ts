import { PDF_MAX_INDEX_PAGES, type PdfIndexPage, type PdfIndexPort, type PdfIndexState } from "../contracts/pdf";
import type { LocalPdf } from "./document";

async function whileActive<T>(operation: Promise<T>, signal: AbortSignal): Promise<T> {
  let onAbort: () => void = () => undefined;
  const aborted = new Promise<never>((_, reject) => {
    onAbort = () => reject(signal.reason);
    signal.addEventListener("abort", onAbort, { once: true });
    if (signal.aborted) onAbort();
  });
  try {
    return await Promise.race([operation, aborted]);
  } finally {
    signal.removeEventListener("abort", onAbort);
  }
}

export async function indexLocalPdf(
  index: PdfIndexPort,
  documentId: string,
  pdf: LocalPdf,
  signal: AbortSignal,
  onProgress?: (state: PdfIndexState) => void,
) {
  signal.throwIfAborted();
  let state = await index.begin({ documentId, pageCount: pdf.pageCount, operationId: crypto.randomUUID() });
  onProgress?.(state);
  const { runId } = state;
  if (state.status === "complete") return state;
  if (state.status !== "running" || !runId) throw new Error("Indeksowanie PDF jest niedostępne.");
  try {
    while (state.status === "running") {
      signal.throwIfAborted();
      const firstPage = state.completedPages + 1;
      const lastPage = Math.min(firstPage + PDF_MAX_INDEX_PAGES - 1, pdf.pageCount);
      const pages: PdfIndexPage[] = [];
      for (let page = firstPage; page <= lastPage; page++) {
        signal.throwIfAborted();
        pages.push(await whileActive(pdf.extractPage(page), signal));
      }
      signal.throwIfAborted();
      state = await whileActive(index.append({ documentId, runId, firstPage, pages }), signal);
      if (state.status === "running" && state.completedPages < lastPage) {
        throw new Error("Indeksowanie PDF nie zapisało postępu.");
      }
      onProgress?.(state);
    }
    return state;
  } catch (error) {
    if (signal.aborted) void pdf.close().catch(() => undefined);
    await index.cancel(documentId, runId).catch(() => undefined);
    throw error;
  }
}
