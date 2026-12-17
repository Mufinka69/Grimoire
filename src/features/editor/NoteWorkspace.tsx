import { lazy, Suspense, useEffect, useRef, useState, type FormEvent } from "react";
import { REVISION_PAGE_SIZE, type Folder, type LibraryPort, type NoteRevision } from "../../platform/contracts/library";
import { SourceEditor } from "./SourceEditor";
import { libraryMessage, useNoteDraft } from "./useNoteDraft";
import { folderPath } from "../library/folderPath";
import type { TexCompilePort } from "../../platform/contracts/tex";
import { LatexComposition } from "./LatexComposition";

const NotePreview = lazy(() => import("./NotePreview").then((module) => ({ default: module.NotePreview })));

type DraftController = ReturnType<typeof useNoteDraft>;

interface NoteWorkspaceProps {
  controller: DraftController;
  folders: readonly Folder[];
  library: LibraryPort;
  locked: boolean;
  onRestore(revisionId: string): Promise<boolean>;
  onMetadata(title: string, folderId: string | null): Promise<boolean>;
  compiler?: TexCompilePort;
  registerCompileStop(handler: (() => Promise<boolean>) | null): void;
}

function draftStatus(controller: DraftController) {
  const { draft, saving } = controller;
  if (draft?.issue) return draft.issue.current ? "Konflikt zapisu" : "Zapis wymaga uwagi";
  if (saving) return "Zapisywanie…";
  if (draft && draft.source !== draft.saved.source) return "Niezapisany szkic";
  return "Zapisano";
}

export function NoteWorkspace({ controller, folders, library, locked, onRestore, onMetadata, compiler, registerCompileStop }: NoteWorkspaceProps) {
  const { draft, edit, save, resolveConflict } = controller;
  const [historyOpen, setHistoryOpen] = useState(false);
  const [metadataOpen, setMetadataOpen] = useState(false);
  const [view, setView] = useState<"split" | "source" | "preview">("split");
  const [copyMessage, setCopyMessage] = useState("");
  const [targetLine, setTargetLine] = useState<{ line: number }>();
  const copiedSource = useRef<HTMLTextAreaElement>(null);
  if (!draft) return null;

  const { saved, issue, source } = draft;
  const conflict = issue?.current;

  async function copyDraft() {
    try {
      await navigator.clipboard.writeText(source);
      setCopyMessage("Skopiowano szkic.");
    } catch {
      setCopyMessage("Zaznaczony szkic możesz skopiować skrótem Ctrl+C.");
      requestAnimationFrame(() => copiedSource.current?.select());
    }
  }

  return (
    <div className="note-workspace">
      <div className="note-toolbar">
        <div className="editor-actions">
          <button type="button" aria-expanded={metadataOpen} onClick={() => setMetadataOpen(!metadataOpen)}>Tytuł i folder</button>
          <button type="button" aria-expanded={historyOpen} onClick={() => setHistoryOpen(!historyOpen)}>Historia</button>
          <label>
            <span className="visually-hidden">Widok notatki</span>
            <select value={view} onChange={(event) => setView(event.target.value as typeof view)}>
              <option value="split">Źródło i podgląd</option>
              <option value="source">Tylko źródło</option>
              <option value="preview">Tylko podgląd</option>
            </select>
          </label>
        </div>
        <span className="save-status" data-issue={Boolean(issue)} role="status">{draftStatus(controller)}</span>
      </div>
      {metadataOpen && (
        <NoteMetadata
          title={saved.title}
          folderId={saved.folderId}
          folders={folders}
          locked={locked || Boolean(issue)}
          onSubmit={async (title, folderId) => {
            if (await onMetadata(title, folderId)) setMetadataOpen(false);
          }}
          onCancel={() => setMetadataOpen(false)}
        />
      )}
      {issue && (
        <section className="draft-issue" aria-labelledby="draft-issue-title">
          <h3 id="draft-issue-title">{conflict ? "Porównaj obie wersje przed wyborem" : "Szkic pozostaje dostępny"}</h3>
          <p role="alert">{issue.message}</p>
          {conflict && (
            <div className="revision-compare">
              <label>Twój szkic<textarea readOnly value={source} /></label>
              <label>Wersja zapisana<textarea readOnly value={conflict.source} /></label>
            </div>
          )}
          <div className="editor-actions">
            {conflict ? (
              <>
                <button type="button" disabled={locked} onClick={() => resolveConflict(true)}>Zapisz mój szkic</button>
                <button type="button" disabled={locked} onClick={() => {
                  if (window.confirm("Zastąpić bieżący szkic wersją zapisaną?")) resolveConflict(false);
                }}>Wczytaj zapisaną wersję</button>
              </>
            ) : <button type="button" disabled={locked || controller.saving} onClick={() => void save(false, undefined, true)}>Ponów zapis</button>}
            <button type="button" onClick={() => void copyDraft()}>Kopiuj szkic</button>
          </div>
          {copyMessage && <p role="status">{copyMessage}</p>}
          {copyMessage.startsWith("Zaznaczony") && <textarea ref={copiedSource} readOnly aria-label="Szkic do skopiowania" value={source} />}
        </section>
      )}
      {historyOpen && (
        <NoteHistory
          library={library}
          noteId={saved.id}
          savedVersion={saved}
          currentSource={source}
          locked={locked || Boolean(issue)}
          onRestore={onRestore}
        />
      )}
      <div className="note-columns" data-view={view}>
        <section className="note-source" aria-labelledby="source-title" hidden={view === "preview"}>
          <header><h3 id="source-title">Źródło LaTeX</h3></header>
          <SourceEditor key={draft.session} source={source} onEdit={edit} locked={locked || draft.retry?.kind === "restore"} targetLine={targetLine} />
        </section>
        {view !== "source" && (
          <Suspense fallback={<p role="status">Wczytywanie podglądu…</p>}>
            <NotePreview key={draft.session} source={source} />
          </Suspense>
        )}
      </div>
      {compiler ? <LatexComposition compiler={compiler} saved={saved} source={source} locked={locked || Boolean(issue)}
        flush={controller.snapshotForCompile} registerStop={registerCompileStop} onLine={(line) => {
          if (view === "preview") setView("split");
          setTargetLine({ line });
        }} /> : <p className="composition-status">Pełny skład PDF jest niedostępny.</p>}
    </div>
  );
}

