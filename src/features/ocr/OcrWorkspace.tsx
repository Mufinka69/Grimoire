import { useEffect, useMemo, useRef, useState, type ChangeEvent } from "react";
import { ArrowLeft, Crop, Eye, EyeOff, FileOutput, ImagePlus, RefreshCw, RotateCcw, RotateCw, ShieldAlert, ShieldCheck, Undo2, XCircle } from "lucide-react";
import sampleImage from "../../../tests/fixtures/ocr/v0.1.0/images/pl-03.png?inline";
import type {
  LocalOcrAdapter,
  NativeOcrPreparePort,
  OcrCostEstimate,
  OcrModelOption,
  OcrPixelRect,
  OcrProposal,
  OcrRotation,
  OllamaBridgeStatus,
  OllamaOcrManifest,
} from "../../platform/contracts/ocr";
import {
  DEFAULT_OCR_OUTPUT_CAP,
  defaultOcrCatalog,
  estimateOcrCostLocally,
  fixtureOcr,
} from "../../platform/memory/ocr";
import { NotePreview } from "../editor/NotePreview";
import {
  inspectLocalImage,
  prepareLocalTransform,
  renderPreparedBase64Preview,
  type InspectedLocalImage,
} from "./localImage";
import "./ocr.css";

const MAX_TRANSCRIPT_LENGTH = 256 * 1024;
const LOCAL_OLLAMA_OCR_OUTPUT_CAP = 6144;

interface OcrWorkspaceProps {
  onClose(): void;
  onExport?(input: { title: string; source: string }): Promise<"saved" | "cancelled">;
  registerCloseGuard?(guard: (() => boolean) | null, dirty?: boolean): void;
  adapter?: LocalOcrAdapter;
  nativePort?: NativeOcrPreparePort;
}

type Status = { message: string; error?: boolean };

function displayError(error: unknown, fallback: string) {
  if (typeof error === "string" && error.trim()) return error;
  if (error instanceof Error && error.message.trim()) return error.message;
  if (typeof error === "object" && error) {
    const code = "code" in error && typeof error.code === "string" ? error.code : "";
    const message = "message" in error && typeof error.message === "string" ? error.message.trim() : "";
    if (message) return message;
    if (code) return `${fallback} (${code})`;
  }
  return fallback;
}

function formatDurationMs(ms: number): string {
  if (ms < 1000) return `${Math.round(ms)} ms`;
  const seconds = ms / 1000;
  if (seconds < 60) return `${seconds.toFixed(1).replace(".", ",")} s`;
  const mins = Math.floor(seconds / 60);
  const rem = (seconds - mins * 60).toFixed(1).replace(".", ",");
  return `${mins} min ${rem} s`;
}

function fallbackFailureMessage(status: string, code?: string): string {
  if (status === "limited") {
    return "Model wyczerpał limit tokenów wyjścia przed zwróceniem kompletnego JSON OCR. Spróbuj wariantu Instruct (np. qwen3-vl:8b-instruct) lub przytnij kadr zdjęcia.";
  }
  switch (code) {
    case "authentication":
      return "Błąd uwierzytelnienia izolowanego mostka Ollama — wykryto niezgodny token lub brak dowodu HMAC.";
    case "transport":
      return "Nie udało się połączyć z lokalnym serwerem Ollama lub upłynął limit czasu odpowiedzi.";
    case "malformedResponse":
      return "Model Ollama zwrócił odpowiedź niezgodną ze schematem JSON OCR — zachowano dotychczasową zawartość edytora.";
    case "incompleteResponse":
    case "incompleteStream":
      return "Strumień odpowiedzi lokalnego modelu Ollama został przerwany przed zakończeniem.";
    case "invalidRequest":
      return "Żądanie OCR zostało odrzucone przez bramkę weryfikacji (niezgodny digest, model chmurowy lub nieprawidłowe parametry).";
    default:
      return "Lokalny model Ollama nie zwrócił poprawnego wyniku OCR.";
  }
}

function fixtureFile() {
  const content = atob(sampleImage.slice(sampleImage.indexOf(",") + 1));
  return new File([Uint8Array.from(content, (character) => character.charCodeAt(0))], "pl-03.png", { type: "image/png" });
}

function modelKey(model: OcrModelOption) {
  return `${model.providerId}::${model.recipientId}::${model.modelId}`;
}

function formatMicroUsd(micro?: number, currency?: string) {
  if (micro === undefined) return "nieznany (blokuje wysyłkę w limicie budżetu)";
  if (micro === 0) return "0,0000 USD (lokalnie)";
  const dollars = micro / 1_000_000;
  return `${dollars.toFixed(6).replace(".", ",")} ${currency ?? "USD"}`;
}

function nextRotation(current: OcrRotation, delta: 90 | 270): OcrRotation {
  return ((current + delta) % 360) as OcrRotation;
}

