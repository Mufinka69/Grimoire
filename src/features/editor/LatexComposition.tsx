import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import { FileOutput } from "lucide-react";
import type { Note } from "../../platform/contracts/library";
import type { TexArtifact, TexCompilePort, TexPhase } from "../../platform/contracts/tex";
import { libraryMessage } from "./useNoteDraft";
import { sourceLineFromTex } from "./standaloneTex";

const CompiledPdf = lazy(() => import("./CompiledPdf").then((loaded) => ({ default: loaded.CompiledPdf })));
const PHASE_LABEL: Record<TexPhase, string> = {
  preparing: "Sprawdzanie profilu składu…",
  compiling: "Skład LaTeX w izolacji…",
  checkingPdf: "Sprawdzanie wyniku PDF…",
};

interface Operation {
  id: string;
  started: boolean;
  cancelling: boolean;
  result?: Promise<boolean>;
}

export function LatexComposition({ compiler, saved, source, locked, flush, registerStop, onLine }: {
  compiler: TexCompilePort;
  saved: Note;
  source: string;
  locked: boolean;
  flush(): Promise<Note | undefined>;
  registerStop(handler: (() => Promise<boolean>) | null): void;
  onLine(line: number): void;
}) {
  const operation = useRef<Operation | null>(null);
  const [available, setAvailable] = useState<boolean>();
  const [artifact, setArtifact] = useState<TexArtifact>();
  const [status, setStatus] = useState("");
  const [composing, setComposing] = useState(false);
  const [issue, setIssue] = useState<{ message: string; diagnostic?: string; line?: number; generation?: number }>();

  useEffect(() => {
    let active = true;
    compiler.available().then(
      (value) => { if (active) setAvailable(value); },
      () => { if (active) setAvailable(false); },
    );
    return () => { active = false; };
  }, [compiler]);

  const sendCancel = useCallback(async (job: Operation) => {
    try { await compiler.cancel(job.id); }
    catch (error) { setIssue({ message: libraryMessage(error, "Nie udało się przekazać anulowania składu.") }); }
  }, [compiler]);

  const stop = useCallback(async () => {
    const job = operation.current;
    if (!job) return true;
    if (!job.cancelling) {
      job.cancelling = true;
      setStatus("Anulowanie składu…");
      if (job.started) await sendCancel(job);
    }
    return await job.result ?? true;
  }, [sendCancel]);

  useEffect(() => {
    registerStop(stop);
    return () => { registerStop(null); void stop(); };
  }, [registerStop, stop]);

  function start() {
    if (operation.current || locked || !available) return;
    const job: Operation = { id: crypto.randomUUID(), started: false, cancelling: false };
    operation.current = job;
    setComposing(true);
    setIssue(undefined);
    setStatus("Przygotowywanie zapisanej migawki…");
    job.result = run(job);
  }

  async function run(job: Operation) {
    let snapshot: Note | undefined;
    try {
      snapshot = await flush();
      if (job.cancelling) { setStatus("Anulowano skład."); return true; }
      if (!snapshot) {
        setStatus("");
        setIssue({ message: "Zapisz notatkę przed uruchomieniem składu." });
        return true;
      }
      const request = { operationId: job.id, noteId: snapshot.id, generation: snapshot.generation };
      const result = await compiler.compile(request, (phase) => {
        if (operation.current !== job) return;
        if (!job.started) {
          job.started = true;
          if (job.cancelling) void sendCancel(job);
        }
        if (!job.cancelling) setStatus(PHASE_LABEL[phase]);
      });
      if (result.id === request.operationId && result.noteId === request.noteId && result.generation === request.generation) {
        // A successful response means Rust published the PDF before cancellation.
        setArtifact(result);
        setStatus("Skład zakończony.");
      } else {
        setStatus("Pominięto spóźniony wynik składu.");
      }
      return true;
    } catch (error) {
      const details = error && typeof error === "object" ? error as { code?: string; diagnostic?: unknown } : {};
      if (details.code === "cancelled") {
        setStatus("Anulowano skład.");
        return true;
      }
      setStatus("");
      const diagnostic = typeof details.diagnostic === "string" ? details.diagnostic : undefined;
      const texLine = diagnostic?.match(/\bdocument\.tex:(\d+):/)?.[1];
      setIssue({ message: libraryMessage(error, "Nie udało się skompilować notatki."), diagnostic,
        line: texLine && snapshot ? sourceLineFromTex(snapshot.source, Number(texLine)) : undefined,
        generation: snapshot?.generation });
      return details.code !== "isolation";
    } finally {
      operation.current = null;
      setComposing(false);
    }
  }

  const dirty = saved.source !== source;
  const stale = artifact && (dirty || artifact.generation !== saved.generation);
  return <section className="latex-composition" aria-label="Pełny skład LaTeX">
    <div className="editor-actions">
      <button type="button" disabled={!available || locked || composing} onClick={start}>
        <FileOutput size={15} aria-hidden="true" /> Kompiluj LaTeX
      </button>
      {composing && <button type="button" onClick={() => void stop()}>Anuluj skład</button>}
      {available && <span className="composition-status">Lokalny profil deweloperski Arch</span>}
      {available === false && <span className="composition-status">Pełny skład wymaga zgodnego lokalnego profilu izolacji.</span>}
    </div>
    {status && <p role="status">{status}</p>}
    {issue && <div className="composition-issue">
      <p role="alert">{issue.message}</p>
      {issue.line && !dirty && issue.generation === saved.generation &&
        <button type="button" onClick={() => onLine(issue.line!)}>Przejdź do wiersza {issue.line}</button>}
      {issue.diagnostic && <details><summary>Diagnostyka LaTeX</summary><pre>{issue.diagnostic}</pre></details>}
    </div>}
    {artifact && <>
      {stale && <p role="status">PDF pochodzi ze starszej wersji notatki.</p>}
      <Suspense fallback={<p role="status">Wczytywanie podglądu PDF…</p>}>
        <CompiledPdf key={artifact.id} artifact={artifact} compiler={compiler} />
      </Suspense>
    </>}
  </section>;
}
