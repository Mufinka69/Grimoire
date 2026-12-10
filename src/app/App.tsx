import { lazy, Suspense, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import { flushSync } from "react-dom";
import { LibraryList } from "../features/library/LibraryList";
import { PanelSeparator } from "../features/workspace/PanelSeparator";
import { useWorkspaceWidth } from "../features/workspace/useWorkspaceWidth";
import { BookOpen, FilePlus2, FileText, MessageSquare, Save } from "lucide-react";
import { libraryMessage, useNoteDraft } from "../features/editor/useNoteDraft";
import { folderPath } from "../features/library/folderPath";
import type { DesktopLifecyclePort, Folder, LibraryItem, LibraryPort, Note } from "../platform/contracts/library";
import "../App.css";

const NoteWorkspace = lazy(() => import("../features/editor/NoteWorkspace").then((module) => ({ default: module.NoteWorkspace })));

interface AppProps {
  library: LibraryPort;
  nativeAvailable: boolean;
  desktopLifecycle?: DesktopLifecyclePort;
}

type Panel = "library" | "chat";
type FocusTarget = Panel | "library-toggle" | "chat-toggle" | "document";

const sidePanel = {
  library: { minimum: 176, maximum: 320 },
  chat: { minimum: 224, maximum: 384 },
};

export default function App({ library, nativeAvailable, desktopLifecycle }: AppProps) {
  const [active, setActive] = useState<LibraryItem>();
  const [folders, setFolders] = useState<readonly Folder[]>([]);
  const [createRequest, setCreateRequest] = useState(0);
  const [refresh, setRefresh] = useState(0);
  const [busy, setBusy] = useState(false);
  const [operationError, setOperationError] = useState("");
  const transition = useRef(false);
  const fileMenu = useRef<HTMLDetailsElement>(null);
  const note = useNoteDraft(library, (saved) => {
    setActive(saved);
    setRefresh((previous) => previous + 1);
  });
  const commands = useRef({ flush: note.flush, blocksClose: note.blocksClose, manualSave });
  useLayoutEffect(() => {
    commands.current = { flush: note.flush, blocksClose: note.blocksClose, manualSave };
  });

  useEffect(() => {
    function keyboardSave(event: globalThis.KeyboardEvent) {
      if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "s") {
        event.preventDefault();
        if (!event.repeat) void commands.current.manualSave();
      }
    }
    function beforeUnload(event: BeforeUnloadEvent) {
      if (!transition.current && !commands.current.blocksClose()) return;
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

  const [widePanels, setWidePanels] = useState({ library: true, chat: false });
  const [drawer, setDrawer] = useState<Panel>();
  const [widths, setWidths] = useState({ library: 244, chat: 308 });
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
    try {
      return await operation();
    } finally {
      transition.current = false;
      setBusy(false);
    }
  }

  function display(item: LibraryItem, opened?: Note) {
    note.open(opened);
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
      if (!await note.flush()) {
        if (compact) setDrawer(undefined);
        setFocusTarget("document");
        return;
      }
      try {
        const opened = item.kind === "note" ? await library.openNote(item.id) : undefined;
        display(opened ?? item, opened);
      } catch (error) {
        setOperationError(libraryMessage(error, "Nie udało się otworzyć notatki."));
      }
    });
  }

  function createNote(title: string, folderId: string | null) {
    return runTransition(async () => {
      if (!await note.flush()) {
        if (compact) setDrawer(undefined);
        setFocusTarget("document");
        return;
      }
      const created = await library.createNote({ title, folderId });
      display(created, created);
      return created;
    });
  }

  function getPanelMaximum(panel: Panel) {
    return Math.max(sidePanel[panel].minimum, Math.min(sidePanel[panel].maximum, viewportWidth - 48));
  }

  function getPanelWidth(panel: Panel) {
    return Math.min(widths[panel], getPanelMaximum(panel));
  }

  function resizePanel(panel: Panel, width: number) {
    setWidths((previous) => ({ ...previous, [panel]: width }));
  }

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
            </div>
          </details>
          <button type="button" ref={libraryToggle} aria-controls="library-panel" aria-expanded={libraryVisible} onClick={() => showOrHide("library")}>
            <BookOpen size={16} aria-hidden="true" /> Biblioteka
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
            <LibraryList library={library} selectedId={active?.id} refresh={refresh} createRequest={createRequest} locked={busy} onSelect={(item) => void selectItem(item)} onCreate={createNote} onFolders={setFolders} />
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
          <div className={note.draft ? "document-sheet note-sheet" : "document-sheet"}>
            {!active && <span className="empty-note-icon" aria-hidden="true"><FileText size={28} strokeWidth={1.5} /></span>}
            {active && <p className="document-kind">{active.kind === "note" ? folderPath(active.folderId, folders) : "Dokument PDF"}</p>}
            <h2 id="document-title" ref={documentTitle} tabIndex={-1}>{active?.title ?? "Obszar roboczy"}</h2>
            {operationError && <p className="operation-error" role="alert">{operationError}</p>}
            {note.draft ? (
              <Suspense fallback={<p role="status">Wczytywanie edytora…</p>}>
              <NoteWorkspace
                key={note.draft.saved.id}
                controller={note}
                folders={folders}
                library={library}
                locked={busy}
                onRestore={async (revisionId) => Boolean(await runTransition(() => note.restore(revisionId)))}
                onMetadata={async (title, folderId) => Boolean(await runTransition(() => note.save(false, { title, folderId })))}
              />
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
    </div>
  );
}
