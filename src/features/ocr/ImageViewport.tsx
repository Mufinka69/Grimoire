import { useEffect, useRef, useState, type PointerEvent, type WheelEvent } from "react";
import { Check, Crop, Maximize2, Move, RotateCcw, RotateCw, X, ZoomIn, ZoomOut } from "lucide-react";
import type { OcrPixelRect, OcrProposal } from "../../platform/contracts/ocr";
import type { InspectedLocalImage } from "./localImage";

interface ImageViewportProps {
  image: InspectedLocalImage;
  proposal?: OcrProposal;
  locked: boolean;
  highlightedUncertaintyIndex?: number | null;
  onSelectionChange(pending: boolean): void;
  onApplyCrop(rect: OcrPixelRect, intent?: "crop" | "retranscribe"): void;
  onRotate(delta: 90 | 270): void;
  onResetTransform(): void;
}

interface NormRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

const MIN_ZOOM = 0.5;
const MAX_ZOOM = 4.0;
const ZOOM_STEP = 0.25;

function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value));
}

function toPixelRect(norm: NormRect, imgW: number, imgH: number): OcrPixelRect {
  const x = clamp(Math.round(norm.x * imgW), 0, Math.max(0, imgW - 1));
  const y = clamp(Math.round(norm.y * imgH), 0, Math.max(0, imgH - 1));
  const width = clamp(Math.round(norm.width * imgW), 1, Math.max(1, imgW - x));
  const height = clamp(Math.round(norm.height * imgH), 1, Math.max(1, imgH - y));
  return { x, y, width, height };
}

