import { useEffect, useRef, useState } from "react";
import type { TexArtifact, TexCompilePort } from "../../platform/contracts/tex";
import { openLocalPdf, type LocalPdf } from "../../platform/pdf/document";

export function CompiledPdf({ compiler, artifact }: { compiler: TexCompilePort; artifact: TexArtifact }) {
  const [pdf, setPdf] = useState<LocalPdf>();
  const [page, setPage] = useState(1);
  const [error, setError] = useState("");
  const [ready, setReady] = useState(false);
  const host = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const abort = new AbortController();
    void openLocalPdf({ id: artifact.id, documentVersion: artifact.id, byteLength: artifact.byteLength,
      folderId: null, title: "Wynik składu", updatedAt: "" }, compiler, abort.signal).then(
      (opened) => { if (!abort.signal.aborted) setPdf(opened); },
      () => { if (!abort.signal.aborted) setError("Nie udało się otworzyć wyniku składu."); },
    );
    return () => abort.abort();
  }, [artifact, compiler]);

  useEffect(() => {
    if (!pdf || !host.current) return;
    const canvas = document.createElement("canvas");
    canvas.setAttribute("role", "img");
    canvas.setAttribute("aria-label", `Strona ${page} wyniku składu`);
    host.current.append(canvas);
    let active = true;
    const abort = new AbortController();
    async function render(documentPdf: LocalPdf) {
      try {
        const dimensions = await documentPdf.pageDimensions(page, abort.signal);
        await documentPdf.renderView({ pageNumber: page, canvas, textLayer: document.createElement("div"),
          width: Math.min(dimensions.width, 760), rotation: 0, signal: abort.signal });
        if (active) setReady(true);
      } catch {
        if (active) setError("Nie udało się wyrenderować strony wyniku.");
      }
    }
    void render(pdf);
    return () => { active = false; abort.abort(); canvas.remove(); };
  }, [page, pdf]);

  function navigate(next: number) {
    setError("");
    setReady(false);
    setPage(next);
  }

  return <section className="compiled-pdf" aria-label="Podgląd PDF składu">
    {pdf && <div className="editor-actions">
      <button type="button" disabled={page === 1} onClick={() => navigate(page - 1)}>Poprzednia strona</button>
      <span>{page} / {pdf.pageCount}</span>
      <button type="button" disabled={page === pdf.pageCount} onClick={() => navigate(page + 1)}>Następna strona</button>
    </div>}
    {error ? <p role="alert">{error}</p> : !ready && <p role="status">Renderowanie wyniku PDF…</p>}
    <div ref={host} className="compiled-page" />
  </section>;
}
