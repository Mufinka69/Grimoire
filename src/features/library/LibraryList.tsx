import { Fragment, memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type RefObject } from "react";
import { Clock3, FilePlus2, FolderPlus, Import, Search, Settings, Star, Trash2, X } from "lucide-react";
import type { Folder, LibraryItem, LibraryPort, Note, TrashEntry } from "../../platform/contracts/library";
import { pages, parent, treeIndex, type Entry } from "./tree";
import { useIds } from "./preferences";
import { EntryIcon, LibraryTree, type Menu } from "./LibraryTree";
import { LibraryDialog } from "./LibraryMenu";
import { libraryMessage } from "../editor/useNoteDraft";


type LibraryState =
  | { status: "loading" }
  | { status: "failed"; message: string; canRetry: boolean }
  | { status: "ready"; items: readonly LibraryItem[] };

function libraryFailure(error: unknown): LibraryState {
  const code = error && typeof error === "object" && "code" in error ? error.code : undefined;
  const detail = error && typeof error === "object" && "message" in error && typeof error.message === "string"
    ? error.message.trim()
    : "";
  switch (code) {
    case "newerSchema":
      return { status: "failed", message: "Profil wymaga nowszej wersji MathNotes. Zaktualizuj aplikację.", canRetry: false };
    case "profileLocked":
      return { status: "failed", message: "Profil jest otwarty w innej instancji MathNotes. Zamknij ją i spróbuj ponownie.", canRetry: true };
    case "invalidSchema":
      return {
        status: "failed",
        message: detail || "Schemat lokalnego profilu MathNotes jest niezgodny lub uszkodzony.",
        canRetry: false,
      };
    case "unsafePath":
      return {
        status: "failed",
        message: detail || "Katalog lub plik lokalnego profilu MathNotes ma nieprawidłowe uprawnienia.",
        canRetry: false,
      };
    case "profileUnavailable":
      return {
        status: "failed",
        message: detail || "Nie można otworzyć lokalnego profilu MathNotes.",
        canRetry: true,
      };
    default:
      return { status: "failed", message: "Nie udało się wczytać biblioteki.", canRetry: true };
  }
}

interface LibraryListProps {
  library: LibraryPort;
  titleRef?: RefObject<HTMLHeadingElement | null>;
  selectedId: string | undefined;
  refresh: number;
  searchRevision: number;
  createRequest: number;
  searchRequest?: number;
  renameActiveRequest?: number;
  locked: boolean;
  onSelect(item: LibraryItem): void;
  onCreate(title: string, folderId: string | null): Promise<Note | undefined>;
  onChangeDocument(item: LibraryItem, patch: { title: string } | { folderId: string | null }): Promise<boolean | undefined>;
  onTrashActive(): Promise<boolean | undefined>;
  onFolders(folders: readonly Folder[]): void;
  onLibraryError?(message: string): void;
  onImportPdf?(folderId: string | null): void;
  onCancelImport?(): void;
}

type Action = "note" | "folder" | "rename" | "delete" | "move" | "settings" | "trash";
const titles = {
  note: "Nowa notatka", folder: "Nowy folder", rename: "Zmień nazwę", delete: "Przenieść do kosza?",
  move: "Przenieś do folderu", settings: "Ustawienia biblioteki", trash: "Kosz",
};

