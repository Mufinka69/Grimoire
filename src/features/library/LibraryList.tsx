import { useEffect, useRef, useState } from "react";
import type { LibraryItem, LibraryPort } from "../../platform/contracts/library";

type LibraryState =
  | { status: "loading" }
  | { status: "failed"; message: string; canRetry: boolean }
  | { status: "ready"; items: readonly LibraryItem[] };

function libraryFailure(error: unknown): LibraryState {
  const code = error && typeof error === "object" && "code" in error ? error.code : undefined;
  switch (code) {
    case "newerSchema":
      return { status: "failed", message: "Profil wymaga nowszej wersji MathNotes. Zaktualizuj aplikację.", canRetry: false };
    case "profileLocked":
      return { status: "failed", message: "Profil jest otwarty w innej instancji MathNotes. Zamknij ją i spróbuj ponownie.", canRetry: true };
    default:
      return { status: "failed", message: "Nie udało się wczytać biblioteki.", canRetry: true };
  }
}

interface LibraryListProps {
  library: LibraryPort;
  selectedId: string | undefined;
  onSelect(item: LibraryItem): void;
}

export function LibraryList({ library, selectedId, onSelect }: LibraryListProps) {
  const [state, setState] = useState<LibraryState>({ status: "loading" });
  const [attempt, setAttempt] = useState(0);
  const content = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let current = true;
    library.list().then(
      (items) => {
        if (current) setState({ status: "ready", items });
      },
      (error: unknown) => {
        if (current) setState(libraryFailure(error));
      },
    );
    return () => {
      current = false;
    };
  }, [library, attempt]);

  function retry() {
    content.current?.focus();
    setState({ status: "loading" });
    setAttempt((previous) => previous + 1);
  }

  return (
    <div ref={content} role="group" aria-label="Pozycje biblioteki" tabIndex={-1}>
      {state.status === "loading" && <p role="status">Wczytywanie biblioteki…</p>}
      {state.status === "failed" && (
        <>
          <p role="alert">{state.message}</p>
          {state.canRetry && <button type="button" onClick={retry}>Spróbuj ponownie</button>}
        </>
      )}
      {state.status === "ready" && (
        state.items.length === 0 ? <p>Biblioteka jest pusta.</p> : (
          <ul className="library-list">
            {state.items.map((item) => (
              <li key={item.id}>
                <button type="button" aria-current={selectedId === item.id || undefined} onClick={() => onSelect(item)}>
                  <span className="document-mark" aria-hidden="true">{item.kind === "note" ? "∑" : "PDF"}</span>
                  <span className="library-item-label">
                    <strong>{item.title}</strong>
                    <small>{item.kind === "note" ? "Notatka" : "PDF"}</small>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        )
      )}
    </div>
  );
}
