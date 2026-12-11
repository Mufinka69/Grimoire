import { BookmarkPlus, ChevronLeft, ChevronRight, Minus, Plus, RotateCw, Search } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { PdfIndexPort, PdfInfo, PdfPageSelection, PdfPosition, PdfRangePort, PdfReadingPort } from "../../platform/contracts/pdf";
import { openLocalPdf, type LocalPdf, type PdfPageDimensions } from "../../platform/pdf/document";
import { PdfPage, readSelection, type PdfSelectablePage } from "./PdfPage";
import { PdfSearch } from "./PdfSearch";
import "./pdf.css";

const DEFAULT_POSITION: PdfPosition = { page: 1, zoom: 100, rotation: 0 };
const PAGE_GAP = 28;
const MAX_DRAWN_PAGES = 5;

interface PdfReaderProps {
  document: PdfInfo;
  range: PdfRangePort;
  reading: PdfReadingPort;
  index: PdfIndexPort;
  registerFlush?: (handler: (() => Promise<boolean>) | null) => void;
}

interface ReadingSession {
  pdf: LocalPdf;
  initial: PdfPosition;
  first: PdfPageDimensions;
}

export function PdfReader(props: PdfReaderProps) {
  const { document, range, reading } = props;
  const [session, setSession] = useState<ReadingSession>();
  const [openError, setOpenError] = useState("");
  const [retry, setRetry] = useState(0);

  useEffect(() => {
    setOpenError("");
    setSession(undefined);
    const abort = new AbortController();
    async function open() {
      try {
        const [pdf, saved] = await Promise.all([
          openLocalPdf(document, range, abort.signal), reading.getPosition(document.id),
        ]);
        const initial = { ...(saved ?? DEFAULT_POSITION), page: Math.min(saved?.page ?? 1, pdf.pageCount) };
        const first = await pdf.pageDimensions(initial.page, abort.signal);
        if (!abort.signal.aborted) setSession({ pdf, initial, first });
      } catch (error) {
        if (abort.signal.aborted) return;
        abort.abort();
        setOpenError(error instanceof RangeError ? error.message : "Nie udało się otworzyć PDF. Sprawdź, czy plik jest poprawny i nie wymaga hasła.");
      }
    }
    void open();
    return () => abort.abort();
  }, [document.id, document.byteLength, document.documentVersion, range, reading, retry]);

  if (openError) return <div className="pdf-reader-message"><p role="alert">{openError}</p><button type="button" onClick={() => setRetry(retry + 1)}>Spróbuj ponownie</button></div>;
  if (!session) return <p className="pdf-reader-message" role="status">Otwieranie PDF…</p>;
  return <ReaderSession {...props} {...session} />;
}

