import { lazy, Suspense, useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import { flushSync } from "react-dom";
import { initialWidth, rememberWidth } from "../features/library/preferences";
import { LibraryList } from "../features/library/LibraryList";
import { PanelSeparator } from "../features/workspace/PanelSeparator";
import { useWorkspaceWidth } from "../features/workspace/useWorkspaceWidth";
import { BookOpen, Download, FilePlus2, FileText, ImagePlus, MessageSquare, Save } from "lucide-react";
import { libraryMessage, useNoteDraft } from "../features/editor/useNoteDraft";
import { folderPath } from "../features/library/folderPath";
import type { DesktopLifecyclePort, Folder, LibraryItem, LibraryPort, Note } from "../platform/contracts/library";
import type { NativeOcrPreparePort } from "../platform/contracts/ocr";
import type { PdfIndexPort, PdfInfo, PdfLibraryPort, PdfReadingPort } from "../platform/contracts/pdf";
import type { TexCompilePort, TexExportPort } from "../platform/contracts/tex";
import { PdfMetadata } from "../features/library/PdfMetadata";
import { standaloneTex } from "../features/editor/standaloneTex";
import "../App.css";

const NoteWorkspace = lazy(() => import("../features/editor/NoteWorkspace").then((module) => ({ default: module.NoteWorkspace })));
const PdfReader = lazy(() => import("../features/pdf/PdfReader").then((module) => ({ default: module.PdfReader })));
const OcrWorkspace = lazy(() => import("../features/ocr/OcrWorkspace").then((module) => ({ default: module.OcrWorkspace })));

interface AppProps {
  library: LibraryPort;
  nativeAvailable: boolean;
  desktopLifecycle?: DesktopLifecyclePort;
  pdf?: { library: PdfLibraryPort; reading: PdfReadingPort; index: PdfIndexPort };
  texExport?: TexExportPort;
  compiler?: TexCompilePort;
  ocrPrepare?: NativeOcrPreparePort;
}

type Panel = "library" | "chat";
type FocusTarget = Panel | "library-toggle" | "chat-toggle" | "document";

const sidePanel = {
  library: { minimum: 176, maximum: 400 },
  chat: { minimum: 224, maximum: 384 },
};

// Keep the panel independent of every CodeMirror keystroke while invoking
// handlers with the current draft and transition guards.
function useHandler<A extends unknown[], R>(handler: (...args: A) => R) {
  const ref = useRef(handler);
  useLayoutEffect(() => { ref.current = handler; });
  return useCallback((...args: A) => ref.current(...args), []);
}

export default function App({ library, nativeAvailable, desktopLifecycle, pdf, texExport, compiler, ocrPrepare }: AppProps) {
  const [active, setActive] = useState<LibraryItem>();
  const [folders, setFolders] = useState<readonly Folder[]>([]);
  const [createRequest, setCreateRequest] = useState(0);
  const [searchRevision, setSearchRevision] = useState(0);
  const [refresh, setRefresh] = useState(0);
  const [busy, setBusy] = useState(false);
  const [operationError, setOperationError] = useState("");
  const [operationStatus, setOperationStatus] = useState("");
  const [libraryError, setLibraryError] = useState("");
  const [pdfDocument, setPdfDocument] = useState<PdfInfo>();
  const [pdfImportId, setPdfImportId] = useState<string>();
  const [ocrOpen, setOcrOpen] = useState(false);
  const ocrDialog = useRef<HTMLDialogElement>(null);
  const ocrButton = useRef<HTMLButtonElement>(null);
  const ocrGuard = useRef<(() => boolean) | null>(null);
  const ocrDirty = useRef(false);
  const readerFlush = useRef<(() => Promise<boolean>) | null>(null);
  const compileStop = useRef<(() => Promise<boolean>) | null>(null);
  const registerReaderFlush = useCallback((flush: (() => Promise<boolean>) | null) => {
    readerFlush.current = flush;
  }, []);
  const registerCompileStop = useCallback((stop: (() => Promise<boolean>) | null) => {
    compileStop.current = stop;
  }, []);
  const registerOcrGuard = useCallback((guard: (() => boolean) | null, dirty = false) => {
    ocrGuard.current = guard;
    ocrDirty.current = dirty;
  }, []);

  useLayoutEffect(() => {
    const dialog = ocrDialog.current;
    if (ocrOpen && dialog && !dialog.open) dialog.showModal();
  }, [ocrOpen]);

  function closeOcr() {
    ocrDialog.current?.close();
    setOcrOpen(false);
    requestAnimationFrame(() => ocrButton.current?.focus());
  }
  const transition = useRef(false);
  const fileMenu = useRef<HTMLDetailsElement>(null);
  const note = useNoteDraft(library, (saved) => {
    setActive(saved);
    if (active?.title !== saved.title || active.folderId !== saved.folderId) setRefresh(n => n + 1);
    setSearchRevision(n => n + 1);
  });
  async function flushWorkspace() {
    return await note.flush() && (await readerFlush.current?.() ?? true) && (await compileStop.current?.() ?? true);
  }
  const commands = useRef({ flush: flushWorkspace, blocksClose: note.blocksClose, manualSave });
  useLayoutEffect(() => {
    commands.current = { flush: flushWorkspace, blocksClose: note.blocksClose, manualSave };
  });

  useEffect(() => {
    function keyboardSave(event: globalThis.KeyboardEvent) {
      if (ocrDialog.current?.open) return;
      if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "s") {
        event.preventDefault();
        if (!event.repeat) void commands.current.manualSave();
      }
    }
    function beforeUnload(event: BeforeUnloadEvent) {
      if (!transition.current && !commands.current.blocksClose() && !ocrDirty.current) return;
      event.preventDefault();
    }
    window.addEventListener("keydown", keyboardSave);
    if (!desktopLifecycle) window.addEventListener("beforeunload", beforeUnload);
    return () => {
      window.removeEventListener("keydown", keyboardSave);
      window.removeEventListener("beforeunload", beforeUnload);
    };
  }, [desktopLifecycle]);

  useEffect(() => {
    if (!desktopLifecycle) return;
    let activeListener = true;
    let remove: (() => void) | undefined;
    desktopLifecycle.onCloseRequested(async () => {
      if (transition.current) return false;
      if (ocrGuard.current && !ocrGuard.current()) return false;
      transition.current = true;
      flushSync(() => setBusy(true));
      if (await commands.current.flush()) return true;
      transition.current = false;
      setBusy(false);
      return false;
    }, (error) => {
      if (!activeListener) return;
      transition.current = false;
      setBusy(false);
      setOperationError(libraryMessage(error, "Nie udało się zamknąć okna."));
    }).then((cleanup) => {
      if (activeListener) remove = cleanup;
      else cleanup();
    }, (error: unknown) => {
      if (activeListener) setOperationError(libraryMessage(error, "Nie udało się podłączyć obsługi zamykania okna."));
    });
    return () => { activeListener = false; remove?.(); };
  }, [desktopLifecycle]);

  async function manualSave() {
    if (fileMenu.current?.open) {
      fileMenu.current.open = false;
      fileMenu.current.querySelector("summary")?.focus();
    }
    if (transition.current || !note.draft) return;
    await note.save(true, undefined, true);
  }

  async function exportNote() {
    if (!texExport || !note.draft) return;
    if (fileMenu.current) {
      fileMenu.current.open = false;
      fileMenu.current.querySelector("summary")?.focus();
    }
    const snapshot = { title: note.draft.saved.title, source: standaloneTex(note.draft.source) };
    await runTransition(async () => {
      try {
        if (await texExport.exportTex(snapshot) === "saved") setOperationStatus("Zapisano plik .tex.");
      } catch (error) {
        setOperationError(libraryMessage(error, "Nie udało się wyeksportować pliku .tex."));
      }
    });
  }

  const [widePanels, setWidePanels] = useState({ library: true, chat: false });
  const [drawer, setDrawer] = useState<Panel>();
  const [widths, setWidths] = useState(() => ({ library: initialWidth(), chat: 308 }));
  const [focusTarget, setFocusTarget] = useState<FocusTarget>();
  const viewportWidth = useWorkspaceWidth();
  const compact = viewportWidth < 1040;
  const libraryVisible = compact ? drawer === "library" : widePanels.library;
  const chatVisible = compact ? drawer === "chat" : widePanels.chat;
  const libraryToggle = useRef<HTMLButtonElement>(null);
  const chatToggle = useRef<HTMLButtonElement>(null);
  const libraryTitle = useRef<HTMLHeadingElement>(null);
  const chatDraft = useRef<HTMLTextAreaElement>(null);
  const documentTitle = useRef<HTMLHeadingElement>(null);
  const libraryPanel = useRef<HTMLElement>(null);
  const chatPanel = useRef<HTMLElement>(null);
  const focusInPanel = useRef<Panel>(null);

  useLayoutEffect(() => {
    const targets = {
      library: libraryTitle,
      chat: chatDraft,
      "library-toggle": libraryToggle,
      "chat-toggle": chatToggle,
      document: documentTitle,
    };

    if (focusTarget) {
      targets[focusTarget].current?.focus();
      setFocusTarget(undefined);
    } else if (focusInPanel.current === "library" && !libraryVisible) {
      libraryToggle.current?.focus();
    } else if (focusInPanel.current === "chat" && !chatVisible) {
      chatToggle.current?.focus();
    }
  }, [focusTarget, libraryVisible, chatVisible]);

  function showNewNote() {
    if (compact) setDrawer("library");
    else setWidePanels((previous) => ({ ...previous, library: true }));
    if (libraryError) {
      setOperationError(`Nie można utworzyć notatki: ${libraryError}`);
      setFocusTarget("library");
      return;
    }
    setOperationError("");
    setCreateRequest((previous) => previous + 1);
  }

  function showOrHide(panel: Panel) {
    const alreadyVisible = panel === "library" ? libraryVisible : chatVisible;
    if (compact) {
      setDrawer(alreadyVisible ? undefined : panel);
    } else {
      setWidePanels((previous) => ({ ...previous, [panel]: !alreadyVisible }));
    }
    setFocusTarget(alreadyVisible ? `${panel}-toggle` : panel);
  }

  useEffect(() => {
    function shortcuts(event: globalThis.KeyboardEvent) {
      if (event.defaultPrevented || event.isComposing || !event.ctrlKey || event.shiftKey || event.altKey || event.metaKey
          || document.querySelector("dialog[open]") || (event.target instanceof Element &&
          event.target.closest("input,textarea,select,[contenteditable=true],.cm-editor"))) return;
      const key = event.key.toLowerCase();
      if (key !== "b" && key !== "p") return;
      event.preventDefault();
      if (event.repeat) return;
      if (key === "b") showOrHide("library");
      else {
        if (!libraryVisible) showOrHide("library");
        requestAnimationFrame(() => {
          const field = libraryPanel.current?.querySelector("input[type=search]") as HTMLInputElement | null;
          field?.focus();
          field?.select();
        });
      }
    }
    window.addEventListener("keydown", shortcuts);
    return () => window.removeEventListener("keydown", shortcuts);
  });

  function handlePanelEscape(event: KeyboardEvent<HTMLElement>, panel: Panel) {
    if (!compact || event.key !== "Escape" || event.defaultPrevented) return;
    event.preventDefault();
    showOrHide(panel);
  }

  async function runTransition<T>(operation: () => Promise<T>) {
    if (transition.current) return;
    transition.current = true;
    setBusy(true);
    setOperationError("");
    setOperationStatus("");
    try {
      return await operation();
    } finally {
      transition.current = false;
      setBusy(false);
    }
  }

  function display(item: LibraryItem, opened?: Note, document?: PdfInfo) {
    note.open(opened);
    setPdfDocument(document);
    setActive(item);
    if (compact) setDrawer(undefined);
    setFocusTarget("document");
  }

  async function selectItem(item: LibraryItem) {
    if (active?.id === item.id) {
      if (compact) setDrawer(undefined);
      setFocusTarget("document");
      return;
    }
    await runTransition(async () => {
      if (!await flushWorkspace()) {
        if (compact) setDrawer(undefined);
        setFocusTarget("document");
        return;
      }
      try {
        if (item.kind === "note") {
          const opened = await library.openNote(item.id);
          display(opened, opened);
        } else if (pdf) {
          const document = await pdf.library.openPdf(item.id);
          display({ ...document, kind: "pdf" }, undefined, document);
        } else {
          display(item);
        }
      } catch (error) {
        setOperationError(libraryMessage(error, "Nie udało się otworzyć dokumentu."));
      }
    });
  }

  function createNote(title: string, folderId: string | null) {
    return runTransition(async () => {
      if (!await flushWorkspace()) return;
      const created = await library.createNote({ title, folderId });
      display(created, created);
      return created;
    });
  }

  async function importPdf(folderId: string | null) {
    if (!pdf) return;
    await runTransition(async () => {
      if (!await flushWorkspace()) return;
      const operationId = crypto.randomUUID();
      setPdfImportId(operationId);
      try {
        const document = await pdf.library.importPdf({ operationId, folderId });
        if (document) {
          display({ ...document, kind: "pdf" }, undefined, document);
          setRefresh((previous) => previous + 1);
        }
      } catch (error) {
        setOperationError(libraryMessage(error, "Nie udało się zaimportować książki PDF."));
      } finally {
        setPdfImportId(undefined);
      }
    });
  }

  async function cancelPdfImport() {
    if (!pdf || !pdfImportId) return;
    try {
      await pdf.library.cancelImport(pdfImportId);
    } catch (error) {
      setOperationError(libraryMessage(error, "Nie udało się przerwać importu PDF."));
    }
  }

  async function updatePdf(title: string, folderId: string | null) {
    if (!pdf || !pdfDocument) return false;
    return Boolean(await runTransition(async () => {
      try {
        const document = await pdf.library.updatePdf({ documentId: pdfDocument.id, title, folderId });
        setPdfDocument(document);
        setActive({ ...document, kind: "pdf" });
        setRefresh((previous) => previous + 1);
        return true;
      } catch (error) {
        setOperationError(libraryMessage(error, "Nie udało się zmienić tytułu lub folderu książki."));
        return false;
      }
    }));
  }

  async function changeDocument(item: LibraryItem, patch: { title: string } | { folderId: string | null }) {
    return runTransition(async () => {
      if (item.kind === "note") {
        if (item.id === active?.id) return note.save(false, patch);
        const saved = await library.openNote(item.id);
        await library.saveNote({
          noteId: saved.id, source: saved.source, expectedGeneration: saved.generation,
          operationId: crypto.randomUUID(), ...patch,
        });
      } else {
        if (!pdf) throw new Error("Edycja PDF jest niedostępna.");
        const { title, folderId } = await pdf.library.openPdf(item.id);
        const updated = await pdf.library.updatePdf({ documentId: item.id, title, folderId, ...patch });
        if (item.id === active?.id) {
          setPdfDocument(updated);
          setActive({ ...updated, kind: "pdf" });
        }
      }
      return true;
    });
  }

  async function trashActive() {
    return runTransition(async () => {
      if (!active || !await flushWorkspace()) return false;
      await library.setTrashed({ kind: active.kind, id: active.id, trashed: true });
      note.open();
      setActive(undefined);
      setPdfDocument(undefined);
      return true;
    });
  }

  function getPanelMaximum(panel: Panel) {
    return Math.max(sidePanel[panel].minimum, Math.min(sidePanel[panel].maximum, viewportWidth - 48));
  }

  function getPanelWidth(panel: Panel) {
    return Math.min(widths[panel], getPanelMaximum(panel));
  }

  function resizePanel(panel: Panel, width: number) {
    if (panel === "library") rememberWidth(width);
    setWidths((previous) => ({ ...previous, [panel]: width }));
  }

  const libraryActions = {
    onSelect: useHandler(selectItem),
    onCreate: useHandler(createNote),
    onChangeDocument: useHandler(changeDocument),
    onTrashActive: useHandler(trashActive),
  };
  const importAction = useHandler(importPdf);
  const cancelImportAction = useHandler(cancelPdfImport);
  const panelStyles = {
    "--library-width": `${getPanelWidth("library")}px`,
    "--chat-width": `${getPanelWidth("chat")}px`,
  } as CSSProperties;

  return (
    <div className="app-shell" onFocusCapture={(event) => {
      const current = event.target;
      focusInPanel.current = libraryPanel.current?.contains(current) || current.id === "library-separator"
        ? "library"
        : chatPanel.current?.contains(current) || current.id === "chat-separator" ? "chat" : null;
    }}>
      <header className="app-header">
        <h1><span className="brand-mark" aria-hidden="true">∑</span>MathNotes</h1>
        <div className="toolbar">
          <details className="file-menu" ref={fileMenu} onKeyDown={(event) => {
            if (event.key === "Escape" && fileMenu.current?.open) {
              fileMenu.current.open = false;
              fileMenu.current.querySelector("summary")?.focus();
              event.preventDefault();
            }
          }}>
            <summary>Plik</summary>
            <div className="file-menu-content">
              <button type="button" disabled={!note.draft || busy} onClick={() => void manualSave()}>
                <Save size={16} aria-hidden="true" /> Zapisz <kbd>Ctrl+S</kbd>
              </button>
              {texExport && <button type="button" disabled={!note.draft || busy} onClick={() => void exportNote()}>
                <Download size={16} aria-hidden="true" /> Eksportuj do .tex
              </button>}
            </div>
          </details>
          <button type="button" ref={libraryToggle} aria-keyshortcuts="Control+b" title="Biblioteka (Ctrl+B)" aria-controls="library-panel" aria-expanded={libraryVisible} onClick={() => showOrHide("library")}>
            <BookOpen size={16} aria-hidden="true" /> Biblioteka
          </button>
          <button type="button" ref={ocrButton} disabled={busy} onClick={() => setOcrOpen(true)}>
            <ImagePlus size={16} aria-hidden="true" /> Zdjęcie notatki
          </button>
          <button type="button" ref={chatToggle} aria-controls="chat-panel" aria-expanded={chatVisible} onClick={() => showOrHide("chat")}>
            <MessageSquare size={16} aria-hidden="true" /> Czat
          </button>
        </div>
      </header>
      <div
        className="workspace"
        data-compact={compact}
        data-library-open={libraryVisible}
        data-chat-open={chatVisible}
        style={panelStyles}
        onKeyDown={(event) => {
          if (focusInPanel.current) handlePanelEscape(event, focusInPanel.current);
        }}
      >
        <aside
          ref={libraryPanel}
          id="library-panel"
          className="side-panel library-panel"
          aria-labelledby="library-title"
          hidden={!libraryVisible}
        >
          <header className="panel-heading">
            <h2 id="library-title" ref={libraryTitle} tabIndex={-1}>Biblioteka</h2>
            <button type="button" className="close-button" aria-label="Ukryj bibliotekę" onClick={() => showOrHide("library")}>×</button>
          </header>
          <div className="panel-content">
            <LibraryList library={library} selectedId={active?.id} refresh={refresh} searchRevision={searchRevision}
              createRequest={createRequest} locked={busy} onFolders={setFolders} onLibraryError={setLibraryError}
              {...libraryActions} onImportPdf={pdf ? importAction : undefined}
              onCancelImport={pdfImportId ? cancelImportAction : undefined} />
          </div>
        </aside>
        {libraryVisible && (
          <PanelSeparator
            panelId="library-panel"
            label="Szerokość biblioteki"
            side="left"
            width={getPanelWidth("library")}
            minimum={sidePanel.library.minimum}
            maximum={getPanelMaximum("library")}
            onResize={(width) => resizePanel("library", width)}
          />
        )}
        <main className="document-panel" aria-labelledby="document-title">
          <div className={`document-sheet${note.draft ? " note-sheet" : pdfDocument ? " pdf-sheet" : ""}`}>
            {!active && <span className="empty-note-icon" aria-hidden="true"><FileText size={28} strokeWidth={1.5} /></span>}
            {active && <p className="document-kind">{folderPath(active.folderId, folders)}</p>}
            <h2 id="document-title" ref={documentTitle} tabIndex={-1}>{active?.title ?? "Obszar roboczy"}</h2>
            {operationError && <p className="operation-error" role="alert">{operationError}</p>}
            {operationStatus && <p role="status">{operationStatus}</p>}
            {note.draft ? (
              <Suspense fallback={<p role="status">Wczytywanie edytora…</p>}>
              <NoteWorkspace
                key={note.draft.saved.id}
                controller={note}
                folders={folders}
                library={library}
                locked={busy}
                compiler={compiler}
                registerCompileStop={registerCompileStop}
                onRestore={async (revisionId) => Boolean(await runTransition(() => note.restore(revisionId)))}
                onMetadata={async (title, folderId) => Boolean(await runTransition(() => note.save(false, { title, folderId })))}
              />
              </Suspense>
            ) : pdfDocument && pdf ? (
              <>
                <PdfMetadata key={pdfDocument.id} document={pdfDocument} folders={folders} locked={busy} onSubmit={updatePdf} />
                <Suspense fallback={<p role="status">Wczytywanie czytnika PDF…</p>}>
                  <PdfReader key={pdfDocument.id} document={pdfDocument} range={pdf.library} reading={pdf.reading} index={pdf.index}
                    registerFlush={registerReaderFlush} />
                </Suspense>
              </>
            ) : (
              <>
                <p>{active ? "Podgląd dokumentu jest niedostępny." : "Otwórz notatkę z biblioteki lub utwórz nową."}</p>
                {!active && <div><button type="button" className="first-note-button" onClick={showNewNote}><FilePlus2 size={17} aria-hidden="true" /> Nowa notatka</button></div>}
              </>
            )}
          </div>
        </main>
        {chatVisible && (
          <PanelSeparator
            panelId="chat-panel"
            label="Szerokość czatu"
            side="right"
            width={getPanelWidth("chat")}
            minimum={sidePanel.chat.minimum}
            maximum={getPanelMaximum("chat")}
            onResize={(width) => resizePanel("chat", width)}
          />
        )}
        <aside
          ref={chatPanel}
          id="chat-panel"
          className="side-panel chat-panel"
          aria-labelledby="chat-title"
          hidden={!chatVisible}
        >
          <header className="panel-heading">
            <h2 id="chat-title">Czat</h2>
            <button type="button" className="close-button" aria-label="Ukryj czat" onClick={() => showOrHide("chat")}>×</button>
          </header>
          <div className="panel-content chat-content">
            <p>Wysyłanie wiadomości jest niedostępne.</p>
            <div className="draft-field">
              <label htmlFor="chat-draft">Szkic wiadomości</label>
              <textarea id="chat-draft" ref={chatDraft} />
            </div>
          </div>
        </aside>
      </div>
      <footer className="app-footer">
        {nativeAvailable ? "Biblioteka w aplikacji desktopowej" : "Tryb przeglądarkowy · Funkcje systemowe niedostępne"}
      </footer>
      {ocrOpen && <dialog ref={ocrDialog} className="ocr-dialog" aria-labelledby="ocr-title" onCancel={(event) => {
        event.preventDefault();
        if (ocrGuard.current?.() ?? true) closeOcr();
      }}>
        <h2 id="ocr-title">Transkrypcja zdjęcia</h2>
        <Suspense fallback={<p role="status">Wczytywanie transkrypcji…</p>}>
          <OcrWorkspace onClose={closeOcr} registerCloseGuard={registerOcrGuard} nativePort={ocrPrepare} onExport={texExport &&
            ((input) => texExport.exportTex({ ...input, source: standaloneTex(input.source) }))} />
        </Suspense>
      </dialog>}
    </div>
  );
}
