import { useEffect, useMemo, useRef, useState, type ChangeEvent } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Columns2,
  Crop,
  Eye,
  EyeOff,
  FileOutput,
  Flag,
  History,
  ImagePlus,
  Info,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  SlidersHorizontal,
  Undo2,
  XCircle,
} from "lucide-react";
import sampleImage from "../../../tests/fixtures/ocr/v0.1.0/images/pl-03.png?inline";
import type {
  LocalOcrAdapter,
  CloudOcrBudget,
  OllamaOcrRunResult,
  NativeOcrPreparePort,
  OcrCostEstimate,
  OcrHistoryEntry,
  OcrModelOption,
  OcrPixelRect,
  OcrProposal,
  OcrRotation,
  OcrStrategy,
  OllamaBridgeStatus,
  OllamaOcrManifest,
} from "../../platform/contracts/ocr";
import {
  DEFAULT_OCR_OUTPUT_CAP,
  defaultOcrCatalog,
  estimateOcrCostLocally,
  fixtureOcr,
} from "../../platform/memory/ocr";
import { validateLatexDocument, type LatexDiagnostic } from "../editor/latexValidation";
import { NotePreview } from "../editor/NotePreview";
import { ImageViewport } from "./ImageViewport";
import {
  inspectLocalImage,
  prepareLocalTransform,
  renderPreparedBase64Preview,
  type InspectedLocalImage,
} from "./localImage";
import "./ocr.css";

const MAX_TRANSCRIPT_LENGTH = 256 * 1024;
const DEFAULT_LOCAL_OLLAMA_OUTPUT_CAP = 6144;
const LOCAL_OUTPUT_CAP_OPTIONS = [2048, 4096, 6144] as const;
const MAX_HISTORY_ENTRIES = 20;

const OCR_STRATEGY_OPTIONS: readonly { value: OcrStrategy; label: string; shortLabel: string; hint: string }[] = [
  {
    value: "full_page",
    label: "A · Cała strona (pojedynczy przebieg)",
    shortLabel: "A · Cała strona",
    hint: "Rozpoznaje cały przygotowany kadr w jednym przebiegu z zachowaniem globalnego kontekstu i kolejności.",
  },
  {
    value: "block_segmented",
    label: "B · Osobne bloki (kadr po kadrze)",
    shortLabel: "B · Osobne bloki",
    hint: "Użyj szybkich pasów (góra / środek / dół) lub kadrowania myszą; każdy kadr ma osobny manifest SHA-256 i zgodę.",
  },
  {
    value: "hybrid_refine",
    label: "C · Hybrydowa (cała strona + trudne fragmenty)",
    shortLabel: "C · Hybrydowa",
    hint: "Najpierw rozpoznaj całą stronę, a potem zaznacz myszą trudną macierz lub warunek do ponownego rozpoznania — wcześniejsza transkrypcja pozostaje w historii.",
  },
];

function strategyShortLabel(strategy: OcrStrategy): string {
  return OCR_STRATEGY_OPTIONS.find((item) => item.value === strategy)?.shortLabel ?? strategy;
}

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
  if (micro == null) return "nieznany (blokuje wysyłkę w limicie budżetu)";
  if (micro === 0) return "0,0000 USD";
  const dollars = micro / 1_000_000;
  return `${dollars.toFixed(6).replace(".", ",")} ${currency ?? "USD"}`;
}