function ReaderSession({ document: info, reading, index, range, registerFlush, pdf, initial, first }: PdfReaderProps & ReadingSession) {
  const [position, setPosition] = useState(initial);
  const [pageInput, setPageInput] = useState(String(initial.page));
  const [viewport, setViewport] = useState({ width: 580, height: 480 });
  const [measurements, setMeasurements] = useState(() => new Map([[initial.page, first]]));
  const [searchOpen, setSearchOpen] = useState(false);
  const [readerError, setReaderError] = useState("");
  const [positionError, setPositionError] = useState(false);
  const [selectionStatus, setSelectionStatus] = useState("");
  const [selectionAvailable, setSelectionAvailable] = useState(false);
  const [savingAnchors, setSavingAnchors] = useState(false);
  const [anchorVersion, setAnchorVersion] = useState(0);
  const scroller = useRef<HTMLDivElement>(null);
  const visiblePages = useRef(new Map<number, PdfSelectablePage>());
  const selected = useRef<{ anchors: PdfPageSelection[]; operationId: string; range: Range } | null>(null);
  const anchorWrite = useRef<Promise<boolean> | null>(null);
  const scrollFrame = useRef<number | null>(null);
  const current = useRef(initial);
  const nextWrite = useRef<PdfPosition | null>(null);
  const activeWrite = useRef<Promise<boolean> | null>(null);
  const previousTop = useRef(0);
  const pendingJump = useRef<number | null>(initial.page);
  const [jump, setJump] = useState(0);

  const { zoom, rotation } = position;
  const layout = useMemo(() => pageLayout(pdf.pageCount, viewport, zoom, rotation, first, measurements),
    [first, measurements, pdf.pageCount, rotation, viewport, zoom]);
  const previousLayout = useRef(layout);

  const drainPosition = useCallback(async () => {
    if (activeWrite.current) return activeWrite.current;
    if (!nextWrite.current) return true;
    const promise = (async () => {
      while (nextWrite.current) {
        const value = nextWrite.current;
        nextWrite.current = null;
        try {
          await reading.savePosition(info.id, value);
          setPositionError(false);
        } catch {
          nextWrite.current ??= value;
          setPositionError(true);
          return false;
        }
      }
      return true;
    })();
    activeWrite.current = promise;
    try { return await promise; }
    finally { activeWrite.current = null; }
  }, [info.id, reading]);

  const updatePosition = useCallback((value: PdfPosition) => {
    const before = current.current;
    if (before.page === value.page && before.zoom === value.zoom && before.rotation === value.rotation) return;
    current.current = value;
    nextWrite.current = value;
    setPosition(value);
    setPageInput(String(value.page));
    void drainPosition();
  }, [drainPosition]);

  const recordScroll = useCallback(() => {
    const view = scroller.current;
    if (!view || pendingJump.current !== null) return;
    previousTop.current = view.scrollTop;
    updatePosition({ ...current.current, page: layout.pageAt(view.scrollTop) });
  }, [layout, updatePosition]);

  useLayoutEffect(() => {
    registerFlush?.(async () => {
      recordScroll();
      const [positionSaved, anchorsSaved] = await Promise.all([drainPosition(), anchorWrite.current]);
      return positionSaved && anchorsSaved !== false;
    });
    return () => registerFlush?.(null);
  }, [drainPosition, registerFlush, recordScroll]);

  useLayoutEffect(() => {
    const view = scroller.current;
    if (!view) return;
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      if (width > 0 && height > 0) setViewport({ width, height });
    });
    observer.observe(view);
    return () => observer.disconnect();
  }, []);

  useLayoutEffect(() => {
    const view = scroller.current;
    if (!view) return;
    if (scrollFrame.current !== null) cancelAnimationFrame(scrollFrame.current);
    scrollFrame.current = null;
    const previous = previousLayout.current;
    const page = pendingJump.current ?? previous.pageAt(previousTop.current);
    const currentPage = layout.pages[page - 1];
    const oldPage = previous.pages[page - 1];
    const fractionalOffset = pendingJump.current === null ? (previousTop.current - oldPage.top) / oldPage.slot : 0;
    // Webviews can truncate fractional scroll offsets to integer CSS pixels.
    // Round up so an explicit jump does not land in the preceding page's gap.
    view.scrollTop = Math.ceil(currentPage.top + fractionalOffset * currentPage.slot);
    if (layout.width > viewport.width && (previous.width <= viewport.width || view.scrollLeft === 0)) {
      view.scrollLeft = (layout.width - viewport.width) / 2;
    }
    previousTop.current = view.scrollTop;
    previousLayout.current = layout;
    pendingJump.current = null;
  }, [jump, layout, viewport.width]);

  useEffect(() => () => {
    if (scrollFrame.current !== null) cancelAnimationFrame(scrollFrame.current);
  }, []);

  const firstVisible = Math.max(1, position.page - 1);
  const lastVisible = Math.min(pdf.pageCount, firstVisible + MAX_DRAWN_PAGES - 1);
  useEffect(() => {
    const missing: number[] = [];
    for (let page = firstVisible; page <= lastVisible; page++) if (!measurements.has(page)) missing.push(page);
    if (!missing.length) return;
    const abort = new AbortController();
    void Promise.all(missing.map(async (page) => {
      try { return [page, await pdf.pageDimensions(page, abort.signal)] as const; }
      catch { return [page, first] as const; }
    })).then((dimensions) => {
      if (abort.signal.aborted) return;
      setMeasurements((previous) => new Map([...previous, ...dimensions]));
    });
    return () => abort.abort();
  }, [first, firstVisible, lastVisible, measurements, pdf]);

  const registerPage = useCallback((page: number, entry: PdfSelectablePage | null) => {
    if (entry) visiblePages.current.set(page, entry);
    else visiblePages.current.delete(page);
  }, []);

  useEffect(() => {
    let frame: number | undefined;
    function selectionChanged() {
      if (frame !== undefined) cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        const selection = document.getSelection();
        try {
          const anchors = selection ? readSelection(selection, [...visiblePages.current.values()].sort((a, b) => a.page - b.page)) : [];
          selected.current = selection && anchors.length
            ? { anchors, operationId: crypto.randomUUID(), range: selection.getRangeAt(0).cloneRange() }
            : null;
          setSelectionAvailable(anchors.length > 0);
        } catch (error) {
          selected.current = null;
          setSelectionAvailable(false);
          setSelectionStatus(error instanceof Error ? error.message : "Nie można zapisać zaznaczenia.");
        }
      });
    }
    document.addEventListener("selectionchange", selectionChanged);
    return () => {
      document.removeEventListener("selectionchange", selectionChanged);
      if (frame !== undefined) cancelAnimationFrame(frame);
    };
  }, []);

  function saveSelection() {
    if (!selected.current || anchorWrite.current) return;
    const { anchors, operationId, range: originalRange } = selected.current;
    setSavingAnchors(true);
    const write = async () => {
      try {
        await reading.saveAnchors({ documentId: info.id, documentVersion: info.documentVersion, operationId, anchors });
        const selection = document.getSelection();
        if (selected.current?.operationId === operationId && selection?.rangeCount) {
          const currentRange = selection.getRangeAt(0);
          if (currentRange.startContainer === originalRange.startContainer && currentRange.startOffset === originalRange.startOffset &&
              currentRange.endContainer === originalRange.endContainer && currentRange.endOffset === originalRange.endOffset) {
            selection.removeAllRanges();
            selected.current = null;
            setSelectionAvailable(false);
          }
        }
        setAnchorVersion((value) => value + 1);
        setSelectionStatus("Zaznaczenie zapisane.");
        return true;
      } catch {
        setSelectionStatus("Nie udało się zapisać zaznaczenia. Spróbuj ponownie krótszym fragmentem.");
        return false;
      } finally {
        anchorWrite.current = null;
        setSavingAnchors(false);
      }
    };
    anchorWrite.current = write();
  }

  function goToPage(page: number) {
    if (!Number.isInteger(page) || page < 1 || page > pdf.pageCount) {
      setPageInput(String(position.page));
      return;
    }
    pendingJump.current = page;
    updatePosition({ ...current.current, page });
    setJump((value) => value + 1);
  }

  function changeZoom(zoom: number) {
    updatePosition({ ...current.current, zoom: Math.min(250, Math.max(50, zoom)) });
  }

  return (
    <div className="pdf-reader" onKeyDown={(event) => {
      if ((event.ctrlKey || event.metaKey) && event.shiftKey && event.key.toLowerCase() === "h" && selectionAvailable) {
        event.preventDefault();
        saveSelection();
      }
    }}>
      <header className="pdf-toolbar" aria-label="Narzędzia czytnika">
        <form className="pdf-toolbar-group" aria-label="Nawigacja po stronach" onSubmit={(event) => {
          event.preventDefault();
          goToPage(Number(pageInput));
        }}>
          <button type="button" disabled={position.page <= 1} aria-label="Poprzednia strona" title="Poprzednia strona" onClick={() => goToPage(position.page - 1)}><ChevronLeft size={17} aria-hidden="true" /></button>
          <input type="text" inputMode="numeric" pattern="[0-9]+" maxLength={5} aria-label="Numer strony" value={pageInput}
            onChange={(event) => setPageInput(event.target.value)} onBlur={() => setPageInput(String(position.page))} />
          <span className="pdf-page-count">/ {pdf.pageCount}</span>
          <button type="button" disabled={position.page >= pdf.pageCount} aria-label="Następna strona" title="Następna strona" onClick={() => goToPage(position.page + 1)}><ChevronRight size={17} aria-hidden="true" /></button>
        </form>
        <div className="pdf-toolbar-group" aria-label="Rozmiar i obrót">
          <button type="button" disabled={zoom <= 50} aria-label="Pomniejsz" title="Pomniejsz" onClick={() => changeZoom(zoom - 25)}><Minus size={16} aria-hidden="true" /></button>
          <button type="button" className="pdf-zoom-value" aria-label={`Skala ${zoom} procent. Dopasuj szerokość`} title="Dopasuj szerokość" onClick={() => changeZoom(100)}>{zoom}%</button>
          <button type="button" disabled={zoom >= 250} aria-label="Powiększ" title="Powiększ" onClick={() => changeZoom(zoom + 25)}><Plus size={16} aria-hidden="true" /></button>
          <button type="button" aria-label="Obróć o 90°" title="Obróć o 90°" onClick={() => {
            updatePosition({ ...current.current, rotation: ((rotation + 90) % 360) as PdfPosition["rotation"] });
          }}><RotateCw size={16} aria-hidden="true" /></button>
        </div>
        <div className="pdf-toolbar-group pdf-toolbar-actions">
          <button type="button" disabled={!selectionAvailable || savingAnchors} onPointerDown={(event) => event.preventDefault()}
            aria-keyshortcuts="Control+Shift+H" onClick={saveSelection}><BookmarkPlus size={16} aria-hidden="true" /> Zapisz zaznaczenie</button>
          <button type="button" aria-expanded={searchOpen} aria-controls="pdf-book-search" onClick={() => setSearchOpen(!searchOpen)}><Search size={16} aria-hidden="true" /> Szukaj</button>
        </div>
      </header>
      {(readerError || positionError || selectionStatus) && <div className="pdf-reader-status" role={readerError || positionError ? "alert" : "status"}>
        {positionError ? <>Nie udało się zapisać pozycji. <button type="button" onClick={() => void drainPosition()}>Ponów zapis</button></> : readerError || selectionStatus}
      </div>}
      <div className="pdf-reader-body" data-search-open={searchOpen}>
        <div ref={scroller} className="pdf-scroller" tabIndex={0} role="region" aria-label="Strony dokumentu PDF" onScroll={() => {
          if (scrollFrame.current !== null) return;
          scrollFrame.current = requestAnimationFrame(() => {
            scrollFrame.current = null;
            recordScroll();
          });
        }}>
          <div className="pdf-stage" style={{ width: layout.width, height: layout.height }}>
            {layout.pages.slice(firstVisible - 1, lastVisible).map((page) => (
              <div className="pdf-page-slot" key={page.number} style={{ top: page.top + 10 }}>
                <PdfPage key={`${rotation}:${page.width}`} page={page.number} pdf={pdf} width={page.width} height={page.height}
                  rotation={rotation} reading={{ port: reading, documentId: info.id, version: anchorVersion }}
                  registerPage={registerPage} reportError={setReaderError} />
              </div>
            ))}
          </div>
        </div>
        <PdfSearch document={info} range={range} index={index} opened={searchOpen} goToPage={goToPage} />
      </div>
    </div>
  );
}