function NoteMetadata({ title, folderId, folders, locked, onSubmit, onCancel }: {
  title: string;
  folderId: string | null;
  folders: readonly Folder[];
  locked: boolean;
  onSubmit(title: string, folderId: string | null): Promise<void>;
  onCancel(): void;
}) {
  const [draftTitle, setTitle] = useState<string>();
  const [draftFolder, setFolder] = useState<string>();
  const nextTitle = draftTitle ?? title;
  const nextFolder = draftFolder ?? folderId ?? "";
  function submit(event: FormEvent) {
    event.preventDefault();
    void onSubmit(nextTitle, nextFolder || null);
  }

  return (
    <form className="note-metadata" onSubmit={submit}>
      <label>Tytuł notatki<input required maxLength={240} value={nextTitle} onChange={(event) => setTitle(event.target.value)} /></label>
      <label>Folder docelowy
        <select value={nextFolder} onChange={(event) => setFolder(event.target.value)}>
          <option value="">Biblioteka główna</option>
          {folders.map((folder) => <option key={folder.id} value={folder.id}>{folderPath(folder.id, folders)}</option>)}
        </select>
      </label>
      <div className="editor-actions">
        <button type="submit" disabled={locked || !nextTitle.trim()}>Zapisz dane notatki</button>
        <button type="button" onClick={onCancel}>Anuluj</button>
      </div>
    </form>
  );
}

function NoteHistory({ library, noteId, savedVersion, currentSource, locked, onRestore }: {
  library: LibraryPort;
  noteId: string;
  savedVersion: object;
  currentSource: string;
  locked: boolean;
  onRestore(revisionId: string): Promise<boolean>;
}) {
  const [offset, setOffset] = useState(0);
  const [attempt, setAttempt] = useState(0);
  const [state, setState] = useState<{ revisions: readonly NoteRevision[]; error?: string; loading: boolean }>({ revisions: [], loading: true });
  const [selected, setSelected] = useState<NoteRevision>();
  const [confirm, setConfirm] = useState(false);

  useEffect(() => {
    let current = true;
    setState((previous) => ({ ...previous, loading: true, error: undefined }));
    library.listRevisions(noteId, offset).then(
      (revisions) => { if (current) setState({ revisions, loading: false }); },
      (error: unknown) => {
        if (current) setState({ revisions: [], loading: false, error: libraryMessage(error, "Nie udało się wczytać historii.") });
      },
    );
    return () => { current = false; };
  }, [library, noteId, offset, attempt, savedVersion]);

  function select(revision: NoteRevision) {
    setSelected(revision);
    setConfirm(false);
  }

  async function restore() {
    if (!selected || !await onRestore(selected.id)) return;
    setSelected(undefined);
    setConfirm(false);
    setOffset(0);
  }

  return (
    <section className="note-history" aria-labelledby="history-title">
      <h3 id="history-title">Historia wersji</h3>
      {state.error && <p role="alert">{state.error} <button type="button" onClick={() => setAttempt(attempt + 1)}>Ponów</button></p>}
      {state.loading && <p role="status">Wczytywanie historii…</p>}
      {!state.loading && !state.error && state.revisions.length === 0 && <p>{offset === 0 ? "Brak zapisanych wersji." : "Brak dalszych wersji."}</p>}
      {state.revisions.length > 0 && (
        <ul className="history-list">
          {state.revisions.map((revision) => (
            <li key={revision.id}>
              <button type="button" aria-pressed={selected?.id === revision.id} onClick={() => select(revision)}>
                Generacja {revision.generation} · <time dateTime={revision.createdAt}>{new Date(revision.createdAt).toLocaleString("pl-PL")}</time>
              </button>
            </li>
          ))}
        </ul>
      )}
      <div className="editor-actions">
        {offset > 0 && <button type="button" disabled={state.loading} onClick={() => setOffset(offset - REVISION_PAGE_SIZE)}>Nowsze wersje</button>}
        {state.revisions.length === REVISION_PAGE_SIZE && <button type="button" disabled={state.loading} onClick={() => setOffset(offset + REVISION_PAGE_SIZE)}>Starsze wersje</button>}
      </div>
      {selected && (
        <>
          <div className="revision-compare">
            <label>Bieżąca treść<textarea readOnly value={currentSource} /></label>
            <label>Wybrana wersja<textarea readOnly value={selected.source} /></label>
          </div>
          {confirm && <p>Stan sprzed przywrócenia będzie dostępny w historii.</p>}
          <div className="editor-actions">
            {confirm ? (
              <>
                <button type="button" disabled={locked} onClick={() => void restore()}>Potwierdź przywrócenie</button>
                <button type="button" onClick={() => setConfirm(false)}>Anuluj</button>
              </>
            ) : <button type="button" disabled={locked || selected.source === currentSource} onClick={() => setConfirm(true)}>Przywróć wersję</button>}
          </div>
        </>
      )}
    </section>
  );
}