export function ImageViewport({
  image,
  proposal,
  locked,
  highlightedUncertaintyIndex = null,
  onSelectionChange,
  onApplyCrop,
  onRotate,
  onResetTransform,
}: ImageViewportProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [mode, setMode] = useState<"pan" | "crop">("pan");
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [selection, setSelection] = useState<NormRect | null>(null);
  const [dragging, setDragging] = useState(false);

  const panOrigin = useRef<{ pointerId: number; startX: number; startY: number; baseX: number; baseY: number } | null>(null);
  const cropOrigin = useRef<{ pointerId: number; nx: number; ny: number } | null>(null);

  useEffect(() => {
    const ctx = canvasRef.current?.getContext("2d");
    if (ctx) {
      ctx.clearRect(0, 0, image.preview.width, image.preview.height);
      ctx.drawImage(image.preview, 0, 0);
    }
  }, [image]);

  useEffect(() => {
    setZoom(1);
    setPan({ x: 0, y: 0 });
    setSelection(null);
    onSelectionChange(false);
    setDragging(false);
    panOrigin.current = null;
    cropOrigin.current = null;
  }, [image]);

  function clientToNorm(clientX: number, clientY: number): { nx: number; ny: number } | null {
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0 || rect.height <= 0) return null;
    return {
      nx: clamp((clientX - rect.left) / rect.width, 0, 1),
      ny: clamp((clientY - rect.top) / rect.height, 0, 1),
    };
  }

  function onPointerDown(event: PointerEvent<HTMLDivElement>) {
    if (locked || event.button !== 0) return;
    if (mode === "crop") {
      const point = clientToNorm(event.clientX, event.clientY);
      if (!point) return;
      try { event.currentTarget.setPointerCapture(event.pointerId); } catch {}
      cropOrigin.current = { pointerId: event.pointerId, ...point };
      onSelectionChange(true);
      setSelection({ x: point.nx, y: point.ny, width: 0, height: 0 });
      setDragging(true);
      return;
    }
    try { event.currentTarget.setPointerCapture(event.pointerId); } catch {}
    panOrigin.current = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      baseX: pan.x,
      baseY: pan.y,
    };
    setDragging(true);
  }

  function onPointerMove(event: PointerEvent<HTMLDivElement>) {
    if (cropOrigin.current && cropOrigin.current.pointerId === event.pointerId) {
      const point = clientToNorm(event.clientX, event.clientY);
      if (!point) return;
      const x = Math.min(cropOrigin.current.nx, point.nx);
      const y = Math.min(cropOrigin.current.ny, point.ny);
      const width = Math.abs(point.nx - cropOrigin.current.nx);
      const height = Math.abs(point.ny - cropOrigin.current.ny);
      setSelection({ x, y, width, height });
      return;
    }
    if (panOrigin.current && panOrigin.current.pointerId === event.pointerId) {
      const dx = event.clientX - panOrigin.current.startX;
      const dy = event.clientY - panOrigin.current.startY;
      setPan({ x: panOrigin.current.baseX + dx, y: panOrigin.current.baseY + dy });
    }
  }

  function finishPointer(event: PointerEvent<HTMLDivElement>) {
    if (cropOrigin.current && cropOrigin.current.pointerId === event.pointerId) {
      cropOrigin.current = null;
      setDragging(false);
      if (!selection || selection.width < 0.01 || selection.height < 0.01) {
        setSelection(null);
        onSelectionChange(false);
      }
    }
    if (panOrigin.current && panOrigin.current.pointerId === event.pointerId) {
      panOrigin.current = null;
      setDragging(false);
    }
    try {
      if (event.currentTarget.hasPointerCapture(event.pointerId)) {
        event.currentTarget.releasePointerCapture(event.pointerId);
      }
    } catch {}
  }

  function onWheel(event: WheelEvent<HTMLDivElement>) {
    if (!event.ctrlKey && zoom === 1) return;
    event.preventDefault();
    const delta = event.deltaY < 0 ? ZOOM_STEP : -ZOOM_STEP;
    setZoom((prev) => {
      const next = clamp(Math.round((prev + delta) * 100) / 100, MIN_ZOOM, MAX_ZOOM);
      if (next <= 1) setPan({ x: 0, y: 0 });
      return next;
    });
  }

  function changeZoom(delta: number) {
    setZoom((prev) => {
      const next = clamp(Math.round((prev + delta) * 100) / 100, MIN_ZOOM, MAX_ZOOM);
      if (next <= 1) setPan({ x: 0, y: 0 });
      return next;
    });
  }

  function resetView() {
    setZoom(1);
    setPan({ x: 0, y: 0 });
  }

  const selectionPx = selection ? toPixelRect(selection, image.source.width, image.source.height) : null;
  const transformNote = image.rotation !== 0 || image.crop
    ? ` · obrót ${image.rotation}°${image.crop ? ` · kadr ${image.crop.width}×${image.crop.height}` : ""}`
    : "";

  return (
    <figure className="ocr-original">
      <div className="ocr-viewport-toolbar" role="toolbar" aria-label="Narzędzia podglądu i kadrowania zdjęcia">
        <div className="ocr-viewport-group">
          <button
            type="button"
            className={`ocr-mini-btn${mode === "pan" ? " ocr-btn-active" : ""}`}
            aria-pressed={mode === "pan"}
            disabled={locked}
            onClick={() => {
              setMode("pan");
              setSelection(null);
              onSelectionChange(false);
            }}
          >
            <Move size={14} aria-hidden="true" /> Przesuwaj
          </button>
          <button
            type="button"
            className={`ocr-mini-btn${mode === "crop" ? " ocr-btn-active" : ""}`}
            aria-pressed={mode === "crop"}
            disabled={locked}
            onClick={() => setMode("crop")}
          >
            <Crop size={14} aria-hidden="true" /> Kadruj myszą
          </button>
        </div>

        <div className="ocr-viewport-group">
          <button
            type="button"
            className="ocr-mini-btn"
            aria-label="Oddal podgląd zdjęcia"
            disabled={zoom <= MIN_ZOOM}
            onClick={() => changeZoom(-ZOOM_STEP)}
          >
            <ZoomOut size={14} aria-hidden="true" />
          </button>
          <span className="ocr-zoom-readout" aria-label="Powiększenie zdjęcia">
            {Math.round(zoom * 100)}%
          </span>
          <button
            type="button"
            className="ocr-mini-btn"
            aria-label="Przybliż podgląd zdjęcia"
            disabled={zoom >= MAX_ZOOM}
            onClick={() => changeZoom(ZOOM_STEP)}
          >
            <ZoomIn size={14} aria-hidden="true" />
          </button>
          <button
            type="button"
            className="ocr-mini-btn"
            aria-label="Dopasuj widok zdjęcia"
            disabled={zoom === 1 && pan.x === 0 && pan.y === 0}
            onClick={resetView}
          >
            <Maximize2 size={14} aria-hidden="true" /> Dopasuj
          </button>
        </div>

        <div className="ocr-viewport-group">
          <button type="button" className="ocr-mini-btn" disabled={locked} onClick={() => onRotate(270)}>
            <RotateCcw size={14} aria-hidden="true" /> Obróć −90°
          </button>
          <button type="button" className="ocr-mini-btn" disabled={locked} onClick={() => onRotate(90)}>
            <RotateCw size={14} aria-hidden="true" /> Obróć +90°
          </button>
          {(image.rotation !== 0 || image.crop) && (
            <button type="button" className="ocr-mini-btn" disabled={locked} onClick={onResetTransform}>
              Resetuj kadr
            </button>
          )}
        </div>
      </div>

      <div
        className={`ocr-viewport ocr-viewport-${mode}${dragging ? " ocr-viewport-dragging" : ""}`}
        aria-label="Obszar podglądu i zaznaczania kadru zdjęcia"
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={finishPointer}
        onPointerCancel={finishPointer}
        onWheel={onWheel}
        onDoubleClick={() => { if (mode === "pan") resetView(); }}
      >
        <div
          className="ocr-raster"
          style={{
            maxWidth: `calc(27.875rem * ${image.source.width / image.source.height})`,
            transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
            transformOrigin: "0 0",
          }}
        >
          <canvas
            ref={canvasRef}
            width={image.preview.width}
            height={image.preview.height}
            aria-label="Podgląd przygotowanego zdjęcia do wysłania"
          />
          {proposal?.uncertainties.some(({ bounds }) => bounds) && (
            <svg viewBox="0 0 1 1" preserveAspectRatio="none" aria-hidden="true" className="ocr-markers">
              {proposal.uncertainties.map(({ label, bounds }, index) => bounds && (
                <rect
                  key={`${label}-${index}`}
                  {...bounds}
                  className={highlightedUncertaintyIndex === index ? "ocr-marker-highlighted" : undefined}
                  vectorEffect="non-scaling-stroke"
                />
              ))}
            </svg>
          )}
          {selection && selection.width > 0 && selection.height > 0 && (
            <svg viewBox="0 0 1 1" preserveAspectRatio="none" aria-hidden="true" className="ocr-crop-overlay">
              <defs>
                <mask id="ocr-crop-hole">
                  <rect x="0" y="0" width="1" height="1" fill="white" />
                  <rect x={selection.x} y={selection.y} width={selection.width} height={selection.height} fill="black" />
                </mask>
              </defs>
              <rect x="0" y="0" width="1" height="1" className="ocr-crop-dim" mask="url(#ocr-crop-hole)" />
              <rect
                x={selection.x}
                y={selection.y}
                width={selection.width}
                height={selection.height}
                className="ocr-crop-box"
                vectorEffect="non-scaling-stroke"
              />
            </svg>
          )}
        </div>
      </div>

      {mode === "crop" && !selectionPx && (
        <p className="ocr-crop-hint">Przeciągnij myszą na zdjęciu, aby zaznaczyć fragment do rozpoznania OCR.</p>
      )}

      {selectionPx && (
        <div className="ocr-crop-confirm" aria-label="Potwierdzenie zaznaczonego kadru">
          <span>
            Zaznaczony kadr: <strong>{selectionPx.width} × {selectionPx.height} px</strong> (x={selectionPx.x}, y={selectionPx.y})
          </span>
          <div className="ocr-viewport-group">
            <button
              type="button"
              className="ocr-mini-btn ocr-btn-primary"
              disabled={locked}
              onClick={() => {
                onApplyCrop(selectionPx, "crop");
                setMode("pan");
              }}
            >
              <Check size={14} aria-hidden="true" /> Zastosuj zaznaczony kadr
            </button>
            <button
              type="button"
              className="ocr-mini-btn"
              disabled={locked}
              onClick={() => {
                onApplyCrop(selectionPx, "retranscribe");
                setMode("pan");
              }}
            >
              <Crop size={14} aria-hidden="true" /> Przygotuj fragment do ponownego OCR
            </button>
            <button
              type="button"
              className="ocr-mini-btn"
              disabled={locked}
              onClick={() => { setSelection(null); onSelectionChange(false); }}
            >
              <X size={14} aria-hidden="true" /> Anuluj zaznaczenie
            </button>
          </div>
        </div>
      )}

      <figcaption>
        {image.name} · {image.source.width} × {image.source.height} px{transformNote}
      </figcaption>
    </figure>
  );
}