function OriginalImage({ image, proposal }: { image: InspectedLocalImage; proposal?: OcrProposal }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    canvas.current?.getContext("2d")?.drawImage(image.preview, 0, 0);
  }, [image]);

  const sizeKiB = (image.source.byteLength / 1024).toFixed(1).replace(".", ",");
  const exifNote = image.source.exifOrientationApplied && image.source.exifOrientationApplied > 1
    ? ` · EXIF #${image.source.exifOrientationApplied} znormalizowany`
    : "";
  const transformNote = image.rotation !== 0 || image.crop
    ? ` · obrót ${image.rotation}°${image.crop ? ` · kadr ${image.crop.width}×${image.crop.height}` : ""}`
    : "";
  const engineNote = image.preparedByNative ? " · oczyszczono natywnie (Rust)" : " · oczyszczono lokalnie";
  const originalDiffers = image.originalSource.sha256 !== image.source.sha256;
  const originalNote = originalDiffers
    ? ` (oryginał: ${image.originalSource.width} × ${image.originalSource.height}, SHA-256: ${image.originalSource.sha256.slice(0, 12)}…)`
    : "";

  return <figure className="ocr-original">
    <div className="ocr-raster">
      <canvas ref={canvas} width={image.preview.width} height={image.preview.height} aria-label="Podgląd przygotowanego zdjęcia do wysłania" />
      {proposal?.uncertainties.some(({ bounds }) => bounds) && (
        <svg viewBox="0 0 1 1" preserveAspectRatio="none" aria-hidden="true" className="ocr-markers">
          {proposal.uncertainties.map(({ label, bounds }, index) => bounds && (
            <rect key={`${label}-${index}`} {...bounds} vectorEffect="non-scaling-stroke" />
          ))}
        </svg>
      )}
    </div>
    <figcaption>
      {image.name} · przygotowany: {image.source.width} × {image.source.height} · {sizeKiB} KiB · SHA-256: {image.source.sha256.slice(0, 12)}…{exifNote}{transformNote}{engineNote}{originalNote}
    </figcaption>
  </figure>;
}

