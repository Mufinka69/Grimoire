import {
  AnnotationMode,
  getDocument,
  PDFDataRangeTransport,
  PDFWorker,
} from "pdfjs-dist/legacy/build/pdf.mjs";
import workerUrl from "pdfjs-dist/legacy/build/pdf.worker.min.mjs?url";
import {
  PDF_MAX_INDEX_PAGE_BYTES,
  PDF_MAX_RANGE_BYTES,
  type PdfIndexPage,
  type PdfInfo,
  type PdfRangePort,
} from "../contracts/pdf";

const RANGE_CHUNK_BYTES = 64 * 1024;
const MAX_REQUEST_BYTES = 8 * PDF_MAX_RANGE_BYTES;
const MAX_PAGE_PIXELS = 4 * 1024 * 1024;
const MAX_CANVAS_SIDE = 4096;

class PdfRangeTransport extends PDFDataRangeTransport {
  private pending = Promise.resolve();
  private closed = false;

  constructor(
    private readonly info: PdfInfo,
    private readonly port: PdfRangePort,
    private readonly onError: (reason: unknown) => void,
  ) {
    super(info.byteLength, null, true);
  }

  override requestDataRange(begin: number, end: number): void {
    this.pending = this.pending.then(async () => {
      if (this.closed) return;
      if (!Number.isSafeInteger(begin) || !Number.isSafeInteger(end) ||
        begin < 0 || end > this.info.byteLength || end <= begin ||
        end - begin > MAX_REQUEST_BYTES) {
        throw new RangeError("Niedozwolony zakres odczytu PDF.");
      }

      // PDF.js can coalesce several chunks. Its range reader accepts the
      // complete response once, while each IPC response stays bounded.
      const bytes = new Uint8Array(end - begin);
      for (let offset = begin; offset < end; offset += PDF_MAX_RANGE_BYTES) {
        const limit = Math.min(end, offset + PDF_MAX_RANGE_BYTES);
        const part = await this.port.readRange(this.info.documentVersion, offset, limit);
        if (this.closed) return;
        if (part.byteLength !== limit - offset) throw new Error("Niepełny odczyt PDF.");
        bytes.set(new Uint8Array(part), offset - begin);
      }
      this.onDataRange(begin, bytes);
    }).catch((error: unknown) => {
      if (this.closed) return;
      this.abort();
      this.onError(error);
    });
  }

  override abort(): void {
    this.closed = true;
  }
}

export interface LocalPdf {
  pageCount: number;
  renderPage(pageNumber: number, canvas: HTMLCanvasElement): Promise<void>;
  extractPage(pageNumber: number): Promise<PdfIndexPage>;
  close(): Promise<void>;
}

