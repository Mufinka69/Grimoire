import { useEffect, useRef, useState } from "react";
import type { PdfAnchor, PdfPageSelection, PdfQuad, PdfReadingPort } from "../../platform/contracts/pdf";
import type { LocalPdf, PdfPageProjection } from "../../platform/pdf/document";

export interface PdfSelectablePage {
  page: number;
  text: HTMLElement;
  bounds: HTMLElement;
  projection: PdfPageProjection;
}

interface PdfPageProps {
  pdf: LocalPdf;
  page: number;
  width: number;
  height: number;
  rotation: number;
  reading?: { port: PdfReadingPort; documentId: string; version: number };
  registerPage?: (page: number, entry: PdfSelectablePage | null) => void;
  reportError?: (message: string) => void;
}

export function PdfPage({ pdf, page, width, height, rotation, reading, registerPage, reportError }: PdfPageProps) {
  const surface = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const textLayer = useRef<HTMLDivElement>(null);
  const [projection, setProjection] = useState<PdfPageProjection>();
  const [error, setError] = useState(false);
  const [anchors, setAnchors] = useState<PdfAnchor[]>([]);
  const port = reading?.port;
  const documentId = reading?.documentId;
  const version = reading?.version;

  useEffect(() => {
    const bounds = surface.current;
    const pageCanvas = canvas.current;
    const text = textLayer.current;
    if (!bounds || !pageCanvas || !text) return;
    const controller = new AbortController();
    setError(false);
    setProjection(undefined);
    void pdf.renderView({ pageNumber: page, canvas: pageCanvas, textLayer: text, width, rotation, signal: controller.signal })
      .then((project) => {
        if (controller.signal.aborted) return;
        setProjection(project);
        registerPage?.(page, { page, bounds, text, projection: project });
      }, () => {
        if (!controller.signal.aborted) setError(true);
      });
    return () => {
      controller.abort();
      registerPage?.(page, null);
      text.replaceChildren();
    };
  }, [page, pdf, registerPage, rotation, width]);

  useEffect(() => {
    if (!port || !documentId) return;
    let active = true;
    void port.listAnchors(documentId, page).then((items) => {
      if (active) setAnchors(items);
    }, () => {
      if (active) reportError?.("Nie udało się odczytać zaznaczeń tej strony.");
    });
    return () => { active = false; };
  }, [port, documentId, page, version, reportError]);

  return (
    <figure className="pdf-page" style={{ width }} aria-label={`Strona ${page}`}>
      <div className="pdf-page-surface" ref={surface} style={{ width, height }}>
        <canvas ref={canvas} width={0} height={0} aria-hidden="true" />
        {!projection && <div className="pdf-page-placeholder" role={error ? "alert" : undefined}>
          {error ? "Nie udało się wyświetlić strony. Przejdź do innej strony i spróbuj ponownie." : "Wczytywanie strony…"}
        </div>}
        {projection && anchors.length > 0 && (
          <svg className="pdf-anchor-overlay" viewBox="0 0 1 1" preserveAspectRatio="none" aria-hidden="true">
            {anchors.map((anchor) => (
              <g key={anchor.id}>
                {anchor.quads.map((quad, index) => <polygon key={index} points={projectQuad(quad, projection)} />)}
              </g>
            ))}
          </svg>
        )}
        <div className="pdf-text-layer" ref={textLayer} />
      </div>
      <figcaption>{page}</figcaption>
    </figure>
  );
}

function projectQuad(quad: PdfQuad, projection: PdfPageProjection): string {
  const [x0, y0, x1, y1, x2, y2, x3, y3] = quad;
  return [projection.toView(x0, y0), projection.toView(x1, y1),
    projection.toView(x2, y2), projection.toView(x3, y3)].map((point) => point.join(",")).join(" ");
}

function clampUnit(value: number) { return Math.min(1, Math.max(0, value)); }

export function readSelection(selection: Selection, pages: PdfSelectablePage[]): PdfPageSelection[] {
  if (selection.isCollapsed || !selection.rangeCount) return [];
  if (!pages.some(({ text }) => text.contains(selection.anchorNode)) ||
      !pages.some(({ text }) => text.contains(selection.focusNode))) return [];
  const selected = selection.getRangeAt(0);
  const anchors: PdfPageSelection[] = [];
  let totalQuads = 0;
  let totalBytes = 0;
  for (const { page, text, bounds, projection } of pages) {
    if (!selected.intersectsNode(text)) continue;
    const part = selected.cloneRange();
    if (!text.contains(part.startContainer)) part.setStart(text, 0);
    if (!text.contains(part.endContainer)) part.setEnd(text, text.childNodes.length);
    const quote = part.toString().trim();
    if (!quote) continue;
    totalBytes += new TextEncoder().encode(quote).byteLength;
    if (totalBytes > 4096) throw new RangeError("Zaznacz krótszy fragment tekstu.");
    const box = bounds.getBoundingClientRect();
    if (!(box.width > 0 && box.height > 0)) continue;
    const quads: PdfQuad[] = [];
    // Element rectangles may duplicate the range's text rectangles when a whole
    // line is selected. Read only the clipped ranges of individual text nodes.
    const walker = document.createTreeWalker(text, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (!part.intersectsNode(node)) continue;
      const leaf = document.createRange();
      leaf.setStart(node, part.startContainer === node ? part.startOffset : 0);
      leaf.setEnd(node, part.endContainer === node ? part.endOffset : (node as Text).length);
      for (const rect of Array.from(leaf.getClientRects())) {
        const left = clampUnit((rect.left - box.left) / box.width);
        const right = clampUnit((rect.right - box.left) / box.width);
        const top = clampUnit((rect.top - box.top) / box.height);
        const bottom = clampUnit((rect.bottom - box.top) / box.height);
        if (left === right || top === bottom) continue;
        const corner = (x: number, y: number) => projection.toPage(x, y).map(clampUnit) as [number, number];
        quads.push([...corner(left, top), ...corner(right, top), ...corner(right, bottom), ...corner(left, bottom)]);
        if (++totalQuads > 64) throw new RangeError("Zaznacz krótszy fragment tekstu.");
      }
    }
    if (quads.length) anchors.push({ page, quote, quads });
  }
  return anchors;
}