export function OcrWorkspace({ onClose, onExport, registerCloseGuard, adapter = fixtureOcr, nativePort }: OcrWorkspaceProps) {
  const fallbackCatalog = useMemo(() => adapter.catalog?.() ?? defaultOcrCatalog, [adapter]);
  const [catalog, setCatalog] = useState<readonly OcrModelOption[]>(fallbackCatalog);
  const [selectedKey, setSelectedKey] = useState<string>(() => modelKey(fallbackCatalog[0]));
  const selectedModel = useMemo(
    () => catalog.find((item) => modelKey(item) === selectedKey) ?? catalog[0],
    [catalog, selectedKey],
  );

  const [ollamaStatus, setOllamaStatus] = useState<OllamaBridgeStatus>();
  const [image, setImage] = useState<InspectedLocalImage>();
  const [nativeEstimate, setNativeEstimate] = useState<OcrCostEstimate>();
  const [localManifest, setLocalManifest] = useState<OllamaOcrManifest>();
  const [proposal, setProposal] = useState<OcrProposal>();
  const [source, setSource] = useState("");
  const [previousManualEdit, setPreviousManualEdit] = useState<string | null>(null);
  const [exported, setExported] = useState<string>();
  const [status, setStatus] = useState<Status>();
  const [busy, setBusy] = useState(false);
  const [busyLabel, setBusyLabel] = useState("");
  const [elapsedMs, setElapsedMs] = useState(0);
  const [lastDurationMs, setLastDurationMs] = useState<number | null>(null);
  const [showLatexPreview, setShowLatexPreview] = useState(true);
  const [exporting, setExporting] = useState(false);
  const [approvedBinding, setApprovedBinding] = useState<string | null>(null);
  const [cropDraft, setCropDraft] = useState({ x: "0", y: "0", width: "", height: "" });
  const active = useRef<AbortController | null>(null);
  const activeLocalAttemptId = useRef<string | null>(null);
  const activeExport = useRef(false);
  const originalDraft = exported ?? proposal?.latex ?? "";
  const dirty = source !== originalDraft;

  const isVerifiedLocalOllama = Boolean(
    selectedModel.providerId === "ollama"
      && selectedModel.execution === "local"
      && selectedModel.supportsVision
      && selectedModel.modelVersion
      && selectedModel.liveEnabled
      && nativePort?.prepareOllamaManifest
      && nativePort?.runOllamaOcr,
  );
  const currentBinding = isVerifiedLocalOllama
    ? (localManifest ? `manifest::${localManifest.manifestHash}` : null)
    : (image ? `${image.source.sha256}::${modelKey(selectedModel)}` : null);
  const imageApproved = Boolean(currentBinding && approvedBinding === currentBinding);

  function refreshOllamaStatus() {
    if (!nativePort?.ollamaStatus) return;
    void nativePort.ollamaStatus().then((info) => setOllamaStatus(info)).catch(() => {});
  }

  // Load authoritative native Rust model catalog & isolated Ollama bridge status when running inside Tauri desktop.
  useEffect(() => {
    if (!nativePort) {
      setCatalog(fallbackCatalog);
      setOllamaStatus(undefined);
      return;
    }
    let cancelled = false;
    void nativePort.catalog().then((rows) => {
      if (!cancelled && rows.length > 0) {
        setCatalog(rows);
        setSelectedKey((prev) => rows.some((r) => modelKey(r) === prev) ? prev : modelKey(rows[0]));
      }
    }).catch(() => {
      if (!cancelled) setCatalog(fallbackCatalog);
    });
    if (nativePort.ollamaStatus) {
      void nativePort.ollamaStatus().then((info) => {
        if (!cancelled) setOllamaStatus(info);
      }).catch(() => {});
    }
    return () => { cancelled = true; };
  }, [fallbackCatalog, nativePort]);

  // Live elapsed-time ticker during any long-running OCR operation.
  useEffect(() => {
    if (!busy) return;
    const started = performance.now();
    setElapsedMs(0);
    const id = window.setInterval(() => {
      setElapsedMs(performance.now() - started);
    }, 100);
    return () => window.clearInterval(id);
  }, [busy]);

  // Request authoritative preflight estimate from Rust when nativePort is wired.
  useEffect(() => {
    if (!nativePort || !image || !selectedModel.supportsVision) {
      setNativeEstimate(undefined);
      return;
    }
    let cancelled = false;
    void nativePort.estimate({
      providerId: selectedModel.providerId,
      recipientId: selectedModel.recipientId,
      modelId: selectedModel.modelId,
      mediaType: image.source.mediaType,
      width: image.source.width,
      height: image.source.height,
      preparedBase64: image.preparedBase64,
      outputCap: selectedModel.providerId === "ollama" ? LOCAL_OLLAMA_OCR_OUTPUT_CAP : DEFAULT_OCR_OUTPUT_CAP,
    }).then((result) => {
      if (!cancelled) setNativeEstimate(result);
    }).catch(() => {
      if (!cancelled) setNativeEstimate(undefined);
    });
    return () => { cancelled = true; };
  }, [image, nativePort, selectedModel]);

  const estimate = useMemo(() => {
    if (!image || !selectedModel.supportsVision) return undefined;
    if (nativeEstimate) return nativeEstimate;
    const fn = adapter.estimate ?? estimateOcrCostLocally;
    return fn(image.source, selectedModel, DEFAULT_OCR_OUTPUT_CAP);
  }, [adapter, image, nativeEstimate, selectedModel]);

  useEffect(() => () => active.current?.abort(), []);
  useEffect(() => {
    registerCloseGuard?.(() => !active.current && !activeExport.current && (!dirty || window.confirm("Porzucić niewyeksportowaną korektę?")), dirty);
    return () => registerCloseGuard?.(null);
  }, [dirty, registerCloseGuard]);

  function syncCropDraft(next: InspectedLocalImage) {
    setCropDraft({
      x: String(next.crop?.x ?? 0),
      y: String(next.crop?.y ?? 0),
      width: String(next.crop?.width ?? next.source.width),
      height: String(next.crop?.height ?? next.source.height),
    });
  }

  function cancelActiveOperation() {
    if (activeLocalAttemptId.current && nativePort?.cancelOllamaOcr) {
      void nativePort.cancelOllamaOcr(activeLocalAttemptId.current);
    }
    active.current?.abort();
    setBusyLabel("Anulowanie operacji…");
    setStatus({ message: "Anulowanie…" });
  }

  async function run<T>(
    message: string,
    operation: (signal: AbortSignal) => Promise<T>,
    apply: (result: T, durationMs: number) => void,
  ) {
    if (active.current || activeExport.current) return;
    const controller = new AbortController();
    active.current = controller;
    const started = performance.now();
    setBusy(true);
    setBusyLabel(message);
    setStatus({ message });
    try {
      const result = await operation(controller.signal);
      const durationMs = performance.now() - started;
      controller.signal.throwIfAborted();
      setLastDurationMs(durationMs);
      apply(result, durationMs);
    } catch (error) {
      const durationMs = performance.now() - started;
      setLastDurationMs(durationMs);
      if (controller.signal.aborted) setStatus({ message: "Anulowano." });
      else setStatus({ message: displayError(error, "Nie udało się wykonać lokalnej operacji."), error: true });
    } finally {
      active.current = null;
      setBusy(false);
      setBusyLabel("");
    }
  }

  async function prepareWithNativeOrLocal(
    base: InspectedLocalImage,
    rotation: OcrRotation,
    crop: OcrPixelRect | undefined,
    signal: AbortSignal,
  ): Promise<InspectedLocalImage> {
    if (!nativePort) {
      return prepareLocalTransform(base, rotation, crop, signal);
    }
    // R13: Every PNG and JPEG unconditionally passes through native Rust decoding,
    // EXIF normalization, metadata stripping, and clean PNG re-encoding before approval.
    const prepared = await nativePort.prepare({
      mediaType: base.originalSource.mediaType,
      dataBase64: base.originalBase64,
      rotation,
      crop,
    });
    signal.throwIfAborted();
    const preview = await renderPreparedBase64Preview(prepared.mediaType, prepared.previewBase64, signal);
    return {
      ...base,
      source: {
        sha256: prepared.sha256,
        mediaType: prepared.mediaType,
        width: prepared.width,
        height: prepared.height,
        byteLength: prepared.byteLength,
        exifOrientationApplied: prepared.exifOrientationApplied,
      },
      preview,
      preparedBase64: prepared.previewBase64,
      preparedByNative: true,
      rotation,
      crop,
    };
  }

  function load(file: File) {
    if (dirty && !window.confirm("Zastąpić zdjęcie i porzucić niewyeksportowaną korektę?")) return;
    void run("Wczytywanie i oczyszczanie zdjęcia…", async (signal) => {
      const inspected = await inspectLocalImage(file, signal);
      // R13: Always run both PNG and JPEG through preparation (native Rust in desktop mode,
      // metadata-stripping canvas re-encode in browser mode) while preserving originalSource separately.
      return prepareWithNativeOrLocal(inspected, 0, undefined, signal);
    }, (opened) => {
      setImage(opened);
      syncCropDraft(opened);
      setLocalManifest(undefined);
      setProposal(undefined);
      setSource("");
      setPreviousManualEdit(null);
      setExported(undefined);
      setApprovedBinding(null);
      setStatus({ message: "Wczytano i przygotowano zdjęcie bez metadanych." });
    });
  }

  function selectFile(event: ChangeEvent<HTMLInputElement>) {
    const file = event.currentTarget.files?.[0];
    event.currentTarget.value = "";
    if (file) load(file);
  }

  function discoverOllama() {
    if (!nativePort?.discoverOllama) return;
    void run("Wykrywanie lokalnych modeli Ollama (127.0.0.1)…", () => nativePort.discoverOllama!(), (discovered) => {
      refreshOllamaStatus();
      if (discovered.length === 0) {
        setStatus({ message: "Serwer Ollama działa, ale nie wykryto lokalnych (niechmurowych) modeli." });
        return;
      }
      setCatalog((prev) => {
        const withoutOldOllama = prev.filter((item) => item.providerId !== "ollama");
        return [...withoutOldOllama, ...discovered];
      });
      const preferredVision = discovered.find((m) => m.supportsVision && m.liveEnabled && m.modelId.toLowerCase().includes("instruct"))
        ?? discovered.find((m) => m.supportsVision && m.liveEnabled);
      if (preferredVision) {
        setSelectedKey(modelKey(preferredVision));
        setLocalManifest(undefined);
        setApprovedBinding(null);
      }
      setStatus({
        message: preferredVision
          ? `Wykryto ${discovered.length} lokalnych modeli Ollama (wybrano ${preferredVision.modelId}).`
          : `Wykryto ${discovered.length} lokalnych modeli Ollama (wyłącznie loopback).`,
      });
    });
  }

  function applyTransform(rotation: OcrRotation, crop: OcrPixelRect | undefined, label: string) {
    if (!image) return;
    void run(
      "Przygotowywanie kadru bez metadanych…",
      (signal) => prepareWithNativeOrLocal(image, rotation, crop, signal),
      (prepared) => {
        setImage(prepared);
        syncCropDraft(prepared);
        setLocalManifest(undefined);
        setProposal(undefined);
        setApprovedBinding(null);
        setStatus({ message: label });
      },
    );
  }

  function rotate(delta: 90 | 270) {
    if (!image) return;
    const next = nextRotation(image.rotation, delta);
    applyTransform(next, undefined, `Obrócono obraz (${next}°) i usunięto metadane. Wymagane ponowne zatwierdzenie.`);
  }

  function applyCrop() {
    if (!image) return;
    const x = Number(cropDraft.x);
    const y = Number(cropDraft.y);
    const width = Number(cropDraft.width);
    const height = Number(cropDraft.height);
    if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(width) || !Number.isFinite(height)) {
      setStatus({ message: "Podaj poprawne współrzędne kadru w pikselach.", error: true });
      return;
    }
    applyTransform(
      image.rotation,
      { x, y, width, height },
      "Zastosowano kadr i zaktualizowano skrót SHA-256 obrazu.",
    );
  }

  function resetTransform() {
    if (!image) return;
    applyTransform(0, undefined, "Przywrócono oryginalny kadr zdjęcia.");
  }

  function prepareOllamaManifest() {
    if (!image || !isVerifiedLocalOllama || !nativePort?.prepareOllamaManifest || !selectedModel.modelVersion) return;
    void run(
      "Przygotowywanie i pieczętowanie manifestu OCR (Ollama)…",
      () => nativePort.prepareOllamaManifest!({
        modelId: selectedModel.modelId,
        modelVersion: selectedModel.modelVersion!,
        mediaType: image.source.mediaType,
        width: image.source.width,
        height: image.source.height,
        preparedBase64: image.preparedBase64,
        outputCap: LOCAL_OLLAMA_OCR_OUTPUT_CAP,
      }),
      (manifest) => {
        setLocalManifest(manifest);
        setApprovedBinding(null);
        setStatus({
          message: `Przygotowano manifest ${manifest.manifestHash.slice(0, 12)}… dla ${manifest.modelId}. Zatwierdź ręcznie przed inferencją.`,
        });
      },
    );
  }

  function transcribe() {
    if (!image) return;
    if (!selectedModel.supportsVision) {
      setStatus({
        message: "Wybrany model nie obsługuje wejścia obrazowego. Wybierz model wizyjny.",
        error: true,
      });
      return;
    }
    if (isVerifiedLocalOllama && nativePort?.runOllamaOcr) {
      if (!localManifest) {
        setStatus({
          message: "Najpierw przygotuj niezmienny manifest OCR dla tego zdjęcia i zweryfikowanego modelu Ollama.",
          error: true,
        });
        return;
      }
      if (!imageApproved) {
        setStatus({
          message: "Zaznacz ręczne zatwierdzenie dokładnie tego manifestu OCR przed uruchomieniem lokalnego modelu Ollama.",
          error: true,
        });
        return;
      }
      const manifestToRun = localManifest;
      activeLocalAttemptId.current = manifestToRun.attemptId;
      void run(
        `Lokalne rozpoznawanie OCR przez Ollama (${manifestToRun.modelId})…`,
        async () => {
          try {
            return await nativePort.runOllamaOcr!({
              attemptId: manifestToRun.attemptId,
              manifestHash: manifestToRun.manifestHash,
              confirmedByUser: true,
            });
          } finally {
            activeLocalAttemptId.current = null;
          }
        },
        (result, wallMs) => {
          const effectiveMs = result.durationMs ?? wallMs;
          setLastDurationMs(effectiveMs);
          setLocalManifest(undefined);
          setApprovedBinding(null);
          if (result.status === "cancelled") {
            setStatus({ message: "Anulowano." });
            return;
          }
          if (result.status !== "complete" || !result.latex || !result.origin) {
            const detail = result.failureMessage ?? fallbackFailureMessage(result.status, result.failure);
            setStatus({
              message: dirty ? `${detail} Zachowano ręczną korektę.` : detail,
              error: true,
            });
            return;
          }
          if (result.origin.imageSha256 !== image.source.sha256 || result.latex.length > MAX_TRANSCRIPT_LENGTH) {
            throw new Error("Nieprawidłowa odpowiedź lokalnego adaptera Ollama.");
          }
          if (dirty && !window.confirm("Zastąpić ręczną korektę wynikiem lokalnego OCR?")) {
            setStatus({ message: "Zachowano ręczną korektę." });
            return;
          }
          if (dirty && source.trim()) {
            setPreviousManualEdit(source);
          }
          setProposal({
            latex: result.latex,
            blocks: result.blocks,
            uncertainties: result.uncertainties,
            origin: {
              adapterId: "ollama-local-loopback",
              providerId: result.origin.providerId,
              modelId: result.origin.modelId,
              modelVersion: result.origin.modelVersion,
              sourceSha256: result.origin.imageSha256,
              fixtureId: `ollama:${result.origin.modelId}`,
              fixtureVersion: result.origin.modelVersion.slice(0, 12),
            },
          });
          setSource(result.latex);
          setExported(undefined);
          setStatus({
            message: `Zakończono lokalne rozpoznawanie OCR (${result.origin.modelId} · digest ${result.origin.modelVersion.slice(0, 12)}… · czas ${formatDurationMs(effectiveMs)}). Zweryfikuj i popraw LaTeX przed eksportem.`,
          });
        },
      );
      return;
    }
    if (selectedModel.execution === "remote" || !selectedModel.liveEnabled) {
      if (!imageApproved) {
        setStatus({
          message: "Zaznacz jawne zatwierdzenie dokładnie tego przygotowanego obrazu przed uruchomieniem modelu.",
          error: true,
        });
        return;
      }
      setStatus({
        message: `Wysyłka do ${selectedModel.providerId} (${selectedModel.modelId}) jest zablokowana w trybie testowym do czasu zatwierdzenia O03 / uruchomienia produkcyjnego OCR. Żadne dane nie zostały wysłane.`,
        error: true,
      });
      return;
    }
    void run("Sprawdzanie próbki…", (signal) => adapter.transcribe(image.source, signal), (result) => {
      if (!result) {
        setStatus({ message: "Dla tego zdjęcia dostępna jest ręczna transkrypcja." });
        return;
      }
      if (result.origin.sourceSha256 !== image.source.sha256 || result.latex.length > MAX_TRANSCRIPT_LENGTH) {
        throw new Error("Nieprawidłowa odpowiedź adaptera testowego.");
      }
      if (dirty && !window.confirm("Zastąpić korektę transkrypcją testową?")) {
        setStatus({ message: "Zachowano ręczną korektę." });
        return;
      }
      if (dirty && source.trim()) {
        setPreviousManualEdit(source);
      }
      setProposal(result);
      setSource(result.latex);
      setExported(undefined);
      setStatus({ message: "Wczytano deterministyczną transkrypcję testową." });
    });
  }

  function restorePreviousManualEdit() {
    if (previousManualEdit === null) return;
    setSource(previousManualEdit);
    setPreviousManualEdit(null);
    setStatus({ message: "Przywrócono poprzednią ręczną korektę." });
  }

  function revertToRecognizedDraft() {
    if (!proposal) return;
    if (dirty && !window.confirm("Cofnąć ręczne poprawki do surowego wyniku OCR?")) return;
    if (source.trim()) setPreviousManualEdit(source);
    setSource(proposal.latex);
    setStatus({ message: "Przywrócono surowy wynik rozpoznania OCR." });
  }

  async function exportTranscript() {
    if (!onExport || !image || !source.trim() || active.current || activeExport.current) return;
    activeExport.current = true;
    setExporting(true);
    setStatus({ message: "Wybierz miejsce zapisu…" });
    const name = image.name.replace(/\.(png|jpe?g)$/i, "");
    const encoder = new TextEncoder();
    const titleBytes = new Uint8Array(240);
    const { written } = encoder.encodeInto(`Transkrypcja ${name || "zdjęcia"}`, titleBytes);
    const title = new TextDecoder().decode(titleBytes.subarray(0, written)).trim();
    try {
      if (await onExport({ title, source }) === "saved") {
        setExported(source);
        setStatus({ message: "Zapisano plik .tex." });
      } else setStatus({ message: "Anulowano eksport." });
    } catch (error) {
      setStatus({ message: displayError(error, "Nie udało się wyeksportować pliku .tex."), error: true });
    } finally {
      activeExport.current = false;
      setExporting(false);
    }
  }

  const locked = busy || exporting;
  const illegibleBlocks = proposal?.blocks?.filter((b) => b.kind === "illegible") ?? [];
  const requiresExplicitApproval = selectedModel.execution === "remote" || !selectedModel.liveEnabled || isVerifiedLocalOllama;

  return <section className="ocr-workspace" aria-label="Przygotowanie i transkrypcja OCR zdjęcia">
    <p className="ocr-notice">
      Tryb testowy OCR (T30/O05 · {nativePort ? "silnik natywny Rust" : "adapter pamięciowy przeglądarki"}). Obraz jest lokalnie normalizowany i pozbawiany metadanych; wywołania zdalne pozostają zablokowane do decyzji O03.
    </p>

    {ollamaStatus && (
      <div
        className={`ocr-bridge-badge ${
          ollamaStatus.configError
            ? "ocr-bridge-error"
            : ollamaStatus.isolatedVerified
              ? "ocr-bridge-verified"
              : ollamaStatus.bridgeAuthConfigured
                ? "ocr-bridge-configured"
                : "ocr-bridge-warning"
        }`}
        aria-label="Status powiązania z lokalnym Ollama"
      >
        {ollamaStatus.configError ? (
          <>
            <ShieldAlert size={15} aria-hidden="true" />
            <span>Błąd konfiguracji izolowanego Ollama: {ollamaStatus.configError}</span>
          </>
        ) : ollamaStatus.isolatedVerified ? (
          <>
            <ShieldCheck size={15} aria-hidden="true" />
            <span>Zweryfikowany izolowany mostek Ollama ({ollamaStatus.endpoint} · uwierzytelnienie HMAC aktywne)</span>
          </>
        ) : ollamaStatus.bridgeAuthConfigured ? (
          <>
            <ShieldCheck size={15} aria-hidden="true" />
            <span>Skonfigurowano izolowany mostek Ollama ({ollamaStatus.endpoint}) — kliknij „Wykryj lokalne modele Ollama”, aby zweryfikować dowód HMAC</span>
          </>
        ) : (
          <>
            <ShieldAlert size={15} aria-hidden="true" />
            <span>Uwaga: adres {ollamaStatus.endpoint} nie ma skonfigurowanego uwierzytelnionego mostka izolacji. Uruchom przez <code>tools/ocr/run-mathnotes-isolated.sh</code>.</span>
          </>
        )}
      </div>
    )}

    <div className="ocr-toolbar">
      <button type="button" disabled={locked} onClick={() => {
        if (!dirty || window.confirm("Porzucić niewyeksportowaną korektę?")) onClose();
      }}><ArrowLeft size={16} aria-hidden="true" /> Powrót</button>
      <label className="ocr-file-choice" data-disabled={locked}>
        <ImagePlus size={16} aria-hidden="true" /> Importuj zdjęcie
        <input type="file" accept="image/png,image/jpeg,.png,.jpg,.jpeg" aria-label="Importuj zdjęcie" disabled={locked} onChange={selectFile} />
      </label>
      <button type="button" disabled={locked} onClick={() => load(fixtureFile())}>Wczytaj próbkę</button>
      {nativePort?.discoverOllama && (
        <button type="button" disabled={locked} onClick={discoverOllama}>
          <RefreshCw size={15} aria-hidden="true" /> Wykryj lokalne modele Ollama
        </button>
      )}
      {busy && <button type="button" className="ocr-cancel-btn" onClick={cancelActiveOperation}>
        <XCircle size={15} aria-hidden="true" /> Anuluj operację
      </button>}
      {image && isVerifiedLocalOllama && (
        <button type="button" disabled={locked} onClick={prepareOllamaManifest}>
          Przygotuj manifest OCR
        </button>
      )}
      {image && <button type="button" disabled={locked} onClick={transcribe}>
        {isVerifiedLocalOllama
          ? "Uruchom lokalny OCR (Ollama)"
          : requiresExplicitApproval
            ? "Wyślij do wybranego modelu"
            : "Pokaż transkrypcję testową"}
      </button>}
    </div>

    {busy && (
      <div className="ocr-progress-banner" aria-label="Postęp przetwarzania OCR">
        <span className="ocr-spinner" aria-hidden="true" />
        <span className="ocr-progress-label">{busyLabel || "Przetwarzanie…"}</span>
        <span className="ocr-elapsed" aria-label="Czas trwania bieżącej operacji">
          Czas trwania: <strong>{formatDurationMs(elapsedMs)}</strong>
        </span>
      </div>
    )}

    {image && <div className="ocr-prep-panel" aria-label="Przygotowanie obrazu, wybór modelu i wycena">
      <div className="ocr-prep-row">
        <label className="ocr-model-field">
          <span>Dostawca i model</span>
          <select
            aria-label="Dostawca i model OCR"
            value={modelKey(selectedModel)}
            disabled={locked}
            onChange={(event) => {
              setSelectedKey(event.target.value);
              setLocalManifest(undefined);
              setApprovedBinding(null);
            }}
          >
            {catalog.map((option) => (
              <option key={modelKey(option)} value={modelKey(option)}>{option.label}</option>
            ))}
          </select>
        </label>
        <div className="ocr-transform-controls">
          <button type="button" disabled={locked} onClick={() => rotate(270)}>
            <RotateCcw size={15} aria-hidden="true" /> Obróć −90°
          </button>
          <button type="button" disabled={locked} onClick={() => rotate(90)}>
            <RotateCw size={15} aria-hidden="true" /> Obróć +90°
          </button>
          {(image.rotation !== 0 || image.crop) && (
            <button type="button" disabled={locked} onClick={resetTransform}>Resetuj kadr</button>
          )}
        </div>
      </div>

      <div className="ocr-crop-row">
        <span className="ocr-crop-label"><Crop size={14} aria-hidden="true" /> Kadr (px):</span>
        <label>x <input type="number" min={0} value={cropDraft.x} disabled={locked} onChange={(e) => setCropDraft((d) => ({ ...d, x: e.target.value }))} /></label>
        <label>y <input type="number" min={0} value={cropDraft.y} disabled={locked} onChange={(e) => setCropDraft((d) => ({ ...d, y: e.target.value }))} /></label>
        <label>szer. <input type="number" min={1} value={cropDraft.width} disabled={locked} onChange={(e) => setCropDraft((d) => ({ ...d, width: e.target.value }))} /></label>
        <label>wys. <input type="number" min={1} value={cropDraft.height} disabled={locked} onChange={(e) => setCropDraft((d) => ({ ...d, height: e.target.value }))} /></label>
        <button type="button" disabled={locked} onClick={applyCrop}>Zastosuj kadr</button>
      </div>

      <div className="ocr-estimate-row">
        {estimate ? (
          <span>
            Szacunek przed wysyłką (orientacyjny, nie jest górną granicą tokenizacji): ~{estimate.inputTokens} tok. wejścia (w tym {estimate.imageUnits ?? 0} tok. obrazu) + maks. {estimate.outputCap} tok. wyjścia · koszt bazowy: <strong>{formatMicroUsd(estimate.costEstimateMicrousd, estimate.currency)}</strong> · rezerwacja (+20%): <strong>{formatMicroUsd(estimate.budgetDebitMicrousd, estimate.currency)}</strong>{estimate.priceVersion ? ` (cennik ${estimate.priceVersion})` : ""}
          </span>
        ) : (
          <span>Wybrany model nie obsługuje wejścia obrazowego — wycena i wysyłka są zablokowane.</span>
        )}
      </div>

      {isVerifiedLocalOllama && localManifest && (
        <div className="ocr-estimate-row" aria-label="Niezmienny manifest lokalnego OCR">
          <span>
            Manifest <code>{localManifest.manifestHash.slice(0, 12)}…</code> · model <strong>{localManifest.modelId}</strong> (digest <code>{localManifest.modelVersion.slice(0, 12)}…</code>) · obraz <code>{localManifest.imageSha256.slice(0, 12)}…</code> ({localManifest.width}×{localManifest.height}) · odbiorca <strong>{localManifest.recipientId}</strong> ({ollamaStatus?.isolatedVerified ? "zweryfikowany mostek izolowany" : "uwaga R12: loopback bez potwierdzenia mostka"}) · koszt: <strong>0,0000 USD</strong>
          </span>
        </div>
      )}

      {requiresExplicitApproval && (!isVerifiedLocalOllama || localManifest) && (
        <label className="ocr-approval-check">
          <input
            type="checkbox"
            checked={imageApproved}
            disabled={locked}
            onChange={(event) => setApprovedBinding(event.target.checked ? currentBinding : null)}
          />
          <span>
            {isVerifiedLocalOllama && localManifest
              ? <>Jawnie zatwierdzam manifest <code>{localManifest.manifestHash.slice(0, 12)}…</code> (obraz <code>{localManifest.imageSha256.slice(0, 12)}…</code>, model <strong>{localManifest.modelId}</strong> · digest <code>{localManifest.modelVersion.slice(0, 12)}…</code>) do lokalnego uruchomienia na <strong>{localManifest.recipientId}</strong>.</>
              : <>Jawnie zatwierdzam przekazanie dokładnie tego przygotowanego obrazu (<code>{image.source.sha256.slice(0, 12)}…</code>, {image.source.width}×{image.source.height}) do odbiorcy <strong>{selectedModel.recipientId}</strong> ({selectedModel.modelId}).</>}
          </span>
        </label>
      )}
    </div>}

    {(status || (!busy && lastDurationMs !== null)) && (
      <div className="ocr-feedback-row">
        {status && <p className={status.error ? "ocr-status-error" : "ocr-status-ok"} role={status.error ? "alert" : "status"}>{status.message}</p>}
        {!busy && lastDurationMs !== null && (
          <span className="ocr-duration-pill" aria-label="Czas ostatniej operacji">
            Czas operacji: <strong>{formatDurationMs(lastDurationMs)}</strong>
          </span>
        )}
      </div>
    )}

    {image && <div className="ocr-comparison">
      <section aria-labelledby="ocr-original-title">
        <h3 id="ocr-original-title">Oryginał (dokładny podgląd do wysłania)</h3>
        <OriginalImage image={image} proposal={proposal} />
      </section>
      <section aria-labelledby="ocr-draft-title">
        <div className="ocr-section-header">
          <h3 id="ocr-draft-title">Roboczy LaTeX i ręczna korekta</h3>
          <div className="ocr-draft-actions">
            {dirty && <span className="ocr-dirty-badge">Ręczna korekta</span>}
            {previousManualEdit !== null && (
              <button type="button" className="ocr-mini-btn" disabled={locked} onClick={restorePreviousManualEdit}>
                <Undo2 size={14} aria-hidden="true" /> Przywróć poprzednią korektę
              </button>
            )}
            {proposal && dirty && (
              <button type="button" className="ocr-mini-btn" disabled={locked} onClick={revertToRecognizedDraft}>
                Cofnij do surowego OCR
              </button>
            )}
            <button type="button" className="ocr-mini-btn" onClick={() => setShowLatexPreview((v) => !v)}>
              {showLatexPreview ? <><EyeOff size={14} aria-hidden="true" /> Ukryj podgląd LaTeX</> : <><Eye size={14} aria-hidden="true" /> Pokaż podgląd LaTeX</>}
            </button>
          </div>
        </div>
        {proposal && (
          <p>
            {proposal.origin.adapterId === "ollama-local-loopback" ? "Wynik lokalnego OCR (Ollama)" : "Wynik testowy"} · {proposal.origin.fixtureId} · {proposal.origin.adapterId === "ollama-local-loopback" ? "digest" : "korpus"} {proposal.origin.fixtureVersion}
            {proposal.origin.modelId ? ` · model ${proposal.origin.modelId}` : ""}
            {dirty ? " · zawiera ręczną korektę" : " · zgodny z rozpoznaniem"}
          </p>
        )}
        <textarea value={source} onChange={(event) => setSource(event.target.value)} aria-label="Roboczy LaTeX"
          spellCheck={false} readOnly={locked} maxLength={MAX_TRANSCRIPT_LENGTH} />
        {showLatexPreview && (
          <div className="ocr-latex-preview" aria-label="Podgląd wygenerowanego LaTeX">
            <NotePreview source={source} />
          </div>
        )}
        {proposal && (proposal.uncertainties.length > 0 || illegibleBlocks.length > 0) && <div className="ocr-uncertainty">
          <strong>Oznaczenia nieczytelności i niepewności</strong>
          <ul>
            {proposal.uncertainties.map(({ label }, index) => <li key={`u-${label}-${index}`}>{label}</li>)}
            {illegibleBlocks
              .filter((block) => !proposal.uncertainties.some((u) => u.label === block.content))
              .map((block, index) => <li key={`b-${index}`}>Nieczytelny blok: {block.content}</li>)}
          </ul>
        </div>}
        {onExport && <div className="ocr-toolbar">
          <button type="button" disabled={locked || !source.trim()} onClick={() => void exportTranscript()}>
            <FileOutput size={16} aria-hidden="true" /> Eksportuj .tex
          </button>
        </div>}
        {!onExport && <p>Eksport jest dostępny w aplikacji desktopowej.</p>}
      </section>
    </div>}
  </section>;
}
