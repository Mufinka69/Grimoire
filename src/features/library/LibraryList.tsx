import { useEffect, useRef, useState, type FormEvent } from "react";
import { ChevronRight, FilePlus2, FileText, Folder as FolderIcon, FolderPlus, Import, Search } from "lucide-react";
import { LIBRARY_PAGE_SIZE, type Folder, type LibraryItem, type LibraryPort, type Note } from "../../platform/contracts/library";
import { libraryMessage } from "../editor/useNoteDraft";
import { folderPath } from "./folderPath";

type LibraryState =
  | { status: "loading" }
  | { status: "failed"; message: string; canRetry: boolean }
  | { status: "ready"; items: readonly LibraryItem[]; more: boolean };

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

async function listFolders(library: LibraryPort) {
  const folders: Folder[] = [];
  for (let offset = 0;; offset += LIBRARY_PAGE_SIZE) {
    const page = await library.listFolders(offset);
    folders.push(...page);
    if (page.length < LIBRARY_PAGE_SIZE) return folders;
  }
}

async function listItems(library: LibraryPort, query: string, count: number) {
  const items: LibraryItem[] = [];
  for (let offset = 0; offset < count; offset += LIBRARY_PAGE_SIZE) {
    const page = await (query ? library.search(query, offset) : library.list(offset));
    items.push(...page);
    if (page.length < LIBRARY_PAGE_SIZE) return { items, more: false };
  }
  return { items, more: true };
}

interface LibraryListProps {
  library: LibraryPort;
  selectedId: string | undefined;
  refresh: number;
  createRequest: number;
  locked: boolean;
  onSelect(item: LibraryItem): void;
  onCreate(title: string, folderId: string | null): Promise<Note | undefined>;
  onFolders(folders: readonly Folder[]): void;
  onLibraryError?(message: string): void;
  onImportPdf?(folderId: string | null): void;
  onCancelImport?(): void;
}

