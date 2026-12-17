import { lazy, Suspense, useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import { flushSync } from "react-dom";
import { initialWidth, rememberWidth } from "../features/library/preferences";
import { LibraryList } from "../features/library/LibraryList";
import { PanelSeparator } from "../features/workspace/PanelSeparator";
import { useWorkspaceWidth } from "../features/workspace/useWorkspaceWidth";
import { dismissOtherMenus, onDismissMenus } from "../features/workspace/menuBus";
import { Download, FilePlus2, FileText, ImagePlus, MessageSquare, PanelLeft, Save, X } from "lucide-react";
import { libraryMessage, useNoteDraft } from "../features/editor/useNoteDraft";
import { folderPath } from "../features/library/folderPath";
import type { DesktopLifecyclePort, Folder, LibraryItem, LibraryPort, Note } from "../platform/contracts/library";
import type { NativeOcrPreparePort } from "../platform/contracts/ocr";
import type { PdfIndexPort, PdfInfo, PdfLibraryPort, PdfReadingPort } from "../platform/contracts/pdf";
import type { TexCompilePort, TexExportPort } from "../platform/contracts/tex";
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
  const [renameActiveRequest, setRenameActiveRequest] = useState(0);
  const [searchRevision, setSearchRevision] = useState(0);
  const [refresh, setRefresh] = useState(0);
  const [busy, setBusy] = useState(false);
  const [operationError, setOperationError] = useState("");
  const [operationStatus, setOperationStatus] = useState("");
  const [libraryError, setLibraryError] = useState("");
  const [pdfDocument, setPdfDocument] = useState<PdfInfo>();
  const [pdfImportId, setPdfImportId] = useState<string>();
  const [ocrOpen, setOcrOpen] = useState(false);
  const [fileMenuOpen, setFileMenuOpen] = useState(false);
  const ocrDialog = useRef<HTMLDialogElement>(null);
  const ocrBackdropDown = useRef(false);
  const ocrButton = useRef<HTMLButtonElement>(null);
  const ocrGuard = useRef<(() => boolean) | null>(null);
  const ocrDirty = useRef(false);
  const readerFlush = useRef<(() => Promise<boolean>) | null>(null);
  const compileStop = useRef<(() => Promise<boolean>) | null>(null);
  const fileMenuContainer = useRef<HTMLDivElement>(null);
  const fileMenuTrigger = useRef<HTMLButtonElement>(null);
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

  const closeFileMenu = useCallback((restoreFocus = false) => {
    setFileMenuOpen(false);
    if (restoreFocus) fileMenuTrigger.current?.focus();
  }, []);

  useEffect(() => {
    if (!fileMenuOpen) return;
    dismissOtherMenus("file-menu");
    const stopBus = onDismissMenus("file-menu", () => setFileMenuOpen(false));
    function onPointerDown(event: PointerEvent) {
      if (fileMenuContainer.current && event.target instanceof Node && !fileMenuContainer.current.contains(event.target)) {
        setFileMenuOpen(false);
      }
    }
    function onFocusIn(event: FocusEvent) {
      if (fileMenuContainer.current && event.target instanceof Node && !fileMenuContainer.current.contains(event.target)) {
        setFileMenuOpen(false);
      }
    }
    function onKeyDown(event: globalThis.KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        closeFileMenu(true);
      }
    }
    function onBlur() {
      setFileMenuOpen(false);
    }
    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("focusin", onFocusIn, true);
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("blur", onBlur);
    return () => {
      stopBus();
      window.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("focusin", onFocusIn, true);
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("blur", onBlur);
    };
  }, [fileMenuOpen, closeFileMenu]);

  useLayoutEffect(() => {
    const dialog = ocrDialog.current;
    if (ocrOpen && dialog && !dialog.open) {
      dismissOtherMenus("ocr-dialog");
      dialog.showModal();
    }
  }, [ocrOpen]);

  function closeOcr() {
    if (ocrDialog.current?.open) ocrDialog.current.close();
    setOcrOpen(false);
    requestAnimationFrame(() => ocrButton.current?.focus());
  }

  function requestCloseOcr() {
    if (ocrGuard.current && !ocrGuard.current()) return;
    closeOcr();
  }

  const transition = useRef(false);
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
    if (fileMenuOpen) closeFileMenu(true);
    if (transition.current || !note.draft) return;
    await note.save(true, undefined, true);
  }

  async function exportNote() {
    if (!texExport || !note.draft) return;
    closeFileMenu(true);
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
    dismissOtherMenus("new-note");
    setFileMenuOpen(false);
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
    dismissOtherMenus("panel-toggle");
    setFileMenuOpen(false);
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
      if (event.defaultPrevented || event.isComposing || event.shiftKey || event.altKey || event.metaKey
          || document.querySelector("dialog[open]") || (event.target instanceof Element &&
          event.target.closest("input,textarea,select,[contenteditable=true],.cm-editor"))) return;
      if (!event.ctrlKey && event.key === "F2") {
        if (!active || busy || (event.target instanceof Element && event.target.closest('[role="tree"]'))) return;
        event.preventDefault();
        if (!event.repeat) setRenameActiveRequest((previous) => previous + 1);
        return;
      }
      if (!event.ctrlKey) return;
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
    setFileMenuOpen(false);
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
    setFileMenuOpen(false);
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
        <div className="header-leading">
          <button
            type="button"
            ref={libraryToggle}
            className="sidebar-toggle"
            aria-label="Biblioteka"
            aria-keyshortcuts="Control+b"
            title={libraryVisible ? "Zwiń bibliotekę (Ctrl+B)" : "Rozwiń bibliotekę (Ctrl+B)"}
            aria-controls="library-panel"
            aria-expanded={libraryVisible}
            onClick={() => showOrHide("library")}
          >
            <PanelLeft size={18} aria-hidden="true" />
          </button>
          <h1><span className="brand-mark" aria-hidden="true">∑</span>MathNotes</h1>
        </div>
        <div className="toolbar">
          <div className="file-menu" ref={fileMenuContainer} onKeyDown={(event) => {
            if (!fileMenuOpen) return;
            if (["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) {
              event.preventDefault();
              const buttons = Array.from(fileMenuContainer.current?.querySelectorAll<HTMLButtonElement>(".file-menu-content button:not(:disabled)") ?? []);
              if (!buttons.length) return;
              const currentIndex = buttons.indexOf(document.activeElement as HTMLButtonElement);
              const nextIndex = event.key === "Home"
                ? 0
                : event.key === "End"
                  ? buttons.length - 1
                  : currentIndex === -1
                    ? 0
                    : (currentIndex + (event.key === "ArrowDown" ? 1 : -1) + buttons.length) % buttons.length;
              buttons[nextIndex]?.focus();
            }
          }}>
            <button
              type="button"
              ref={fileMenuTrigger}
              className="file-menu-trigger"
              aria-haspopup="menu"
              aria-expanded={fileMenuOpen}
              aria-controls="file-menu-content"
              onClick={() => setFileMenuOpen((open) => !open)}
            >
              Plik
            </button>
            {fileMenuOpen && (
              <div id="file-menu-content" className="file-menu-content" role="group" aria-label="Menu Plik">
                <button type="button" disabled={!note.draft || busy} onClick={() => void manualSave()}>
                  <Save size={16} aria-hidden="true" /> Zapisz <kbd>Ctrl+S</kbd>
                </button>
                {texExport && <button type="button" disabled={!note.draft || busy} onClick={() => void exportNote()}>
                  <Download size={16} aria-hidden="true" /> Eksportuj do .tex
                </button>}
              </div>
            )}
          </div>
          <button type="button" ref={ocrButton} disabled={busy} onClick={() => {
            setFileMenuOpen(false);
            dismissOtherMenus("ocr-dialog");
            setOcrOpen(true);
          }}>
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
          </header>
          <div className="panel-content">
            <LibraryList library={library} selectedId={active?.id} refresh={refresh} searchRevision={searchRevision}
              createRequest={createRequest} renameActiveRequest={renameActiveRequest} locked={busy} onFolders={setFolders} onLibraryError={setLibraryError}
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
                  library={library}
                  locked={busy}
                  compiler={compiler}
                  registerCompileStop={registerCompileStop}
                  onRestore={async (revisionId) => Boolean(await runTransition(() => note.restore(revisionId)))}
                />
              </Suspense>
            ) : pdfDocument && pdf ? (
              <Suspense fallback={<p role="status">Wczytywanie czytnika PDF…</p>}>
                <PdfReader key={pdfDocument.id} document={pdfDocument} range={pdf.library} reading={pdf.reading} index={pdf.index}
                  registerFlush={registerReaderFlush} />
              </Suspense>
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
      {ocrOpen && <dialog
        ref={ocrDialog}
        className="ocr-dialog"
        aria-labelledby="ocr-title"
        onPointerDown={(event) => { ocrBackdropDown.current = event.target === ocrDialog.current; }}
        onClick={(event) => {
          if (ocrBackdropDown.current && event.target === ocrDialog.current) requestCloseOcr();
          ocrBackdropDown.current = false;
        }}
        onCancel={(event) => {
          event.preventDefault();
          requestCloseOcr();
        }}
        onKeyDown={(event) => {
          if (event.key === "Escape" && !event.defaultPrevented) {
            event.preventDefault();
            requestCloseOcr();
          }
        }}
      >
        <header className="ocr-dialog-header">
          <h2 id="ocr-title">Transkrypcja zdjęcia</h2>
          <button
            type="button"
            className="ocr-close-btn"
            aria-label="Zamknij okno transkrypcji"
            title="Zamknij (Esc)"
            onClick={requestCloseOcr}
          >
            <X size={18} aria-hidden="true" />
          </button>
        </header>
        <div className="ocr-dialog-body">
          <Suspense fallback={<p role="status">Wczytywanie transkrypcji…</p>}>
            <OcrWorkspace onClose={closeOcr} registerCloseGuard={registerOcrGuard} nativePort={ocrPrepare} onExport={texExport &&
              ((input) => texExport.exportTex({ ...input, source: standaloneTex(input.source) }))} />
          </Suspense>
        </div>
      </dialog>}
    </div>
  );
}
