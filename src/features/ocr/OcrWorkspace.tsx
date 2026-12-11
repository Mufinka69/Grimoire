import { useEffect, useRef, useState, type ChangeEvent } from "react";
import { ArrowLeft, FileOutput, ImagePlus } from "lucide-react";
import sampleImage from "../../../tests/fixtures/ocr/v0.1.0/images/pl-03.png?inline";
import type { LocalOcrAdapter, OcrProposal } from "../../platform/contracts/ocr";
import { fixtureOcr } from "../../platform/memory/ocr";
import { inspectLocalImage } from "./localImage";
import "./ocr.css";

const MAX_TRANSCRIPT_LENGTH = 256 * 1024;

interface OcrWorkspaceProps {
  onClose(): void;
  onExport?(input: { title: string; source: string }): Promise<"saved" | "cancelled">;
  registerCloseGuard?(guard: (() => boolean) | null, dirty?: boolean): void;
  adapter?: LocalOcrAdapter;
}

type LocalImage = Awaited<ReturnType<typeof inspectLocalImage>>;
type Status = { message: string; error?: boolean };

function displayError(error: unknown, fallback: string) {
  if (typeof error === "object" && error && "message" in error && typeof error.message === "string") return error.message;
  return fallback;
}

function fixtureFile() {
  const content = atob(sampleImage.slice(sampleImage.indexOf(",") + 1));
  return new File([Uint8Array.from(content, (character) => character.charCodeAt(0))], "pl-03.png", { type: "image/png" });
}

function OriginalImage({ image, proposal }: { image: LocalImage; proposal?: OcrProposal }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    canvas.current?.getContext("2d")?.drawImage(image.preview, 0, 0);
  }, [image]);

  return <figure className="ocr-original">
    <div className="ocr-raster">
      <canvas ref={canvas} width={image.preview.width} height={image.preview.height} aria-label="Podgląd wybranego zdjęcia" />
      {proposal?.uncertainties.some(({ bounds }) => bounds) && (
        <svg viewBox="0 0 1 1" preserveAspectRatio="none" aria-hidden="true" className="ocr-markers">
          {proposal.uncertainties.map(({ label, bounds }, index) => bounds && (
            <rect key={`${label}-${index}`} {...bounds} vectorEffect="non-scaling-stroke" />
          ))}
        </svg>
      )}
    </div>
    <figcaption>{image.name} · {image.source.width} × {image.source.height}</figcaption>
  </figure>;
}

export function OcrWorkspace({ onClose, onExport, registerCloseGuard, adapter = fixtureOcr }: OcrWorkspaceProps) {
  const [image, setImage] = useState<LocalImage>();
  const [proposal, setProposal] = useState<OcrProposal>();
  const [source, setSource] = useState("");
  const [exported, setExported] = useState<string>();
  const [status, setStatus] = useState<Status>();
  const [busy, setBusy] = useState(false);
  const [exporting, setExporting] = useState(false);
  const active = useRef<AbortController | null>(null);
  const activeExport = useRef(false);
  const originalDraft = exported ?? proposal?.latex ?? "";
  const dirty = source !== originalDraft;

  useEffect(() => () => active.current?.abort(), []);
  useEffect(() => {
    registerCloseGuard?.(() => !active.current && !activeExport.current && (!dirty || window.confirm("Porzucić niewyeksportowaną korektę?")), dirty);
    return () => registerCloseGuard?.(null);
  }, [dirty, registerCloseGuard]);

  async function run<T>(message: string, operation: (signal: AbortSignal) => Promise<T>, apply: (result: T) => void) {
    if (active.current || activeExport.current) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setStatus({ message });
    try {
      const result = await operation(controller.signal);
      controller.signal.throwIfAborted();
      apply(result);
    } catch (error) {
      if (controller.signal.aborted) setStatus({ message: "Anulowano." });
      else setStatus({ message: displayError(error, "Nie udało się wykonać lokalnej operacji."), error: true });
    } finally {
      active.current = null;
      setBusy(false);
    }
  }

  function load(file: File) {
    if (dirty && !window.confirm("Zastąpić zdjęcie i porzucić niewyeksportowaną korektę?")) return;
    void run("Wczytywanie zdjęcia…", (signal) => inspectLocalImage(file, signal), (opened) => {
      setImage(opened);
      setProposal(undefined);
      setSource("");
      setExported(undefined);
      setStatus({ message: "Wczytano zdjęcie." });
    });
  }

  function selectFile(event: ChangeEvent<HTMLInputElement>) {
    const file = event.currentTarget.files?.[0];
    event.currentTarget.value = "";
    if (file) load(file);
  }

  function transcribe() {
    if (!image) return;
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
      setProposal(result);
      setSource(result.latex);
      setExported(undefined);
      setStatus({ message: "Wczytano deterministyczną transkrypcję testową." });
    });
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
  return <section className="ocr-workspace" aria-label="Lokalna transkrypcja zdjęcia">
    <p className="ocr-notice">Prototyp lokalny. Zapisany wynik jest dostępny dla próbek testowych. Własne zdjęcia można przepisać ręcznie.</p>
    <div className="ocr-toolbar">
      <button type="button" disabled={locked} onClick={() => {
        if (!dirty || window.confirm("Porzucić niewyeksportowaną korektę?")) onClose();
      }}><ArrowLeft size={16} aria-hidden="true" /> Powrót</button>
      <label className="ocr-file-choice" data-disabled={locked}>
        <ImagePlus size={16} aria-hidden="true" /> Importuj zdjęcie
        <input type="file" accept="image/png,image/jpeg,.png,.jpg,.jpeg" aria-label="Importuj zdjęcie" disabled={locked} onChange={selectFile} />
      </label>
      <button type="button" disabled={locked} onClick={() => load(fixtureFile())}>Wczytaj próbkę</button>
      {busy && <button type="button" onClick={() => {
        active.current?.abort();
        setStatus({ message: "Anulowanie…" });
      }}>Anuluj operację</button>}
      {image && <button type="button" disabled={locked} onClick={transcribe}>Pokaż transkrypcję testową</button>}
    </div>
    {status && <p role={status.error ? "alert" : "status"}>{status.message}</p>}
    {image && <div className="ocr-comparison">
      <section aria-labelledby="ocr-original-title">
        <h3 id="ocr-original-title">Oryginał</h3>
        <OriginalImage image={image} proposal={proposal} />
      </section>
      <section aria-labelledby="ocr-draft-title">
        <h3 id="ocr-draft-title">Roboczy LaTeX</h3>
        {proposal && <p>Wynik testowy · {proposal.origin.fixtureId} · korpus {proposal.origin.fixtureVersion}</p>}
        <textarea value={source} onChange={(event) => setSource(event.target.value)} aria-label="Roboczy LaTeX"
          spellCheck={false} readOnly={locked} maxLength={MAX_TRANSCRIPT_LENGTH} />
        {proposal && proposal.uncertainties.length > 0 && <div className="ocr-uncertainty">
          <strong>Oznaczenia w wyniku testowym</strong>
          <ul>{proposal.uncertainties.map(({ label }, index) => <li key={`${label}-${index}`}>{label}</li>)}</ul>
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
