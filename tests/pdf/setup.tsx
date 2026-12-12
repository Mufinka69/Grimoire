import { useState } from "react";
import { createRoot } from "react-dom/client";
import { PdfReader } from "../../src/features/pdf/PdfReader";
import type { PdfAnchor, PdfIndexPort, PdfIndexState, PdfInfo, PdfPosition, PdfRangePort, PdfReadingPort } from "../../src/platform/contracts/pdf";
import "../../src/App.css";
import { makePdf } from "../desktop/pdf-fixtures.mjs";

const master = "481fbf25-8f02-463f-8bae-462a0d397b1a";
const scan = "2bc15ac1-3cc8-4419-8696-afc918a4c88a";
const files = new Map<string, Blob>([
  [master, makePdf(30, { multiline: true })],
  [scan, makePdf(1, { imageBytes: 65_536, text: false })],
]);
const positions = new Map<string, PdfPosition>();
const anchors = new Map<string, PdfAnchor[]>();
const indices = new Map<string, { state: PdfIndexState; text: string[] }>();
let flush: (() => Promise<boolean>) | null;
let failRange = true;
let confirmAnchor: (() => void) | null = null;
let confirmCancellationStatus: (() => void) | null = null;

const range: PdfRangePort = {
  async readRange(version, begin, end) {
    if (failRange) throw new Error("Syntetyczny błąd zakresu");
    return files.get(version)!.slice(begin, end).arrayBuffer();
  },
};

const reading: PdfReadingPort = {
  async getPosition(id) { return positions.get(id) ?? null; },
  async savePosition(id, position) { positions.set(id, position); },
  async listAnchors(id, page) { return (anchors.get(id) ?? []).filter((anchor) => anchor.page === page); },
  async saveAnchors({ documentId, operationId, anchors: selected }) {
    await new Promise<void>((resolve) => { confirmAnchor = resolve; });
    const saved = selected.map((anchor, index) => ({ ...anchor, id: `${operationId}:${index}` }));
    anchors.set(documentId, [...anchors.get(documentId) ?? [], ...saved]);
    return saved;
  },
};

const index: PdfIndexPort = {
  async begin({ documentId, pageCount, operationId }) {
    const previous = indices.get(documentId);
    const state: PdfIndexState = {
      documentId, pageCount, extractionVersion: 1, completedPages: previous?.state.completedPages ?? 0,
      status: "running", runId: operationId, hasText: previous?.state.hasText ?? false,
    };
    indices.set(documentId, { state, text: previous?.text ?? [] });
    return state;
  },
  async append({ documentId, runId, firstPage, pages }) {
    await new Promise((resolve) => setTimeout(resolve, 320));
    const saved = indices.get(documentId)!;
    if (saved.state.runId !== runId) throw new Error("Syntetyczna spóźniona partia");
    saved.text.push(...pages.map(({ text }) => text));
    const completedPages = firstPage + pages.length - 1;
    const complete = completedPages >= saved.state.pageCount;
    saved.state = {
      ...saved.state, completedPages, status: complete ? "complete" : "running", runId: complete ? null : runId,
      hasText: saved.text.some(Boolean),
    };
    return saved.state;
  },
  async cancel(documentId) {
    const saved = indices.get(documentId)!;
    saved.state = { ...saved.state, runId: null, status: "cancelled" };
    return saved.state;
  },
  async status(documentId) {
    const state = indices.get(documentId)?.state ?? null;
    if (state?.status === "cancelled") {
      await new Promise<void>((resolve) => { confirmCancellationStatus = resolve; });
    }
    return state;
  },
  async search(query, _offset, documentId) {
    if (!documentId) throw new Error("Zapytanie musi ograniczyć się do bieżącej książki");
    return (indices.get(documentId)?.text ?? []).flatMap((text, index) => text.includes(query)
      ? [{ page: index + 1, title: "Próba", documentId, snippet: text }] : []);
  },
};

function Demo() {
  const [book, setBook] = useState(master);
  const info: PdfInfo = {
    id: book, documentVersion: book, byteLength: files.get(book)!.size, folderId: null, updatedAt: "",
    title: book === master ? "Książka próbna" : "Skan próbny",
  };
  async function switchTo(id: string) {
    if (!flush || await flush()) setBook(id);
  }
  return (
    <main style={{ display: "grid", gridTemplateRows: "auto minmax(0, 1fr)", height: "100vh", padding: 18, gap: 12 }}>
      <header><button onClick={() => void switchTo(master)}>Książka próbna</button> <button onClick={() => void switchTo(scan)}>Skan próbny</button></header>
      <PdfReader key={book} document={info} range={range} reading={reading} index={index} registerFlush={(next) => { flush = next; }} />
    </main>
  );
}

Object.assign(window, { pdfScenario: {
  recover() { failRange = false; },
  position: () => positions.get(master),
  anchors: () => anchors.get(master),
  checkpoint: () => indices.get(master)?.state,
  confirmAnchor() { confirmAnchor?.(); confirmAnchor = null; },
  cancellationStatusPending: () => confirmCancellationStatus !== null,
  confirmCancellationStatus() { confirmCancellationStatus?.(); confirmCancellationStatus = null; },
} });

createRoot(document.getElementById("root")!).render(<Demo />);