interface ReaderPage { number: number; top: number; width: number; height: number; slot: number }

function pageLayout(count: number, viewport: PdfPageDimensions, zoom: number, rotation: number,
  base: PdfPageDimensions, measured: Map<number, PdfPageDimensions>) {
  const sideways = rotation % 180 !== 0;
  const scale = Math.max(96, Math.min(820, viewport.width - 36)) * zoom / 100 / (sideways ? base.height : base.width);
  const pages: ReaderPage[] = [];
  let height = 0;
  let width = viewport.width;
  for (let index = 0; index < count; index++) {
    const number = index + 1;
    const natural = measured.get(number) ?? base;
    const size = sideways ? { width: natural.height, height: natural.width } : natural;
    const boundedScale = Math.min(scale, 3200 / Math.max(size.width, size.height));
    const pageWidth = size.width * boundedScale;
    const pageHeight = size.height * boundedScale;
    const slot = Math.max(pageHeight + PAGE_GAP, viewport.height / 3);
    pages.push({ number, top: height, width: pageWidth, height: pageHeight, slot });
    height += slot;
    width = Math.max(width, pageWidth + 32);
  }
  const lastPage = pages[pages.length - 1];
  height = Math.max(height, lastPage.top + viewport.height);
  function pageAt(top: number) {
    let first = 0;
    let last = pages.length - 1;
    while (first < last) {
      const middle = Math.ceil((first + last) / 2);
      if (pages[middle].top <= top + 1) first = middle;
      else last = middle - 1;
    }
    return pages[first].number;
  }
  return { pages, width, height, pageAt };
}