function nextRotation(current: OcrRotation, delta: 90 | 270): OcrRotation {
  return ((current + delta) % 360) as OcrRotation;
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
  const [localOutputCap, setLocalOutputCap] = useState<number>(DEFAULT_LOCAL_OLLAMA_OUTPUT_CAP);
  const [cloudOutputCap, setCloudOutputCap] = useState(4096);
  const [cloudBudget, setCloudBudget] = useState<CloudOcrBudget>();
  const [credentialStatus, setCredentialStatus] = useState<string>("Sprawdzanie magazynu sekretów…");
  const [credentialBusy, setCredentialBusy] = useState(false);
  const [lastCloudResult, setLastCloudResult] = useState<OllamaOcrRunResult>();
  const keyRef = useRef<HTMLInputElement>(null);
  const credentialGeneration = useRef(0);
  const [strategy, setStrategy] = useState<OcrStrategy>("full_page");
  const [localManifest, setLocalManifest] = useState<OllamaOcrManifest>();
  const [manifestBusy, setManifestBusy] = useState(false);
  const [manifestError, setManifestError] = useState<string | null>(null);
  const [manifestGeneration, setManifestGeneration] = useState(0);
  const [proposal, setProposal] = useState<OcrProposal>();
  const [history, setHistory] = useState<readonly OcrHistoryEntry[]>([]);
  const [pendingRun, setPendingRun] = useState<OcrHistoryEntry | null>(null);
  const [compareLeftId, setCompareLeftId] = useState<string>("");
  const [compareRightId, setCompareRightId] = useState<string>("");
  const [highlightedUncertainty, setHighlightedUncertainty] = useState<number | null>(null);
  const [userUncertainties, setUserUncertainties] = useState<readonly string[]>([]);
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
  const [selectionPending, setSelectionPending] = useState(false);

  const active = useRef<AbortController | null>(null);
  const manualModelChoice = useRef(false);
  const activeLocalAttemptId = useRef<string | null>(null);
  const activeExport = useRef(false);
  const currentManifestRef = useRef<OllamaOcrManifest | undefined>(undefined);
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  const originalDraft = proposal?.latex ?? exported ?? "";
  const dirty = source !== originalDraft;
  const hasUnsavedResult = Boolean(source.trim() && source !== exported);
  const hasUnsavedWork = hasUnsavedResult || Boolean(pendingRun);
  const numericCropPending = Boolean(image && (
    cropDraft.x !== String(image.crop?.x ?? 0) || cropDraft.y !== String(image.crop?.y ?? 0)
    || cropDraft.width !== String(image.crop?.width ?? image.source.width)
    || cropDraft.height !== String(image.crop?.height ?? image.source.height)
  ));
  const cropPending = selectionPending || numericCropPending;

  const isVerifiedLocalOllama = Boolean(
    selectedModel.providerId === "ollama"
      && selectedModel.execution === "local"
      && selectedModel.supportsVision
      && selectedModel.modelVersion
      && selectedModel.liveEnabled
      && nativePort?.prepareOllamaManifest
      && nativePort?.runOllamaOcr,
  );

  const isCloud = selectedModel.execution === "remote" && selectedModel.liveEnabled
    && Boolean(nativePort?.prepareCloudManifest && nativePort.runCloudOcr);
  const usesManifest = isVerifiedLocalOllama || isCloud;
  const outputCap = isCloud ? Math.min(cloudOutputCap, selectedModel.outputLimit ?? 4096) : localOutputCap;
  const cancelNative = nativePort?.cancelOcr ?? nativePort?.cancelOllamaOcr;
  const cloudScope = { providerId: selectedModel.providerId, recipientId: selectedModel.recipientId };

  useEffect(() => {
    if (!isCloud || !nativePort) return;
    let cancelled = false;
    const generation = ++credentialGeneration.current;
    setCredentialStatus("Sprawdzanie magazynu sekretów…");
    setLastCloudResult(undefined);
    setCloudBudget(undefined);
    void nativePort.credentialStatus?.(cloudScope).then((value) => {
      if (!cancelled && generation === credentialGeneration.current) setCredentialStatus(value.status === "configured" ? "configured" : "missing");
    }).catch((error) => {
      if (!cancelled && generation === credentialGeneration.current) setCredentialStatus(displayError(error, "Magazyn sekretów niedostępny."));
    });
    void nativePort.cloudBudget?.().then((value) => {
      if (!cancelled) setCloudBudget(value);
    }).catch(() => {});
    return () => { cancelled = true; };
  }, [isCloud, selectedModel.providerId, selectedModel.recipientId, nativePort]);

  async function updateCredential(remove: boolean) {
    if (!nativePort || credentialBusy || !isCloud) return;
    setCredentialBusy(true);
    ++credentialGeneration.current;
    invalidatePendingManifest();
    try {
      if (remove) {
        await nativePort.removeCredential?.(cloudScope);
      } else {
        const apiKey = keyRef.current?.value ?? "";
        if (keyRef.current) keyRef.current.value = "";
        if (!apiKey) return;
        await nativePort.setCredential?.({ ...cloudScope, apiKey });
      }
      const result = await nativePort.credentialStatus?.(cloudScope);
      setCredentialStatus(result?.status ?? "missing");
    } catch (error) {
      setCredentialStatus(displayError(error, "Magazyn sekretów niedostępny."));
    } finally {
      setCredentialBusy(false);
      setLastCloudResult(undefined);
      setManifestGeneration((value) => value + 1);
    }
  }

  const manifestMatchesCurrent = Boolean(
    localManifest
      && image
      && usesManifest
      && selectedModel.modelVersion
      && localManifest.imageSha256 === image.source.sha256
      && localManifest.width === image.source.width
      && localManifest.height === image.source.height
      && localManifest.mediaType === image.source.mediaType
      && localManifest.providerId === selectedModel.providerId
      && localManifest.recipientId === selectedModel.recipientId
      && localManifest.modelId === selectedModel.modelId
      && localManifest.modelVersion === selectedModel.modelVersion
      && localManifest.outputCap === outputCap,
  );

  const currentBinding = usesManifest
    ? (manifestMatchesCurrent && localManifest ? `manifest::${localManifest.manifestHash}` : null)
    : (image ? `${image.source.sha256}::${modelKey(selectedModel)}` : null);
  const imageApproved = Boolean(!cropPending && currentBinding && approvedBinding === currentBinding);

  const validation = useMemo(() => validateLatexDocument(source), [source]);

  function invalidatePendingManifest(existing?: OllamaOcrManifest) {
    const target = existing ?? currentManifestRef.current;
    currentManifestRef.current = undefined;
    setLocalManifest(undefined);
    setApprovedBinding(null);
    setManifestError(null);
    if (target && target.attemptId !== activeLocalAttemptId.current && cancelNative) {
      void cancelNative(target.attemptId).catch(() => {});
    }
  }

  function refreshOllamaStatus() {
    if (!nativePort?.ollamaStatus) return;
    void nativePort.ollamaStatus().then((info) => setOllamaStatus(info)).catch(() => {});
  }

  function mergeDiscoveredOllama(discovered: readonly OcrModelOption[], select = true) {
    if (discovered.length === 0) return undefined;
    setCatalog((prev) => {
      const withoutOldOllama = prev.filter((item) => item.providerId !== "ollama");
      return [...withoutOldOllama, ...discovered];
    });
    const preferredVision = discovered.find((m) => m.supportsVision && m.liveEnabled && m.modelId.toLowerCase().includes("instruct"))
      ?? discovered.find((m) => m.supportsVision && m.liveEnabled);
    if (preferredVision && select) {
      setSelectedKey(modelKey(preferredVision));
      invalidatePendingManifest();
    }
    return preferredVision;
  }

  // Load authoritative native Rust model catalog, isolated Ollama bridge status,
  // and auto-discover verified local Ollama models when an isolated bridge is configured.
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
        if (cancelled) return;
        setOllamaStatus(info);
        if (info.bridgeAuthConfigured && !info.configError && nativePort.discoverOllama) {
          void nativePort.discoverOllama().then((discovered) => {
            if (cancelled) return;
            refreshOllamaStatus();
            mergeDiscoveredOllama(discovered, !manualModelChoice.current && !active.current);
          }).catch(() => {});
        }
      }).catch(() => {});
    }
    return () => { cancelled = true; };
  }, [fallbackCatalog, nativePort]);

  // Automatic immutable manifest sealing whenever photo, model, or parameters change.
  // Any change immediately invalidates the prior manifest (on both frontend and Rust backend)
  // and resets user consent so conscious opt-in is always required for the exact current manifest.
  const manifestParamsKey = usesManifest && image && selectedModel.modelVersion
    ? JSON.stringify([
        image.source.sha256,
        image.source.width,
        image.source.height,
        image.source.mediaType,
        image.rotation,
        image.crop ?? null,
        selectedModel.providerId,
        selectedModel.recipientId,
        selectedModel.modelId,
        selectedModel.modelVersion,
        outputCap,
        manifestGeneration,
      ])
    : null;

  useEffect(() => {
    invalidatePendingManifest();
    if (!manifestParamsKey || !image || image.source.mediaType === "image/webp" || !usesManifest || !nativePort || !selectedModel.modelVersion) {
      setManifestBusy(false);
      return;
    }
    let cancelled = false;
    setManifestBusy(true);
    setManifestError(null);
    const input = {
      modelId: selectedModel.modelId,
      mediaType: image.source.mediaType,
      width: image.source.width,
      height: image.source.height,
      preparedBase64: image.preparedBase64,
      outputCap,
    };
    const prepare = isCloud
      ? nativePort.prepareCloudManifest!({ ...input, ...cloudScope })
      : nativePort.prepareOllamaManifest!({ ...input, modelVersion: selectedModel.modelVersion });
    void prepare.then((manifest) => {
      if (cancelled) {
        if (cancelNative) {
          void cancelNative(manifest.attemptId).catch(() => {});
        }
        return;
      }
      currentManifestRef.current = manifest;
      setLocalManifest(manifest);
      setApprovedBinding(null);
      setManifestBusy(false);
    }).catch((error) => {
      if (cancelled) return;
      setManifestBusy(false);
      setManifestError(displayError(error, "Nie udało się automatycznie przygotować manifestu OCR."));
    });
    return () => {
      cancelled = true;
    };
  }, [manifestParamsKey]);

  function abortAllOcrWork() {
    const running = activeLocalAttemptId.current;
    if (running && cancelNative) {
      activeLocalAttemptId.current = null;
      void cancelNative(running).catch(() => {});
    }
    active.current?.abort();
    invalidatePendingManifest();
  }

  // Cleanup any running OCR operation or pending manifest on unmount so no orphan OCR process remains.
  useEffect(() => () => {
    active.current?.abort();
    const running = activeLocalAttemptId.current;
    if (running && cancelNative) {
      activeLocalAttemptId.current = null;
      void cancelNative(running).catch(() => {});
    }
    const pending = currentManifestRef.current;
    if (pending && pending.attemptId !== running && cancelNative) {
      currentManifestRef.current = undefined;
      void cancelNative(pending.attemptId).catch(() => {});
    }
  }, [nativePort]);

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
    if (usesManifest || !nativePort || !image || image.source.mediaType === "image/webp" || !selectedModel.supportsVision) {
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
      outputCap: usesManifest ? outputCap : DEFAULT_OCR_OUTPUT_CAP,
    }).then((result) => {
      if (!cancelled) setNativeEstimate(result);
    }).catch(() => {
      if (!cancelled) setNativeEstimate(undefined);
    });
    return () => { cancelled = true; };
  }, [image, outputCap, nativePort, selectedModel, usesManifest]);

  const estimate = useMemo(() => {
    if (!image || !selectedModel.supportsVision) return undefined;
    if (usesManifest) {
      if (!manifestMatchesCurrent || !localManifest) return undefined;
      return {
        inputTokens: localManifest.inputTokensEstimate,
        outputCap: localManifest.outputCap,
        imageUnits: localManifest.imageUnitsEstimate,
        costEstimateMicrousd: localManifest.costEstimateMicrousd,
        budgetDebitMicrousd: localManifest.reservedMicrousd,
        currency: "USD",
        priceVersion: localManifest.priceVersion,
      };
    }
    if (nativeEstimate) return nativeEstimate;
    if (nativePort && selectedModel.execution === "remote") return undefined;
    const fn = adapter.estimate ?? estimateOcrCostLocally;
    return fn(image.source, selectedModel, DEFAULT_OCR_OUTPUT_CAP);
  }, [adapter, image, nativeEstimate, selectedModel, nativePort, usesManifest, manifestMatchesCurrent, localManifest]);

  const closeGuardRef = useRef<() => boolean>(() => true);
  closeGuardRef.current = () => {
    if (activeExport.current) return false;
    const running = Boolean(active.current || activeLocalAttemptId.current);
    if (running) {
      const message = hasUnsavedWork
        ? "Trwa przetwarzanie OCR i masz niezapisany wynik transkrypcji. Przerwać operację i zamknąć okno?"
        : "Trwa przetwarzanie OCR. Przerwać operację i zamknąć okno?";
      if (!window.confirm(message)) return false;
      abortAllOcrWork();
      return true;
    }
    if (hasUnsavedWork) {
      if (!window.confirm("Masz niezapisany wynik transkrypcji. Zamknąć okno i porzucić zmiany?")) return false;
    }
    invalidatePendingManifest();
    return true;
  };

  function requestClose() {
    if (closeGuardRef.current()) onClose();
  }

  useEffect(() => {
    registerCloseGuard?.(() => closeGuardRef.current(), hasUnsavedWork || busy);
    return () => registerCloseGuard?.(null, false);
  }, [busy, hasUnsavedWork, registerCloseGuard]);

  useEffect(() => {
    if (registerCloseGuard) return;
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape" && !event.defaultPrevented) {
        event.preventDefault();
        requestClose();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [registerCloseGuard]);

  function syncCropDraft(next: InspectedLocalImage) {
    setSelectionPending(false);
    setCropDraft({
      x: String(next.crop?.x ?? 0),
      y: String(next.crop?.y ?? 0),
      width: String(next.crop?.width ?? next.source.width),
      height: String(next.crop?.height ?? next.source.height),
    });
  }

  function cancelActiveOperation() {
    setBusyLabel("Anulowanie operacji…");
    setStatus({ message: "Anulowanie…" });
    const running = activeLocalAttemptId.current;
    const controller = active.current;
    if (running && cancelNative) {
      void cancelNative(running).then((cancelled) => {
        if (cancelled) controller?.abort();
      }).catch(() => {
        setStatus({ message: "Nie potwierdzono anulowania OCR. Spróbuj ponownie.", error: true });
      });
    } else {
      controller?.abort();
    }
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
    // R13: Every PNG, WebP and JPEG unconditionally passes through native Rust decoding,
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
    if (hasUnsavedWork && !window.confirm("Masz niezapisany wynik transkrypcji. Zastąpić zdjęcie i porzucić niezapisane dane?")) return;
    void run("Wczytywanie i oczyszczanie zdjęcia…", async (signal) => {
      const inspected = await inspectLocalImage(file, signal);
      return prepareWithNativeOrLocal(inspected, 0, undefined, signal);
    }, (opened) => {
      invalidatePendingManifest();
      setManifestGeneration((g) => g + 1);
      setImage(opened);
      syncCropDraft(opened);
      setProposal(undefined);
      setHistory([]);
      setPendingRun(null);
      setCompareLeftId("");
      setCompareRightId("");
      setHighlightedUncertainty(null);
      setUserUncertainties([]);
      setSource("");
      setPreviousManualEdit(null);
      setExported(undefined);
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
      const preferredVision = mergeDiscoveredOllama(discovered);
      setStatus({
        message: preferredVision
          ? `Wykryto ${discovered.length} lokalnych modeli Ollama (wybrano ${preferredVision.modelId}).`
          : `Wykryto ${discovered.length} lokalnych modeli Ollama (wyłącznie loopback).`,
      });
    });
  }

  function applyTransform(rotation: OcrRotation, crop: OcrPixelRect | undefined, label: string) {
    if (!image) return;
    setApprovedBinding(null);
    void run(
      "Przygotowywanie kadru bez metadanych…",
      (signal) => prepareWithNativeOrLocal(image, rotation, crop, signal),
      (prepared) => {
        invalidatePendingManifest();
        setManifestGeneration((g) => g + 1);
        setImage(prepared);
        syncCropDraft(prepared);
        setProposal(undefined);
        setStatus({ message: label });
      },
    );
  }

  function rotate(delta: 90 | 270) {
    if (!image) return;
    const next = nextRotation(image.rotation, delta);
    applyTransform(next, undefined, `Obrócono obraz (${next}°) i usunięto metadane. Poprzedni manifest został unieważniony.`);
  }

  function applyViewportCrop(relativeRect: OcrPixelRect, intent: "crop" | "retranscribe" = "crop") {
    if (!image) return;
    // Compose relative to any existing crop on the rotated image so consecutive crops stay exact.
    const composed: OcrPixelRect = {
      x: (image.crop?.x ?? 0) + relativeRect.x,
      y: (image.crop?.y ?? 0) + relativeRect.y,
      width: relativeRect.width,
      height: relativeRect.height,
    };
    if (intent === "retranscribe") {
      setStrategy("hybrid_refine");
    }
    applyTransform(
      image.rotation,
      composed,
      intent === "retranscribe"
        ? `Przygotowano zaznaczony fragment (${composed.width} × ${composed.height} px) do ponownego OCR i unieważniono poprzedni manifest. Wcześniejsze transkrypcje pozostają w historii.`
        : `Zastosowano kadr (${composed.width} × ${composed.height} px) i unieważniono poprzedni manifest.`,
    );
  }

  function applyBandCrop(bandIndex: 0 | 1 | 2) {
    if (!image) return;
    // Compute band relative to the uncropped (rotated) dimensions with 4% vertical overlap
    const fullW = image.rotation === 90 || image.rotation === 270
      ? image.originalSource.height
      : image.originalSource.width;
    const fullH = image.rotation === 90 || image.rotation === 270
      ? image.originalSource.width
      : image.originalSource.height;
    const bandH = Math.max(1, Math.round(fullH / 3));
    const overlap = Math.max(12, Math.round(fullH * 0.04));
    const y0 = bandIndex === 0 ? 0 : Math.max(0, bandIndex * bandH - overlap);
    const y1 = bandIndex === 2 ? fullH : Math.min(fullH, (bandIndex + 1) * bandH + overlap);
    const label = bandIndex === 0 ? "górny blok" : bandIndex === 1 ? "środkowy blok" : "dolny blok";
    applyTransform(
      image.rotation,
      { x: 0, y: y0, width: fullW, height: Math.max(1, y1 - y0) },
      `Przygotowano ${label} (${fullW} × ${Math.max(1, y1 - y0)} px) i unieważniono poprzedni manifest.`,
    );
  }

  function recordCompletedTranscription(
    nextProposal: OcrProposal,
    durationMs: number,
    activeImage: InspectedLocalImage,
    successMessage: string,
  ) {
    const entry: OcrHistoryEntry = {
      id: `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
      createdAt: new Date().toLocaleTimeString("pl-PL", { hour: "2-digit", minute: "2-digit", second: "2-digit" }),
      strategy,
      strategyLabel: activeImage.crop
        ? `${strategyShortLabel(strategy)} (fragment ${activeImage.crop.width}×${activeImage.crop.height})`
        : strategyShortLabel(strategy),
      modelId: nextProposal.origin.modelId ?? nextProposal.origin.fixtureId,
      modelVersion: nextProposal.origin.modelVersion,
      imageSha256: activeImage.source.sha256,
      width: activeImage.source.width,
      height: activeImage.source.height,
      rotation: activeImage.rotation,
      crop: activeImage.crop,
      durationMs,
      latex: nextProposal.latex,
      rawLatex: nextProposal.rawLatex ?? nextProposal.latex,
      normalizationNotes: nextProposal.normalizationNotes ?? [],
      uncertaintyCount: nextProposal.uncertainties.length,
      illegibleCount: (nextProposal.blocks ?? []).filter((b) => b.kind === "illegible").length,
      proposal: nextProposal,
    };

    setHistory((prev) => {
      const updated = [entry, ...prev].slice(0, MAX_HISTORY_ENTRIES);
      setCompareLeftId(entry.id);
      if (prev.length > 0) setCompareRightId(prev[0].id);
      return updated;
    });
    setHighlightedUncertainty(null);

    // NEVER automatically overwrite unexported OCR results or user manual edits!
    if (hasUnsavedResult) {
      setPendingRun(entry);
      setStatus({
        message: dirty
          ? `${successMessage} Zapisano wynik w historii bez nadpisywania Twoich ręcznych poprawek.`
          : `${successMessage} Zapisano wynik w historii bez nadpisywania niezapisanego wyniku transkrypcji w edytorze.`,
      });
      return;
    }

    setPendingRun(null);
    setProposal(nextProposal);
    setSource(nextProposal.latex);
    setExported(undefined);
    setStatus({ message: successMessage });
  }

  function applyHistoryEntry(entry: OcrHistoryEntry, mode: "replace" | "append") {
    if (mode === "append") {
      const separator = source.trim().length > 0 ? "\n\n" : "";
      const next = `${source}${separator}% --- ${entry.strategyLabel} (${entry.createdAt}) ---\n${entry.latex}`;
      if (next.length > MAX_TRANSCRIPT_LENGTH) {
        setStatus({ message: "Dołączenie przekroczyłoby limit długości transkrypcji. Zachowano obie treści.", error: true });
        return;
      }
      if (source.trim()) setPreviousManualEdit(source);
      setSource(next);
      setProposal(entry.proposal);
      setPendingRun(null);
      setStatus({ message: `Dołączono transkrypcję (${entry.strategyLabel}) na końcu edytora.` });
      return;
    }
    if (hasUnsavedResult && !window.confirm("Zastąpić niewyeksportowaną treść edytora wybraną transkrypcją?")) return;
    if (source.trim()) {
      setPreviousManualEdit(source);
    }
    setProposal(entry.proposal);
    setSource(entry.latex);
    setExported(undefined);
    setPendingRun(null);
    setStatus({ message: `Wczytano transkrypcję z historii (${entry.strategyLabel} · ${entry.createdAt}).` });
  }

  function markSelectedFragmentUncertain() {
    const el = textareaRef.current;
    const start = el ? el.selectionStart : source.length;
    const end = el ? el.selectionEnd : source.length;
    const selected = source.slice(start, end).trim();
    const snippet = selected ? selected.replace(/\s+/g, " ").slice(0, 60) : "niepewny fragment";
    const marker = selected
      ? `\n% [niepewny fragment: do weryfikacji, znaki ${start + 1}–${end}]\n`
      : `\n% [niepewny fragment: do weryfikacji, pozycja ${start + 1}]\n`;
    const next = source + marker;
    if (next.length > MAX_TRANSCRIPT_LENGTH) {
      setStatus({ message: "Oznaczenie przekroczyłoby limit długości transkrypcji. Zachowano treść.", error: true });
      return;
    }
    setSource(next);
    setUserUncertainties((prev) => [`Oznaczono w edytorze: ${snippet}`, ...prev.slice(0, 19)]);
    setStatus({ message: "Oznaczono niepewny fragment w roboczym LaTeX." });
  }

  function applyNumericCrop() {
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

  function retryManifestPreparation() {
    invalidatePendingManifest();
    setManifestGeneration((g) => g + 1);
  }

  function transcribe() {
    if (!image || active.current || activeExport.current || credentialBusy) return;
    if (cropPending) {
      setStatus({ message: "Zastosuj lub anuluj niezastosowany kadr przed rozpoznawaniem OCR.", error: true });
      return;
    }
    if (!selectedModel.supportsVision) {
      setStatus({
        message: "Wybrany model nie obsługuje wejścia obrazowego. Wybierz model wizyjny.",
        error: true,
      });
      return;
    }
    if (usesManifest && nativePort) {
      if (manifestBusy) {
        setStatus({ message: "Trwa przygotowywanie niezmiennego manifestu OCR — poczekaj chwilę." });
        return;
      }
      if (!localManifest || !manifestMatchesCurrent) {
        setStatus({
          message: "Manifest OCR został unieważniony po zmianie parametrów. Poczekaj na przygotowanie nowego manifestu i zatwierdź go ponownie.",
          error: true,
        });
        return;
      }
      if (!imageApproved) {
        setStatus({
          message: "Zaznacz ręczne zatwierdzenie dokładnie tego manifestu OCR przed uruchomieniem wybranego modelu OCR.",
          error: true,
        });
        return;
      }
      if (isCloud && (credentialStatus !== "configured" || !cloudBudget
        || localManifest.reservedMicrousd == null
        || localManifest.reservedMicrousd > cloudBudget.remainingMicrousd
        || localManifest.reservedMicrousd > cloudBudget.requestBudgetMicrousd
        || cloudBudget.requestBudgetMicrousd === 0)) {
        setStatus({ message: "Skonfiguruj klucz API i dodatni limit kosztu w ramach budżetu sesji.", error: true });
        return;
      }
      const manifestToRun = localManifest;
      activeLocalAttemptId.current = manifestToRun.attemptId;
      currentManifestRef.current = undefined;
      void run(
        `Rozpoznawanie OCR (${manifestToRun.providerId} · ${manifestToRun.modelId})…`,
        async () => {
          try {
            const dispatch = isCloud ? nativePort.runCloudOcr! : nativePort.runOllamaOcr!;
            const result = await dispatch({
              attemptId: manifestToRun.attemptId,
              manifestHash: manifestToRun.manifestHash,
              confirmedByUser: true,
            });
            if (isCloud) setLastCloudResult(result);
            return result;
          } finally {
            activeLocalAttemptId.current = null;
            setLocalManifest(undefined);
            setApprovedBinding(null);
            setManifestGeneration((g) => g + 1);
            if (isCloud) void nativePort.cloudBudget?.().then(setCloudBudget).catch(() => setCloudBudget(undefined));
          }
        },
        (result, wallMs) => {
          const effectiveMs = result.durationMs ?? wallMs;
          setLastDurationMs(effectiveMs);
          if (result.status === "cancelled") {
            setStatus({ message: "Anulowano." });
            return;
          }
          if (result.status !== "complete" || !result.latex || !result.origin) {
            const detail = result.failureMessage ?? fallbackFailureMessage(result.status, result.failure);
            setStatus({
              message: hasUnsavedResult ? `${detail} Zachowano niezapisaną treść edytora.` : detail,
              error: true,
            });
            return;
          }
          if (result.attemptId !== manifestToRun.attemptId
            || result.origin.imageSha256 !== image.source.sha256
            || result.origin.providerId !== manifestToRun.providerId
            || result.origin.recipientId !== manifestToRun.recipientId
            || result.origin.modelId !== manifestToRun.modelId
            || result.origin.modelVersion !== manifestToRun.modelVersion
            || result.origin.policyVersion !== manifestToRun.policyVersion
            || result.origin.schemaVersion !== manifestToRun.schemaVersion
            || result.latex.length > MAX_TRANSCRIPT_LENGTH) {
            throw new Error("Nieprawidłowa odpowiedź lokalnego adaptera Ollama.");
          }
          const nextProposal: OcrProposal = {
            latex: result.latex,
            rawLatex: result.rawLatex ?? result.latex,
            rawModelResponse: result.rawModelResponse ?? undefined,
            normalizationNotes: result.normalizationNotes ?? [],
            blocks: result.blocks,
            uncertainties: result.uncertainties,
            origin: {
              adapterId: isCloud ? "cloud-ocr" : "ollama-local-loopback",
              providerId: result.origin.providerId,
              modelId: result.origin.modelId,
              modelVersion: result.origin.modelVersion,
              sourceSha256: result.origin.imageSha256,
              fixtureId: `${result.origin.providerId}:${result.origin.modelId}`,
              fixtureVersion: result.origin.modelVersion.slice(0, 12),
            },
          };
          recordCompletedTranscription(
            nextProposal,
            effectiveMs,
            image,
            `Zakończono ${isCloud ? "chmurowe" : "lokalne"} rozpoznawanie OCR (${result.origin.modelId} · ${strategyShortLabel(strategy)} · czas ${formatDurationMs(effectiveMs)}). Zweryfikuj i popraw LaTeX przed eksportem.`,
          );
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
    void run("Sprawdzanie próbki…", (signal) => adapter.transcribe(image.source, signal), (result, durationMs) => {
      if (!result) {
        setStatus({ message: "Dla tego zdjęcia dostępna jest ręczna transkrypcja." });
        return;
      }
      if (result.origin.sourceSha256 !== image.source.sha256 || result.latex.length > MAX_TRANSCRIPT_LENGTH) {
        throw new Error("Nieprawidłowa odpowiedź adaptera testowego.");
      }
      recordCompletedTranscription(
        { ...result, rawLatex: result.rawLatex ?? result.latex },
        durationMs,
        image,
        "Wczytano deterministyczną transkrypcję testową.",
      );
    });
  }

  function restorePreviousManualEdit() {
    if (previousManualEdit === null) return;
    if (hasUnsavedResult && !window.confirm("Przywrócić poprzednią korektę? Bieżąca treść pozostanie dostępna do przywrócenia.")) return;
    setSource(previousManualEdit);
    setPreviousManualEdit(source || null);
    setStatus({ message: "Przywrócono poprzednią ręczną korektę." });
  }

  function revertToRecognizedDraft() {
    if (!proposal) return;
    if (dirty && !window.confirm("Cofnąć ręczne poprawki do wyniku OCR?")) return;
    if (source.trim()) setPreviousManualEdit(source);
    setSource(proposal.latex);
    setStatus({ message: "Przywrócono wynik rozpoznania OCR." });
  }

  function loadRawModelOutput() {
    if (!proposal?.rawLatex) return;
    if (hasUnsavedResult && !window.confirm("Zastąpić treść edytora surową (nieznormalizowaną) odpowiedzią modelu?")) return;
    if (source.trim()) setPreviousManualEdit(source);
    setSource(proposal.rawLatex);
    setStatus({ message: "Wczytano surową odpowiedź modelu bez normalizacji składniowej." });
  }

  function jumpToDiagnostic(diag: LatexDiagnostic) {
    const el = textareaRef.current;
    if (!el) return;
    el.focus();
    const selStart = Math.max(0, Math.min(diag.start, source.length));
    const selEnd = Math.max(selStart, Math.min(diag.end, source.length));
    el.setSelectionRange(selStart, Math.min(selStart + 40, selEnd));
  }

  async function exportTranscript() {
    if (!onExport || !image || !source.trim() || active.current || activeExport.current) return;
    activeExport.current = true;
    setExporting(true);
    setStatus({ message: "Wybierz miejsce zapisu…" });
    const name = image.name.replace(/\.(png|jpe?g|webp)$/i, "");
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

  const locked = busy || exporting || credentialBusy;
  const illegibleBlocks = proposal?.blocks?.filter((b) => b.kind === "illegible") ?? [];
  const requiresExplicitApproval = selectedModel.execution === "remote" || !selectedModel.liveEnabled || isVerifiedLocalOllama;
  const hasNormalizationNotes = Boolean(proposal?.normalizationNotes && proposal.normalizationNotes.length > 0);
  const hasRawDiff = Boolean(proposal?.rawLatex && proposal.rawLatex !== proposal.latex);
  const activeStrategyInfo = OCR_STRATEGY_OPTIONS.find((item) => item.value === strategy) ?? OCR_STRATEGY_OPTIONS[0];
  const compareLeft = history.find((item) => item.id === compareLeftId) ?? history[0];
  const compareRight = history.find((item) => item.id === compareRightId) ?? history[1];

  return <section className="ocr-workspace" aria-label="Przygotowanie i transkrypcja OCR zdjęcia">
    {ollamaStatus && selectedModel.execution !== "remote" && (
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
            <span>Zweryfikowany izolowany mostek Ollama ({ollamaStatus.endpoint} · HMAC aktywny)</span>
          </>
        ) : ollamaStatus.bridgeAuthConfigured ? (
          <>
            <ShieldCheck size={15} aria-hidden="true" />
            <span>Skonfigurowano izolowany mostek Ollama ({ollamaStatus.endpoint})</span>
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
      <label className="ocr-file-choice" data-disabled={locked}>
        <ImagePlus size={16} aria-hidden="true" /> Importuj zdjęcie
        <input type="file" accept="image/png,image/jpeg,image/webp,.webp,.png,.jpg,.jpeg" aria-label="Importuj zdjęcie" disabled={locked} onChange={selectFile} />
      </label>
      <button type="button" disabled={locked} onClick={() => load(fixtureFile())}>Wczytaj próbkę</button>
      {nativePort?.discoverOllama && !ollamaStatus?.isolatedVerified && (
        <button type="button" disabled={locked} onClick={discoverOllama}>
          <RefreshCw size={15} aria-hidden="true" /> Wykryj lokalne modele Ollama
        </button>
      )}
      {busy && <button type="button" className="ocr-cancel-btn" onClick={cancelActiveOperation}>
        <XCircle size={15} aria-hidden="true" /> Anuluj operację
      </button>}
      {image && (
        <button
          type="button"
          className="ocr-btn-primary"
          disabled={locked || (usesManifest && manifestBusy)}
          onClick={transcribe}
        >
          {isVerifiedLocalOllama
            ? "Uruchom lokalny OCR (Ollama)"
            : requiresExplicitApproval
              ? "Wyślij do wybranego modelu"
              : "Pokaż transkrypcję testową"}
        </button>
      )}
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

    {image && <div className="ocr-prep-panel" aria-label="Wybór modelu i zgoda przed uruchomieniem OCR">
      <div className="ocr-prep-row">
        <label className="ocr-model-field">
          <span>Model OCR</span>
          <select
            aria-label="Dostawca i model OCR"
            value={modelKey(selectedModel)}
            disabled={locked}
            onChange={(event) => {
              manualModelChoice.current = true;
              setSelectedKey(event.target.value);
              invalidatePendingManifest();
            }}
          >
            {[...new Set(catalog.map((option) => option.providerId))].map((provider) => (
              <optgroup key={provider} label={provider}>
                {catalog.filter((option) => option.providerId === provider).map((option) => (
                  <option key={modelKey(option)} value={modelKey(option)}>{option.label}</option>
                ))}
              </optgroup>
            ))}
          </select>
        </label>
        <label className="ocr-strategy-field">
          <span>Strategia OCR</span>
          <select
            aria-label="Strategia rozpoznawania OCR"
            value={strategy}
            disabled={locked}
            onChange={(event) => setStrategy(event.target.value as OcrStrategy)}
          >
            {OCR_STRATEGY_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>{opt.label}</option>
            ))}
          </select>
        </label>
        {!selectedModel.supportsVision && (
          <p className="ocr-inline-warning">Wybrany model nie obsługuje wejścia obrazowego.</p>
        )}
      </div>

      {strategy !== "full_page" && (
        <div className="ocr-strategy-bar" aria-label="Narzędzia wybranej strategii OCR">
          <span className="ocr-strategy-hint">{activeStrategyInfo.hint}</span>
          {strategy === "block_segmented" && (
            <div className="ocr-band-presets">
              <button type="button" className="ocr-mini-btn" disabled={locked} onClick={() => applyBandCrop(0)}>
                Górny blok (1/3)
              </button>
              <button type="button" className="ocr-mini-btn" disabled={locked} onClick={() => applyBandCrop(1)}>
                Środkowy blok (2/3)
              </button>
              <button type="button" className="ocr-mini-btn" disabled={locked} onClick={() => applyBandCrop(2)}>
                Dolny blok (3/3)
              </button>
            </div>
          )}
        </div>
      )}

      {usesManifest && manifestBusy && (
        <p className="ocr-manifest-pending" role="status">
          Automatyczne przygotowywanie niezmiennego manifestu OCR dla bieżącego kadru i modelu…
        </p>
      )}

      {usesManifest && manifestError && (
        <div className="ocr-status-error" role="alert">
          <span>{manifestError}</span>{" "}
          <button type="button" className="ocr-mini-btn" disabled={locked} onClick={retryManifestPreparation}>
            Ponów przygotowanie manifestu
          </button>
        </div>
      )}

      {isCloud && (
        <div className="ocr-advanced-body" aria-label="Konfiguracja API OCR">
          <p>Chmura · {selectedModel.recipientId} · {selectedModel.structuredOutput ? "JSON Schema" : "walidacja odpowiedzi"} · klucz: {credentialStatus === "configured" ? "zapisany w systemie" : credentialStatus === "missing" ? "brak" : credentialStatus}.
            {" "}Połączenie: {lastCloudResult?.status === "complete" ? "ostatnia próba zakończona" : lastCloudResult ? "ostatnia próba " + lastCloudResult.status : "jeszcze niesprawdzone"}.</p>
          <div className="ocr-advanced-row">
            <label>Klucz API <input key={selectedModel.providerId} ref={keyRef} type="password" autoComplete="off" disabled={locked} /></label>
            <button type="button" disabled={locked} onClick={() => void updateCredential(false)}>Zapisz klucz</button>
            <button type="button" disabled={locked || credentialStatus !== "configured"} onClick={() => void updateCredential(true)}>Usuń klucz</button>
          </div>
          <p>Klucz wymaga odrębnego konta API. Budżet sesji {formatMicroUsd(cloudBudget?.sessionBudgetMicrousd)} · pozostało {formatMicroUsd(cloudBudget?.remainingMicrousd)} · limit żądania {formatMicroUsd(cloudBudget?.requestBudgetMicrousd)}.
            {cloudBudget?.requestBudgetMicrousd === 0 && " Ustaw limity przy uruchomieniu aplikacji (README)."}
          </p>
          {lastCloudResult?.status !== "complete" && lastCloudResult?.rawModelResponse && (
            <details><summary>Niekompletna odpowiedź API do diagnostyki</summary><pre className="ocr-raw-json">{lastCloudResult.rawModelResponse}</pre></details>
          )}
          {lastCloudResult && <p role="status">Ostatnia próba: {formatMicroUsd(lastCloudResult.actualCostMicrousd)} ({lastCloudResult.costKind === "confirmed" ? "wyliczenie z raportu tokenów i cennika" : "rozliczenie ostrożne, koszt niepotwierdzony"}) · tokeny wejścia {lastCloudResult.usage?.inputTokens ?? "?"}, wyjścia {lastCloudResult.usage?.outputTokens ?? "?"}.</p>}
        </div>
      )}
      {requiresExplicitApproval && (!usesManifest || manifestMatchesCurrent) && (
        <label className="ocr-approval-check">
          <input
            type="checkbox"
            checked={imageApproved}
            disabled={locked || cropPending || (usesManifest && manifestBusy)}
            onChange={(event) => setApprovedBinding(event.target.checked ? currentBinding : null)}
          />
          <span>
            {isCloud && localManifest
              ? <>Jawnie zatwierdzam wysłanie kadru {localManifest.width}×{localManifest.height} ({localManifest.byteLength} B, SHA-256 <code>{localManifest.imageSha256.slice(0, 12)}…</code>) oraz polecenia transkrypcji do <strong>{localManifest.providerId} / {localManifest.recipientId} / {localManifest.modelId}</strong>. Szacunek {formatMicroUsd(localManifest.costEstimateMicrousd)}, rezerwacja {formatMicroUsd(localManifest.reservedMicrousd)} (cennik {localManifest.priceVersion}, limit wyjścia {localManifest.outputCap}).</>
              : isVerifiedLocalOllama && localManifest
              ? <>Jawnie zatwierdzam manifest <code>{localManifest.manifestHash.slice(0, 12)}…</code> — przetworzenie tego kadru ({localManifest.width}×{localManifest.height}) lokalnym modelem <strong>{localManifest.modelId}</strong> na <strong>{localManifest.recipientId}</strong> (0,0000 USD).</>
              : <>Jawnie zatwierdzam przekazanie dokładnie tego przygotowanego obrazu ({image.source.width}×{image.source.height}) do odbiorcy <strong>{selectedModel.recipientId}</strong> ({selectedModel.modelId}).</>}
          </span>
        </label>
      )}

      <details className="ocr-advanced">
        <summary>
          <SlidersHorizontal size={14} aria-hidden="true" /> Zaawansowane
        </summary>
        <div className="ocr-advanced-body">
          <p className="ocr-notice">
            Tryb OCR ({nativePort ? "silnik natywny Rust" : "adapter pamięciowy przeglądarki"}). Obraz jest lokalnie normalizowany i pozbawiany metadanych; chmurowy OCR wymaga klucza, budżetu oraz osobnej zgody na każdy manifest.
          </p>

          {nativePort?.discoverOllama && (
            <div className="ocr-advanced-row">
              <button type="button" className="ocr-mini-btn" disabled={locked} onClick={discoverOllama}>
                <RefreshCw size={14} aria-hidden="true" /> Wykryj lokalne modele Ollama
              </button>
              {isVerifiedLocalOllama && (
                <button type="button" className="ocr-mini-btn" disabled={locked || manifestBusy} onClick={retryManifestPreparation}>
                  Odśwież manifest OCR
                </button>
              )}
            </div>
          )}

          {usesManifest && (
            <div className="ocr-advanced-row">
              <label className="ocr-cap-field">
                <span>Limit tokenów wyjścia (zmiana unieważnia manifest)</span>
                <select
                  aria-label="Limit tokenów wyjścia OCR"
                  value={outputCap}
                  disabled={locked}
                  onChange={(event) => {
                    const nextCap = Number(event.target.value);
                    if (isCloud) setCloudOutputCap(nextCap); else setLocalOutputCap(nextCap);
                    invalidatePendingManifest();
                  }}
                >
                  {(isCloud ? [1024, 2048, 4096, 6144].filter((cap) => cap <= (selectedModel.outputLimit ?? 4096)) : LOCAL_OUTPUT_CAP_OPTIONS).map((cap) => (
                    <option key={cap} value={cap}>{cap} tokenów</option>
                  ))}
                </select>
              </label>
            </div>
          )}

          <div className="ocr-crop-row">
            <span className="ocr-crop-label"><Crop size={14} aria-hidden="true" /> Dokładny kadr (px):</span>
            <label>x <input type="number" min={0} value={cropDraft.x} disabled={locked} onChange={(e) => { setApprovedBinding(null); setCropDraft((d) => ({ ...d, x: e.target.value })); }} /></label>
            <label>y <input type="number" min={0} value={cropDraft.y} disabled={locked} onChange={(e) => { setApprovedBinding(null); setCropDraft((d) => ({ ...d, y: e.target.value })); }} /></label>
            <label>szer. <input type="number" min={1} value={cropDraft.width} disabled={locked} onChange={(e) => { setApprovedBinding(null); setCropDraft((d) => ({ ...d, width: e.target.value })); }} /></label>
            <label>wys. <input type="number" min={1} value={cropDraft.height} disabled={locked} onChange={(e) => { setApprovedBinding(null); setCropDraft((d) => ({ ...d, height: e.target.value })); }} /></label>
            <button type="button" className="ocr-mini-btn" disabled={locked} onClick={applyNumericCrop}>Zastosuj kadr</button>
            {numericCropPending && <button type="button" className="ocr-mini-btn" disabled={locked} onClick={() => {
              if (image) setCropDraft({ x: String(image.crop?.x ?? 0), y: String(image.crop?.y ?? 0), width: String(image.crop?.width ?? image.source.width), height: String(image.crop?.height ?? image.source.height) });
            }}>Anuluj zmiany kadru</button>}
          </div>

          <div className="ocr-estimate-row">
            {estimate ? (
              <span>
                Szacunek przed wysyłką (orientacyjny): ~{estimate.inputTokens} tok. wejścia (w tym {estimate.imageUnits ?? 0} tok. obrazu) + maks. {estimate.outputCap} tok. wyjścia · koszt bazowy: <strong>{formatMicroUsd(estimate.costEstimateMicrousd, estimate.currency)}</strong> · rezerwacja: <strong>{formatMicroUsd(estimate.budgetDebitMicrousd, estimate.currency)}</strong>{estimate.priceVersion ? ` (cennik ${estimate.priceVersion})` : ""}
              </span>
            ) : (
              <span>Wybrany model nie obsługuje wejścia obrazowego — wycena i wysyłka są zablokowane.</span>
            )}
          </div>

          <div className="ocr-tech-meta">
            <span>
              Obraz przygotowany: SHA-256 <code>{image.source.sha256.slice(0, 16)}…</code> · {(image.source.byteLength / 1024).toFixed(1).replace(".", ",")} KiB
              {image.source.exifOrientationApplied && image.source.exifOrientationApplied > 1 ? ` · EXIF #${image.source.exifOrientationApplied}` : ""}
              {image.preparedByNative ? " · oczyszczono natywnie (Rust)" : " · oczyszczono lokalnie"}
              {image.originalSource.sha256 !== image.source.sha256 ? ` · oryginał ${image.originalSource.width}×${image.originalSource.height}` : ""}
            </span>
          </div>

          {usesManifest && localManifest && manifestMatchesCurrent && (
            <div className="ocr-tech-meta" aria-label="Szczegóły niezmiennego manifestu OCR">
              <span>
                Manifest <code>{localManifest.manifestHash}</code> · próba <code>{localManifest.attemptId.slice(0, 8)}…</code> · wersja katalogu / digest <code>{localManifest.modelVersion.slice(0, 16)}…</code> · polityka <code>{localManifest.policyVersion}</code> · schemat <code>{localManifest.schemaVersion}</code>{localManifest.requestVersion && <> · żądanie <code>{localManifest.requestVersion}</code></>} · limit wyjścia {localManifest.outputCap} tok.
              </span>
            </div>
          )}

          {proposal?.rawModelResponse && (
            <details><summary>Oryginalna odpowiedź strukturalna modelu</summary><pre className="ocr-raw-json">{proposal.rawModelResponse}</pre></details>
          )}
          {proposal?.rawLatex && (
            <div className="ocr-raw-box" aria-label="Surowa odpowiedź modelu OCR">
              <div className="ocr-raw-header">
                <strong>Surowa odpowiedź modelu (przed normalizacją składniową)</strong>
                {hasRawDiff && (
                  <button type="button" className="ocr-mini-btn" disabled={locked} onClick={loadRawModelOutput}>
                    Wstaw surową odpowiedź do edytora
                  </button>
                )}
              </div>
              {hasNormalizationNotes && (
                <ul className="ocr-norm-notes">
                  {proposal.normalizationNotes!.map((rule, idx) => <li key={idx}>{rule}</li>)}
                </ul>
              )}
              <textarea
                readOnly
                value={proposal.rawLatex}
                aria-label="Surowa odpowiedź modelu"
                spellCheck={false}
                rows={4}
              />
            </div>
          )}
        </div>
      </details>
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
        <h3 id="ocr-original-title">Oryginał (kadrowanie i podgląd)</h3>
        <ImageViewport
          onSelectionChange={(pending) => { setSelectionPending(pending); if (pending) setApprovedBinding(null); }}
          image={image}
          proposal={proposal}
          locked={locked}
          highlightedUncertaintyIndex={highlightedUncertainty}
          onApplyCrop={applyViewportCrop}
          onRotate={rotate}
          onResetTransform={resetTransform}
        />
      </section>
      <section aria-labelledby="ocr-draft-title">
        <div className="ocr-section-header">
          <h3 id="ocr-draft-title">Roboczy LaTeX i ręczna korekta</h3>
          <div className="ocr-draft-actions">
            {dirty && <span className="ocr-dirty-badge">Ręczna korekta</span>}
            <button type="button" className="ocr-mini-btn" disabled={locked} onClick={markSelectedFragmentUncertain}>
              <Flag size={14} aria-hidden="true" /> Oznacz niepewny fragment
            </button>
            {previousManualEdit !== null && (
              <button type="button" className="ocr-mini-btn" disabled={locked} onClick={restorePreviousManualEdit}>
                <Undo2 size={14} aria-hidden="true" /> Przywróć poprzednią korektę
              </button>
            )}
            {proposal && dirty && (
              <button type="button" className="ocr-mini-btn" disabled={locked} onClick={revertToRecognizedDraft}>
                Cofnij do wyniku OCR
              </button>
            )}
            <button type="button" className="ocr-mini-btn" onClick={() => setShowLatexPreview((v) => !v)}>
              {showLatexPreview ? <><EyeOff size={14} aria-hidden="true" /> Ukryj podgląd LaTeX</> : <><Eye size={14} aria-hidden="true" /> Pokaż podgląd LaTeX</>}
            </button>
          </div>
        </div>
        {pendingRun && (
          <div className="ocr-pending-run-banner" role="status" aria-label="Nowy wynik OCR oczekuje w historii">
            <span>
              Zapisano nowy wynik OCR (<strong>{pendingRun.strategyLabel}</strong> · {formatDurationMs(pendingRun.durationMs)}) w historii bez nadpisywania Twoich ręcznych poprawek.
            </span>
            <div className="ocr-draft-actions">
              <button type="button" className="ocr-mini-btn ocr-btn-primary" disabled={locked} onClick={() => applyHistoryEntry(pendingRun, "replace")}>
                Zastąp edytor nowym wynikiem
              </button>
              <button type="button" className="ocr-mini-btn" disabled={locked} onClick={() => applyHistoryEntry(pendingRun, "append")}>
                Dołącz na końcu
              </button>
              <button type="button" className="ocr-mini-btn" disabled={locked} onClick={() => setPendingRun(null)}>
                Zostaw tylko w historii
              </button>
            </div>
          </div>
        )}
        {proposal && (
          <p className="ocr-origin-line">
            {proposal.origin.adapterId === "ollama-local-loopback" ? "Wynik lokalnego OCR (Ollama)" : proposal.origin.adapterId === "cloud-ocr" ? "Wynik chmurowego OCR" : "Wynik testowy"} · {proposal.origin.modelId ?? proposal.origin.fixtureId}
            {dirty ? " · zawiera ręczną korektę" : " · zgodny z rozpoznaniem"}
            {hasNormalizationNotes ? ` · znormalizowano składnię (${proposal.normalizationNotes!.length} reguł; surowa odpowiedź w „Zaawansowane”)` : ""}
          </p>
        )}
        <textarea
          ref={textareaRef}
          value={source}
          onChange={(event) => setSource(event.target.value)}
          aria-label="Roboczy LaTeX"
          spellCheck={false}
          readOnly={locked}
          maxLength={MAX_TRANSCRIPT_LENGTH}
        />

        {source.trim().length > 0 && (
          <div
            className={`ocr-validation-panel ocr-validation-${validation.status}`}
            aria-label="Walidacja składni LaTeX i zgodności z KaTeX"
          >
            <div className="ocr-validation-summary">
              {validation.status === "valid" ? (
                <>
                  <CheckCircle2 size={15} aria-hidden="true" />
                  <span>
                    Składnia LaTeX i podgląd KaTeX poprawne ({validation.renderedBlockCount} {validation.renderedBlockCount === 1 ? "blok matematyczny" : "bloków matematycznych"}).
                  </span>
                </>
              ) : validation.status === "unsupported" ? (
                <>
                  <Info size={15} aria-hidden="true" />
                  <span>
                    Poprawny LaTeX, ale {validation.unsupportedItems.length} {validation.unsupportedItems.length === 1 ? "element nie jest obsługiwany" : "elementy nie są obsługiwane"} przez podgląd KaTeX (pełny eksport .tex działa bez zmian).
                  </span>
                </>
              ) : (
                <>
                  <AlertTriangle size={15} aria-hidden="true" />
                  <span>
                    Wykryto błędy składni LaTeX: {validation.syntaxErrors.length + validation.limitErrors.length}
                    {validation.unsupportedItems.length > 0
                      ? ` oraz ${validation.unsupportedItems.length} nieobsługiwanych przez KaTeX`
                      : ""}. Popraw ręcznie poniżej.
                  </span>
                </>
              )}
            </div>
            {validation.diagnostics.length > 0 && (
              <ul className="ocr-validation-list">
                {validation.diagnostics.map((diag, idx) => (
                  <li key={`${diag.code}-${diag.start}-${idx}`} className={`ocr-diag-${diag.severity}`}>
                    <div className="ocr-diag-head">
                      <span className="ocr-diag-badge">
                        {diag.severity === "syntax"
                          ? "Błąd składni LaTeX"
                          : diag.severity === "unsupported"
                            ? "Nieobsługiwane przez KaTeX"
                            : "Limit podglądu"}
                      </span>
                      <button
                        type="button"
                        className="ocr-diag-loc"
                        onClick={() => jumpToDiagnostic(diag)}
                      >
                        Wiersz {diag.line}, kol. {diag.column}
                      </button>
                    </div>
                    <p className="ocr-diag-msg">{diag.message}</p>
                    {diag.hint && <p className="ocr-diag-hint">{diag.hint}</p>}
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}

        {showLatexPreview && (
          <div className="ocr-latex-preview" aria-label="Podgląd wygenerowanego LaTeX">
            <NotePreview source={source} />
          </div>
        )}
        {((proposal && (proposal.uncertainties.length > 0 || illegibleBlocks.length > 0)) || userUncertainties.length > 0) && <div className="ocr-uncertainty">
          <strong>Oznaczenia nieczytelności i niepewnych fragmentów</strong>
          <ul>
            {proposal?.uncertainties.map(({ label, bounds }, index) => (
              <li key={`u-${label}-${index}`}>
                <span>{label}</span>
                {bounds && (
                  <button
                    type="button"
                    className={`ocr-mini-btn${highlightedUncertainty === index ? " ocr-btn-active" : ""}`}
                    onClick={() => setHighlightedUncertainty((prev) => (prev === index ? null : index))}
                  >
                    {highlightedUncertainty === index ? "Ukryj podświetlenie" : "Podświetl na zdjęciu"}
                  </button>
                )}
              </li>
            ))}
            {illegibleBlocks
              .filter((block) => !proposal?.uncertainties.some((u) => u.label === block.content))
              .map((block, index) => <li key={`b-${index}`}>Nieczytelny blok: {block.content}</li>)}
            {userUncertainties.map((note, index) => (
              <li key={`user-u-${index}`}>{note}</li>
            ))}
          </ul>
        </div>}

        {history.length > 0 && (
          <details className="ocr-history-panel" aria-label="Historia transkrypcji i porównanie strategii">
            <summary>
              <History size={14} aria-hidden="true" /> Historia transkrypcji i porównanie strategii ({history.length})
            </summary>
            <div className="ocr-history-body">
              <ul className="ocr-history-list">
                {history.map((entry) => (
                  <li key={entry.id} className="ocr-history-item">
                    <div className="ocr-history-meta">
                      <strong>{entry.strategyLabel}</strong>
                      <span>
                        {entry.createdAt} · {entry.modelId} · {entry.width}×{entry.height} px · {formatDurationMs(entry.durationMs)}
                        {entry.uncertaintyCount + entry.illegibleCount > 0
                          ? ` · niepewne: ${entry.uncertaintyCount + entry.illegibleCount}`
                          : ""}
                      </span>
                    </div>
                    <div className="ocr-draft-actions">
                      <button type="button" className="ocr-mini-btn" disabled={locked} onClick={() => applyHistoryEntry(entry, "replace")}>
                        Wczytaj do edytora
                      </button>
                      <button type="button" className="ocr-mini-btn" disabled={locked} onClick={() => applyHistoryEntry(entry, "append")}>
                        Dołącz na końcu
                      </button>
                    </div>
                  </li>
                ))}
              </ul>

              {history.length >= 2 && compareLeft && compareRight && (
                <div className="ocr-compare-box" aria-label="Porównanie dwóch strategii lub przebiegów OCR">
                  <div className="ocr-compare-header">
                    <strong><Columns2 size={14} aria-hidden="true" /> Porównanie wyników strategii</strong>
                    <div className="ocr-compare-selectors">
                      <select
                        aria-label="Pierwszy przebieg do porównania"
                        value={compareLeft.id}
                        onChange={(e) => setCompareLeftId(e.target.value)}
                      >
                        {history.map((entry) => (
                          <option key={entry.id} value={entry.id}>{entry.createdAt} · {entry.strategyLabel}</option>
                        ))}
                      </select>
                      <span>vs</span>
                      <select
                        aria-label="Drugi przebieg do porównania"
                        value={compareRight.id}
                        onChange={(e) => setCompareRightId(e.target.value)}
                      >
                        {history.map((entry) => (
                          <option key={entry.id} value={entry.id}>{entry.createdAt} · {entry.strategyLabel}</option>
                        ))}
                      </select>
                    </div>
                  </div>
                  <div className="ocr-compare-grid">
                    {[compareLeft, compareRight].map((item, idx) => {
                      const val = validateLatexDocument(item.latex);
                      return (
                        <div key={`${item.id}-${idx}`} className="ocr-compare-col">
                          <div className="ocr-compare-col-head">
                            <strong>{item.strategyLabel}</strong>
                            <span>
                              {formatDurationMs(item.durationMs)} · {item.latex.length} zn. · składnia: {val.status === "valid" ? "OK" : val.status}
                            </span>
                          </div>
                          <textarea readOnly value={item.latex} rows={6} spellCheck={false} aria-label={`Wynik porównania ${idx + 1}`} />
                        </div>
                      );
                    })}
                  </div>
                </div>
              )}
            </div>
          </details>
        )}
        {!onExport && <p>Eksport jest dostępny w aplikacji desktopowej.</p>}
      </section>
    </div>}
    <div className="ocr-footer-actions">
      <button type="button" disabled={exporting} onClick={requestClose}>Anuluj</button>
      {image && onExport && (
        <button type="button" className="ocr-btn-primary" disabled={locked || !source.trim()} onClick={() => void exportTranscript()}>
          <FileOutput size={16} aria-hidden="true" /> Eksportuj .tex
        </button>
      )}
    </div>
  </section>;
}