export async function openLocalPdf(
  info: PdfInfo,
  port: PdfRangePort,
  signal?: AbortSignal,
): Promise<LocalPdf> {
  signal?.throwIfAborted();
  const nativeWorker = new Worker(workerUrl, { type: "module" });
  // @ts-expect-error PDF.js 6.5.438 declares port as null despite accepting Worker.
  const worker = new PDFWorker({ port: nativeWorker });
  const lifetime = new AbortController();
  const ranges = new PdfRangeTransport(info, port, (reason) => lifetime.abort(reason));
  const assets = new URL("/pdfjs/", location.href);
  const task = getDocument({
    worker,
    range: ranges,
    rangeChunkSize: RANGE_CHUNK_BYTES,
    disableStream: true,
    disableAutoFetch: true,
    stopAtErrors: true,
    enableXfa: false,
    useWasm: false,
    useWorkerFetch: false,
    cMapUrl: new URL("cmaps/", assets).href,
    standardFontDataUrl: new URL("standard_fonts/", assets).href,
    wasmUrl: new URL("decoders/", assets).href,
    disableFontFace: true,
    isImageDecoderSupported: false,
    isOffscreenCanvasSupported: false,
    maxImageSize: 16 * 1024 * 1024,
    canvasMaxAreaInBytes: MAX_PAGE_PIXELS * 4,
  });

  function untilClosed<T>(promise: Promise<T>): Promise<T> {
    return new Promise((resolve, reject) => {
      const onClose = () => reject(lifetime.signal.reason);
      lifetime.signal.addEventListener("abort", onClose, { once: true });
      // Attach promise handlers even when already aborted to consume
      // any later PDF.js rejection.
      void promise.then(resolve, reject).finally(() =>
        lifetime.signal.removeEventListener("abort", onClose),
      );
      if (lifetime.signal.aborted) onClose();
    });
  }

  let renderedCanvas: HTMLCanvasElement | undefined;
  let closing: Promise<void> | undefined;
  let workerFailed = false;
  function close(): Promise<void> {
    closing ??= (async () => {
      ranges.abort();
      signal?.removeEventListener("abort", onAbort);
      if (renderedCanvas) renderedCanvas.width = renderedCanvas.height = 0;
      // A broken or hung worker cannot acknowledge PDF.js termination.
      let timer: ReturnType<typeof setTimeout> | undefined;
      try {
        if (!workerFailed) {
          await Promise.race([
            task.destroy(),
            new Promise<void>((resolve) => { timer = setTimeout(resolve, 1000); }),
          ]);
        }
      } finally {
        clearTimeout(timer);
        worker.destroy();
        nativeWorker.terminate();
      }
    })();
    lifetime.abort();
    return closing;
  }

  function onAbort() {
    lifetime.abort(signal?.reason);
  }
  signal?.addEventListener("abort", onAbort, { once: true });
  nativeWorker.addEventListener("error", () => {
    workerFailed = true;
    lifetime.abort(new Error("Nie udało się uruchomić workera PDF."));
  });
  lifetime.signal.addEventListener("abort", () => { void close().catch(() => undefined); }, { once: true });

  try {
    const pdf = await untilClosed(task.promise);
    let rendering = false;
    return {
      pageCount: pdf.numPages,
      async renderPage(pageNumber, canvas) {
        lifetime.signal.throwIfAborted();
        if (rendering) throw new Error("Trwa renderowanie strony PDF.");
        rendering = true;
        let releasePage: (() => void) | undefined;
        try {
          const page = await untilClosed(pdf.getPage(pageNumber));
          releasePage = () => { page.cleanup(); };
          const { width, height } = page.getViewport({ scale: 1 });
          if (!(width > 0 && height > 0 && Number.isFinite(width * height))) {
            throw new RangeError("Nieprawidłowy rozmiar strony PDF.");
          }
          const scale = Math.min(1, MAX_CANVAS_SIDE / width, MAX_CANVAS_SIDE / height,
            Math.sqrt(MAX_PAGE_PIXELS / (width * height)));
          const viewport = page.getViewport({ scale });
          if (renderedCanvas && renderedCanvas !== canvas) renderedCanvas.width = renderedCanvas.height = 0;
          renderedCanvas = canvas;
          canvas.width = Math.max(1, Math.floor(viewport.width));
          canvas.height = Math.max(1, Math.floor(viewport.height));
          const render = page.render({ canvas, viewport, annotationMode: AnnotationMode.DISABLE });
          const cancel = () => render.cancel();
          lifetime.signal.addEventListener("abort", cancel, { once: true });
          try {
            await untilClosed(render.promise);
          } finally {
            lifetime.signal.removeEventListener("abort", cancel);
          }
        } finally {
          releasePage?.();
          rendering = false;
        }
      },
      async extractPage(pageNumber) {
        lifetime.signal.throwIfAborted();
        const page = await untilClosed(pdf.getPage(pageNumber));
        const reader = page.streamTextContent({ disableNormalization: true }).getReader();
        const bytes = new Uint8Array(PDF_MAX_INDEX_PAGE_BYTES);
        const encoder = new TextEncoder();
        let size = 0;
        let truncated = false;
        function append(text: string) {
          const { read, written } = encoder.encodeInto(text, bytes.subarray(size));
          size += written;
          truncated ||= read !== text.length;
        }
        try {
          while (!truncated) {
            const { done, value } = await untilClosed(reader.read());
            if (done) break;
            for (const item of value.items) {
              append(item.str);
              if (item.hasEOL) append("\n");
              if (truncated) break;
            }
          }
        } finally {
          if (!lifetime.signal.aborted) await untilClosed(reader.cancel());
          page.cleanup();
        }
        return { text: new TextDecoder().decode(bytes.subarray(0, size)).trim(), truncated };
      },
      close,
    };
  } catch (error) {
    await close().catch(() => undefined);
    throw error;
  }
}