export function LibraryList({ library, selectedId, refresh, createRequest, locked, onSelect, onCreate, onFolders, onLibraryError, onImportPdf, onCancelImport }: LibraryListProps) {
  const [state, setState] = useState<LibraryState>({ status: "loading" });
  const [attempt, setAttempt] = useState(0);
  const [folder, setFolder] = useState<string | null>(null);
  const [folders, setFolders] = useState<readonly Folder[]>([]);
  const [query, setQuery] = useState("");
  const [count, setCount] = useState(LIBRARY_PAGE_SIZE);
  const [form, setForm] = useState<"note" | "folder" | "move">();
  const [title, setTitle] = useState("");
  const [destination, setDestination] = useState("");
  const [searchIssue, setSearchIssue] = useState("");
  const [folderIssue, setFolderIssue] = useState("");
  const [folderAttempt, setFolderAttempt] = useState(0);
  const [issue, setIssue] = useState("");
  const [working, setWorking] = useState(false);
  const content = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (createRequest === 0) return;
    setIssue("");
    setTitle("");
    setForm("note");
  }, [createRequest]);

  useEffect(() => {
    let current = true;
    const search = query.trim();
    setSearchIssue("");
    const timer = window.setTimeout(() => {
      listItems(library, search, count).then(
        (result) => {
          if (!current) return;
          setState({ status: "ready", ...result });
          onLibraryError?.("");
        },
        (error: unknown) => {
          if (!current) return;
          if (!search) {
            const failure = libraryFailure(error);
            setState(failure);
            if (failure.status === "failed") onLibraryError?.(failure.message);
          } else {
            setState({ status: "ready", items: [], more: false });
            setSearchIssue(libraryMessage(error, "Nie udało się przeszukać biblioteki."));
          }
        },
      );
    }, search ? 180 : 0);
    return () => {
      current = false;
      window.clearTimeout(timer);
    };
  }, [library, attempt, refresh, query, count, onLibraryError]);

  useEffect(() => {
    let current = true;
    listFolders(library).then(
      (entries) => {
        if (current) {
          setFolderIssue("");
          setFolders(entries);
          onFolders(entries);
        }
      },
      (error: unknown) => {
        if (current) setFolderIssue(libraryMessage(error, "Nie udało się wczytać folderów."));
      },
    );
    return () => { current = false; };
  }, [library, attempt, folderAttempt, onFolders]);

  function retry() {
    content.current?.focus();
    setState({ status: "loading" });
    setAttempt((previous) => previous + 1);
  }

  function goToFolder(id: string | null) {
    setQuery("");
    setFolder(id);
    setForm(undefined);
    setIssue("");
  }

  function showForm(kind: typeof form) {
    setIssue("");
    setTitle("");
    setDestination(folders.find(({ id }) => id === folder)?.parentId ?? "");
    setForm(kind);
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (working || locked) return;
    setIssue("");
    setWorking(true);
    try {
      if (form === "note") {
        const created = await onCreate(title, folder);
        if (!created) return;
        setQuery("");
      } else if (form === "folder") {
        const created = await library.createFolder({ title, parentId: folder });
        goToFolder(created.id);
      } else if (form === "move" && folder !== null) {
        await library.moveFolder({ folderId: folder, parentId: destination || null });
      }
      setForm(undefined);
      setAttempt((previous) => previous + 1);
    } catch (error) {
      setIssue(libraryMessage(error, "Nie udało się wykonać operacji."));
    } finally {
      setWorking(false);
    }
  }

  const searching = Boolean(query.trim());
  const visibleItems = state.status === "ready"
    ? state.items.filter((item) => searching || (item.folderId ?? null) === folder)
    : [];
  const children = folders.filter((entry) => entry.parentId === folder);
  const parent = folders.find((entry) => entry.id === folder)?.parentId ?? null;

  return (
    <div ref={content} role="group" aria-label="Pozycje biblioteki" tabIndex={-1} className="library-content">
      {state.status === "loading" && <p role="status">Wczytywanie biblioteki…</p>}
      {state.status === "failed" && (
        <>
          <p role="alert">{state.message}</p>
          {state.canRetry && <button type="button" onClick={retry}>Spróbuj ponownie</button>}
        </>
      )}
      {state.status === "ready" && (
        <>
          {folderIssue && (
            <div>
              <p role="alert">{folderIssue}</p>
              <button type="button" onClick={() => {
                content.current?.focus();
                setFolderIssue("");
                setFolderAttempt((previous) => previous + 1);
              }}>Ponów wczytywanie folderów</button>
            </div>
          )}
          <label className="library-search">
            <Search size={16} aria-hidden="true" />
            <input type="search" aria-label="Szukaj w bibliotece" placeholder="Szukaj w bibliotece" value={query} maxLength={240} onChange={(event) => {
              setQuery(event.target.value);
              setCount(LIBRARY_PAGE_SIZE);
            }} />
          </label>
          <div className="library-actions">
            <button type="button" className="primary-button" disabled={locked || working} onClick={() => showForm("note")}>
              <FilePlus2 size={16} aria-hidden="true" /> Nowa notatka
            </button>
            <button type="button" disabled={working} title="Nowy folder" aria-label="Nowy folder" onClick={() => showForm("folder")}>
              <FolderPlus size={17} aria-hidden="true" />
            </button>
          </div>
          {onImportPdf && <div className="library-actions">
            {onCancelImport ? <button type="button" onClick={onCancelImport}>Anuluj import PDF</button> : (
              <button type="button" disabled={locked || working} onClick={() => onImportPdf(folder)}>
                <Import size={16} aria-hidden="true" /> Importuj PDF
              </button>
            )}
          </div>}
          {form && (
            <form className="library-form" onSubmit={(event) => void submit(event)}>
              {form === "move" ? (
                <label>Folder docelowy
                  <select value={destination} onChange={(event) => setDestination(event.target.value)}>
                    <option value="">Biblioteka główna</option>
                    {folders.filter((entry) => entry.id !== folder).map((entry) => (
                      <option key={entry.id} value={entry.id}>{folderPath(entry.id, folders)}</option>
                    ))}
                  </select>
                </label>
              ) : (
                <label>{form === "folder" ? "Nazwa folderu" : "Tytuł nowej notatki"}
                  <input autoFocus required maxLength={240} value={title} onChange={(event) => setTitle(event.target.value)} />
                </label>
              )}
              {issue && <p role="alert">{issue}</p>}
              <div className="editor-actions">
                <button type="submit" disabled={working || locked || (form !== "move" && !title.trim())}>
                  {form === "move" ? "Przenieś" : "Utwórz"}
                </button>
                <button type="button" disabled={working} onClick={() => setForm(undefined)}>Anuluj</button>
              </div>
            </form>
          )}
          {!searching && (
            <nav className="folder-nav" aria-label="Foldery biblioteki">
              <div className="folder-heading">
                <strong>{folderPath(folder, folders)}</strong>
                {folder !== null && <button type="button" onClick={() => goToFolder(parent)}>W górę</button>}
              </div>
              {children.map((entry) => (
                <button type="button" className="folder-entry" key={entry.id} onClick={() => goToFolder(entry.id)}>
                  <FolderIcon size={16} aria-hidden="true" /> <span>{entry.title}</span><ChevronRight size={14} aria-hidden="true" />
                </button>
              ))}
              {folder !== null && <button type="button" className="move-folder" onClick={() => showForm("move")}>Przenieś folder</button>}
            </nav>
          )}
          {searchIssue && <p role="alert">{searchIssue}</p>}
          {!searchIssue && visibleItems.length === 0 && <p>{searching ? "Brak wyników wyszukiwania." : folder === null ? "Brak pozycji w bibliotece głównej." : "Brak pozycji w tym folderze."}</p>}
          <ul className="library-list">
            {visibleItems.map((item) => (
              <li key={item.id}>
                <button type="button" disabled={locked} aria-current={selectedId === item.id || undefined} onClick={() => onSelect(item)}>
                  <span className="document-mark" aria-hidden="true">{item.kind === "note" ? <FileText size={17} /> : "PDF"}</span>
                  <span className="library-item-label">
                    <strong>{item.title}</strong>
                    <small>{searching ? folderPath(item.folderId, folders) : item.kind === "note" ? "Notatka LaTeX" : "PDF"}</small>
                  </span>
                </button>
              </li>
            ))}
          </ul>
          {state.more && <button type="button" onClick={() => setCount(count + LIBRARY_PAGE_SIZE)}>Pokaż więcej pozycji</button>}
        </>
      )}
    </div>
  );
}