export const LibraryList = memo(function LibraryList({ library, titleRef, selectedId, refresh, searchRevision, createRequest, searchRequest, renameActiveRequest, locked, onSelect, onCreate, onFolders,
  onLibraryError, onImportPdf, onCancelImport, onChangeDocument, onTrashActive }: LibraryListProps) {
  const [state, setState] = useState<LibraryState>({ status: "loading" });
  const [attempt, retry] = useState(0);
  const [folder, setFolder] = useState<string | null>(null);
  const [trailExpanded, setTrailExpanded] = useState(false);
  const [folders, setFolders] = useState<readonly Folder[]>([]);
  const [folderIssue, setFolderIssue] = useState("");
  const [searchOpen, setSearchOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<readonly LibraryItem[]>([]);
  const [issue, setIssue] = useState("");
  const [working, setWorking] = useState(false);
  const [menu, setMenu] = useState<Menu>();
  const [form, setForm] = useState<{ action: Action; entry?: Entry }>();
  const [title, setTitle] = useState("");
  const [destination, setDestination] = useState("");
  const [trash, setTrash] = useState<TrashEntry[]>([]);
  const [open, setOpen] = useIds("expanded");
  const [starred, setStarred] = useIds("favorites");
  const [recent, setRecent] = useIds("recent");
  const [hidden, setHidden] = useIds("hidden");
  const content = useRef<HTMLDivElement>(null);
  const breadcrumbsRef = useRef<HTMLElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const searchToggleRef = useRef<HTMLButtonElement>(null);
  const savedScrollTop = useRef<number | null>(null);
  const restoreScrollPending = useRef(false);
  const busy = working || locked;
  const search = query.trim();
  const index = useMemo(() => treeIndex(folders, state.status === "ready" ? state.items : []), [folders, state]);
  const expanded = useMemo(() => new Set(open), [open]);
  const rows = useMemo(() => search ? index.matches(search, hits) : index.rows(expanded), [index, expanded, search, hits]);
  const trail = useMemo(() => index.trail(folder), [index, folder]);

  useEffect(() => {
    setTrailExpanded(false);
  }, [folder]);

  useLayoutEffect(() => {
    const nav = breadcrumbsRef.current;
    if (nav) nav.scrollLeft = nav.scrollWidth;
  }, [folder, trailExpanded, trail.length]);

  useLayoutEffect(() => {
    if (!searchOpen && restoreScrollPending.current && scrollRef.current && savedScrollTop.current !== null) {
      scrollRef.current.scrollTop = savedScrollTop.current;
      restoreScrollPending.current = false;
      savedScrollTop.current = null;
    }
  }, [searchOpen, search]);

  useEffect(() => {
    if (selectedId) setRecent(ids => [selectedId, ...ids.filter(id => id !== selectedId)].slice(0, 8));
  }, [selectedId, setRecent]);

  useEffect(() => {
    if (createRequest) show("note");
  }, [createRequest]);

  useEffect(() => {
    if (!searchRequest || state.status !== "ready") return;
    if (!searchOpen && scrollRef.current) savedScrollTop.current = scrollRef.current.scrollTop;
    setSearchOpen(true);
    requestAnimationFrame(() => {
      searchInputRef.current?.focus();
      searchInputRef.current?.select();
    });
  }, [searchRequest, state.status]);

  useEffect(() => {
    if (!renameActiveRequest || !selectedId) return;
    const entry = index.byId.get(selectedId);
    if (entry && entry.kind !== "folder") show("rename", entry);
  }, [renameActiveRequest]);

  useEffect(() => {
    let current = true;
    pages(offset => library.list(offset), () => current).then(items => {
      if (!current) return;
      setState({ status: "ready", items });
      onLibraryError?.("");
    }, error => {
      if (!current) return;
      const failure = libraryFailure(error);
      setState(failure);
      if (failure.status === "failed") onLibraryError?.(failure.message);
    });
    return () => { current = false; };
  }, [library, refresh, attempt, onLibraryError]);

  useEffect(() => {
    let current = true;
    pages(offset => library.listFolders(offset), () => current).then(entries => {
      if (!current) return;
      setFolderIssue("");
      setFolders(entries);
      onFolders(entries);
    }, error => {
      if (current) setFolderIssue(libraryMessage(error, "Nie udało się wczytać folderów."));
    });
    return () => { current = false; };
  }, [library, attempt, onFolders]);

  useEffect(() => {
    if (!search) return;
    let current = true;
    const timer = setTimeout(() => {
      pages(offset => library.search(search, offset), () => current).then(items => {
        if (current) setHits(items);
      }, error => {
        if (current) setIssue(libraryMessage(error, "Nie udało się wyszukać."));
      });
    }, 140);
    return () => { clearTimeout(timer); current = false; };
  }, [library, search, refresh, attempt, searchRevision]);

  function openSearch() {
    if (state.status !== "ready") return;
    if (!searchOpen && scrollRef.current) savedScrollTop.current = scrollRef.current.scrollTop;
    setSearchOpen(true);
    requestAnimationFrame(() => {
      searchInputRef.current?.focus();
      searchInputRef.current?.select();
    });
  }

  function closeSearch(restoreFocus = false) {
    setIssue("");
    setQuery("");
    setHits([]);
    if (savedScrollTop.current !== null) restoreScrollPending.current = true;
    setSearchOpen(false);
    if (restoreFocus) requestAnimationFrame(() => searchToggleRef.current?.focus());
  }

  function toggleSearch() {
    if (searchOpen) closeSearch(true);
    else openSearch();
  }

  function filter(text: string) {
    setIssue("");
    if (!search && text.trim() && savedScrollTop.current === null && scrollRef.current) {
      savedScrollTop.current = scrollRef.current.scrollTop;
    }
    if (search !== text.trim()) setHits([]);
    setQuery(text);
  }

  function show(action: Action, entry?: Entry) {
    setMenu(undefined);
    setIssue("");
    setTitle(action === "rename" ? entry!.title : "");
    setDestination(action === "move" ? parent(entry!) ?? "" : folder ?? "");
    setForm({ action, entry });
  }

  function closeMenu(restoreFocus = true) {
    if (working) return;
    const trigger = menu?.trigger;
    setMenu(undefined);
    if (restoreFocus && trigger?.isConnected) trigger.focus();
  }

  function closeForm(restoreFocus = true) {
    if (working) return;
    const trigger = menu?.trigger;
    setIssue("");
    setForm(undefined);
    if (restoreFocus && trigger?.isConnected) trigger.focus();
  }

  function ensureExpanded(ids: Iterable<string>) {
    const missing = [...ids].filter(id => !expanded.has(id));
    if (missing.length) setOpen(old => [...new Set([...old, ...missing])]);
  }

  function reveal(id: string | null) {
    setFolder(id);
    if (id) ensureExpanded(index.ancestors(id));
  }

  function selectFolderOnly(id: string | null, revealFromSearch = false) {
    if (busy) return;
    setFolder(id);
    if (id && revealFromSearch) ensureExpanded(index.ancestors(id));
    if (search) closeSearch(false);
  }

  function toggleExpand(id: string) {
    if (busy) return;
    setOpen(ids => ids.includes(id) ? ids.filter(other => other !== id) : [...ids, id]);
  }

  function openDocument(entry: LibraryItem) {
    if (busy) return;
    const folderId = parent(entry);
    setFolder(folderId);
    if (folderId) ensureExpanded(index.ancestors(folderId));
    onSelect(entry);
    if (search) closeSearch(false);
  }

  function activateShortcut(entry: Entry) {
    if (entry.kind === "folder") selectFolderOnly(entry.id, true);
    else openDocument(entry);
  }

  function validate(entry: Entry | undefined, name: string, to: string | null) {
    if (!name.trim() || new TextEncoder().encode(name.trim()).length > 240 || /[\u0000-\u001f\u007f-\u009f]/u.test(name.trim())) {
      throw new Error("Podaj nazwę bez znaków sterujących, do 240 bajtów UTF-8.");
    }
    if (entry?.kind === "folder" && index.ancestors(to).has(entry.id)) {
      throw new Error("Nie można przenieść folderu do niego samego ani do jego podfolderu.");
    }
    if (index.children.get(to)?.some(other => other.id !== entry?.id && other.title === name.trim())) {
      throw new Error("Ta nazwa jest już używana w folderze. Wybierz inną.");
    }
  }

  async function perform(task: () => Promise<void>, keepOpen = false) {
    if (busy) return;
    setWorking(true);
    setIssue("");
    try {
      await task();
      if (!keepOpen) {
        setForm(undefined);
        filter("");
      }
      retry(n => n + 1);
    } catch (error) {
      setIssue(libraryMessage(error, "Nie udało się wykonać operacji."));
    } finally { setWorking(false); }
  }

  async function change(entry: Entry, name: string, to: string | null) {
    validate(entry, name, to);
    if (entry.kind === "folder") {
      if (parent(entry) !== to) await library.moveFolder({ folderId: entry.id, parentId: to });
      else await library.renameFolder(entry.id, name);
    } else if (!await onChangeDocument(entry, parent(entry) !== to ? { folderId: to } : { title: name })) {
      throw new Error("Nie zmieniono dokumentu. Sprawdź stan zapisu.");
    }
    reveal(to);
  }

  async function submit() {
    if (!form) return;
    const { entry, action } = form;
    const target = destination || null;
    if (action === "folder" || action === "note") {
      validate(undefined, title, target);
      if (action === "folder") {
        const created = await library.createFolder({ title, parentId: target });
        reveal(target);
        setFolder(created.id);
        setOpen(ids => [...new Set([...ids, created.id])]);
      } else {
        if (!await onCreate(title, target)) throw new Error("Sprawdź zapis bieżącego dokumentu.");
        reveal(target);
      }
    } else if (entry && action === "delete") {
      if (entry.id === selectedId) {
        if (!await onTrashActive()) throw new Error("Nie usunięto dokumentu. Sprawdź stan zapisu.");
      } else await library.setTrashed({ kind: entry.kind, id: entry.id, trashed: true });
      if (entry.id === folder) setFolder(parent(entry));
      setOpen(ids => ids.filter(id => id !== entry.id));
    } else if (entry) {
      await change(entry, action === "rename" ? title : entry.title, action === "move" ? target : parent(entry));
    }
  }

  function shortcutSection(label: string, ids: string[], key: string) {
    if (hidden.includes(key)) return null;
    const entries = ids.map(id => index.byId.get(id)).filter((entry): entry is Entry => !!entry);
    return <details className="shortcuts" open aria-label={label}>
      <summary>{key === "recent" ? <Clock3 size={14} /> : <Star size={14} />} {label}</summary>
      {!entries.length && <small>{key === "recent" ? "Otwórz pierwszy dokument" : "Dodaj z menu pozycji"}</small>}
      {entries.map(entry => <button key={entry.id} type="button" disabled={busy} title={index.path(parent(entry)) + " / " + entry.title}
        aria-current={entry.id === selectedId || undefined} onClick={() => activateShortcut(entry)}
        onContextMenu={event => {
          event.preventDefault();
          setMenu({ entry, x: event.clientX, y: event.clientY, trigger: event.currentTarget });
        }}><EntryIcon entry={entry} /><span>{entry.title}</span></button>)}
    </details>;
  }

  function reload() {
    content.current?.focus();
    retry(n => n + 1);
  }
  const kindName = { folder: "Folder", pdf: "PDF", note: "Notatka LaTeX" };
  const action = form?.action;
  const entry = form?.entry;
  const menuItem = menu?.entry;
  const collapseMiddle = trail.length > 2 && !trailExpanded;
  const visibleTrail = collapseMiddle ? trail.slice(-2) : trail;
  const hiddenTrail = collapseMiddle ? trail.slice(0, -2) : [];
  const fullTrailLabel = trail.length ? `Biblioteka / ${trail.map(item => item.title).join(" / ")}` : "Biblioteka";

  return <div
    ref={content}
    role="group"
    aria-label="Pozycje biblioteki"
    tabIndex={-1}
    className="library-content"
    onKeyDown={event => {
      if (event.key === "Escape" && searchOpen && !event.defaultPrevented && !menu && !form
          && !document.querySelector("dialog[open], .file-menu-content")) {
        event.preventDefault();
        event.stopPropagation();
        closeSearch(true);
      }
    }}
  >
    <header className="library-header">
      <h2 id="library-title" ref={titleRef} tabIndex={-1}>Biblioteka</h2>
      {state.status === "ready" && (
        <div className="library-header-actions" role="toolbar" aria-label="Akcje biblioteki">
          <button
            ref={searchToggleRef}
            type="button"
            className="library-icon-btn"
            aria-label="Szukaj — Ctrl+P"
            aria-keyshortcuts="Control+p"
            aria-expanded={searchOpen}
            aria-controls="library-search-box"
            data-tooltip="Szukaj — Ctrl+P"
            onClick={toggleSearch}
          >
            <Search size={15} aria-hidden="true" />
          </button>
          <button
            type="button"
            className="library-icon-btn"
            disabled={busy}
            aria-label="Nowa notatka"
            data-tooltip="Nowa notatka"
            onClick={() => show("note")}
          >
            <FilePlus2 size={15} aria-hidden="true" />
          </button>
          <button
            type="button"
            className="library-icon-btn"
            disabled={busy}
            aria-label="Nowy folder"
            data-tooltip="Nowy folder"
            onClick={() => show("folder")}
          >
            <FolderPlus size={15} aria-hidden="true" />
          </button>
          {onImportPdf && !onCancelImport && (
            <button
              type="button"
              className="library-icon-btn"
              disabled={busy}
              aria-label="Importuj dokument"
              data-tooltip="Importuj dokument"
              onClick={() => onImportPdf(folder)}
            >
              <Import size={15} aria-hidden="true" />
            </button>
          )}
        </div>
      )}
    </header>
    {state.status === "loading" && <p role="status">Wczytywanie biblioteki…</p>}
    {state.status === "failed" && <>
      <p role="alert">{state.message}</p>
      {state.canRetry && <button type="button" onClick={reload}>Spróbuj ponownie</button>}
    </>}
    {state.status === "ready" && <>
      {onCancelImport && (
        <div className="library-import-cancel">
          <button type="button" onClick={onCancelImport}>Anuluj import PDF</button>
        </div>
      )}
      {searchOpen && (
        <div id="library-search-box" className="library-search">
          <Search size={14} aria-hidden="true" />
          <input
            ref={searchInputRef}
            type="search"
            aria-label="Szukaj w bibliotece"
            aria-keyshortcuts="Control+p"
            placeholder="Szukaj w bibliotece…"
            maxLength={240}
            value={query}
            onChange={event => filter(event.target.value)}
            onKeyDown={event => {
              if (event.key === "Escape") {
                if (menu || form || document.querySelector("dialog[open], .file-menu-content")) return;
                event.preventDefault();
                event.stopPropagation();
                closeSearch(true);
                return;
              }
              if (event.key === "Enter" && rows[0] && search && !event.nativeEvent.isComposing) activateShortcut(rows[0].entry);
              if (event.key === "ArrowDown") {
                event.preventDefault();
                content.current?.querySelector<HTMLButtonElement>('[role="treeitem"]')?.focus();
              }
            }}
          />
          <button
            type="button"
            className="library-search-close"
            aria-label="Zamknij wyszukiwarkę"
            title="Zamknij (Esc)"
            onClick={() => closeSearch(true)}
          >
            <X size={13} aria-hidden="true" />
          </button>
        </div>
      )}
      <nav ref={breadcrumbsRef} className="library-breadcrumbs" aria-label="Ścieżka folderu" title={fullTrailLabel}>
        <button
          type="button"
          className="breadcrumb-item"
          data-folder=""
          aria-label="Przejdź do: Biblioteka"
          aria-current={folder === null ? "location" : undefined}
          title="Biblioteka główna"
          onClick={() => selectFolderOnly(null)}
        >
          Biblioteka
        </button>
        {collapseMiddle && (
          <>
            <span className="breadcrumb-sep" aria-hidden="true">/</span>
            <button
              type="button"
              className="breadcrumb-item breadcrumb-ellipsis"
              aria-label="Pokaż pełną ścieżkę"
              title={hiddenTrail.map(item => item.title).join(" / ")}
              onClick={() => setTrailExpanded(true)}
            >
              …
            </button>
          </>
        )}
        {visibleTrail.map((item, idx) => {
          const isCurrent = idx === visibleTrail.length - 1;
          return <Fragment key={item.id}>
            <span className="breadcrumb-sep" aria-hidden="true">/</span>
            <button
              type="button"
              className="breadcrumb-item"
              data-folder={item.id}
              aria-label={"Przejdź do folderu " + item.title}
              aria-current={isCurrent ? "location" : undefined}
              title={index.path(item.id)}
              onClick={() => selectFolderOnly(item.id)}
            >
              {item.title}
            </button>
          </Fragment>;
        })}
      </nav>
      <div ref={scrollRef} className="library-scroll" onScroll={() => { if (menu) closeMenu(false); }}>
        {folderIssue && <><p role="alert">{folderIssue}</p><button type="button" onClick={reload}>Ponów wczytywanie folderów</button></>}
        {issue && !form && <p role="alert">{issue}</p>}
        <LibraryTree rows={rows} current={folder} active={selectedId} search={!!search} busy={busy} expanded={expanded}
          starred={starred} path={item => index.path(item.id)}
          onSelectFolder={selectFolderOnly} onToggleExpand={toggleExpand} onOpenDocument={openDocument}
          onMenu={setMenu} onAction={show} onRoot={() => selectFolderOnly(null)}
          onDrop={(item, to) => { if (to !== parent(item)) void perform(() => change(item, item.title, to)); }} />
        {!rows.length && <p>{search ? "Brak wyników wyszukiwania." : "Biblioteka jest pusta."}</p>}
        {!search && shortcutSection("Ulubione", starred, "favorites")}
        {!search && shortcutSection("Ostatnie", recent, "recent")}
      </div>
      <div className="library-footer">
        <button type="button" onClick={() => show("settings")}><Settings size={15} /> Ustawienia</button>
        <button type="button" aria-label="Kosz" title="Kosz" disabled={busy} onClick={() => {
          show("trash");
          void perform(async () => setTrash(await pages(offset => library.listTrash(offset))), true);
        }}><Trash2 size={15} /></button>
      </div>
    </>}
    {menu && menuItem && <LibraryDialog title={menuItem.title} close={closeMenu} menu={menu}>
      <button type="button" role="menuitem" onClick={() => {
        closeMenu(false);
        if (menuItem.kind === "folder") toggleExpand(menuItem.id);
        else openDocument(menuItem);
      }}>{menuItem.kind === "folder" ? (expanded.has(menuItem.id) ? "Zwiń" : "Rozwiń") : "Otwórz"}</button>
      {menuItem.kind === "folder" && <>
        <button type="button" role="menuitem" onClick={() => { show("note"); setDestination(menuItem.id); }}>Nowa notatka</button>
        <button type="button" role="menuitem" onClick={() => { show("folder"); setDestination(menuItem.id); }}>Nowy folder</button>
      </>}
      <button type="button" role="menuitem" onClick={() => show("rename", menuItem)}>Zmień nazwę <kbd>F2</kbd></button>
      <button type="button" role="menuitem" onClick={() => show("move", menuItem)}>Przenieś…</button>
      <button type="button" role="menuitem" onClick={() => {
        setStarred(ids => ids.includes(menuItem.id) ? ids.filter(id => id !== menuItem.id) : [menuItem.id, ...ids]);
        closeMenu(true);
      }}>{starred.includes(menuItem.id) ? "Usuń z ulubionych" : "Dodaj do ulubionych"}</button>
      <button type="button" role="menuitem" className="danger" onClick={() => show("delete", menuItem)}>Usuń <kbd>Del</kbd></button>
    </LibraryDialog>}
    {action && <LibraryDialog title={titles[action]} close={closeForm} locked={working}>
      <form className="library-form" onSubmit={event => { event.preventDefault(); void perform(submit); }}>
        {entry && <p>{kindName[entry.kind]} · {index.path(entry.id)}</p>}
        {action === "delete" && <p>Pozycję można przywrócić z kosza.{entry?.kind === "folder" && " Folder musi być pusty."}</p>}
        {action === "settings" && <>
          {(["favorites", "recent"] as const).map(key => <label key={key} className="section-switch">
            <input type="checkbox" checked={!hidden.includes(key)}
              onChange={() => setHidden(ids => ids.includes(key) ? ids.filter(id => id !== key) : [...ids, key])} />
            {key === "recent" ? "Pokaż ostatnie" : "Pokaż ulubione"}
          </label>)}
          <button type="button" onClick={() => setRecent([])}>Wyczyść ostatnie</button>
          <button type="button" onClick={() => { setOpen([]); setFolder(null); }}>Zwiń wszystkie foldery</button>
          <p>Ctrl+B ukrywa panel, Ctrl+P otwiera wyszukiwanie. W drzewie użyj strzałek, Enter, F2 i Shift+F10.</p>
        </>}
        {action === "trash" && <>
          {!busy && !trash.length && <p>Kosz jest pusty.</p>}
          {trash.map(item => <button key={item.id} type="button" disabled={busy} onClick={() => void perform(async () => {
            await library.setTrashed({ kind: item.kind, id: item.id, trashed: false });
            setTrash(items => items.filter(other => other.id !== item.id));
            reveal(item.folderId ?? null);
          }, true)}>Przywróć · {item.title}<br /><small>{kindName[item.kind]} · {index.path(item.folderId ?? null)}</small></button>)}
        </>}
        {["note","folder","rename"].includes(action) && <label>
          {action === "folder" ? "Nazwa folderu" : action === "note" ? "Tytuł nowej notatki" : "Nowa nazwa"}
          <input type="text" required value={title} maxLength={240} onChange={event => setTitle(event.target.value)} />
        </label>}
        {["note","folder","move"].includes(action) && <label>Folder docelowy
          <select value={destination} onChange={event => setDestination(event.target.value)}>
            <option value="">Biblioteka główna</option>
            {folders.filter(f => entry?.kind !== "folder" || !index.ancestors(f.id).has(entry.id))
              .map(f => <option key={f.id} value={f.id}>{index.path(f.id)}</option>)}
          </select>
        </label>}
        {issue && <p role="alert">{issue}</p>}
        <div className="editor-actions">
          <button type="button" disabled={working} onClick={() => closeForm(true)}>{["trash","settings"].includes(action) ? "Zamknij" : "Anuluj"}</button>
          {!["trash","settings"].includes(action) && <button className={action === "delete" ? "danger" : "confirm"} disabled={busy}
            type="submit">{action === "delete" ? "Przenieś do kosza" : action === "move" ? "Przenieś" : action === "rename" ? "Zapisz" : "Utwórz"}</button>}
        </div>
      </form>
    </LibraryDialog>}
  </div>;
});
