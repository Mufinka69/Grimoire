import { Search, Square } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { PdfIndexPort, PdfIndexState, PdfInfo, PdfRangePort, PdfSearchHit } from "../../platform/contracts/pdf";
import { openLocalPdf, type LocalPdf } from "../../platform/pdf/document";
import { indexLocalPdf } from "../../platform/pdf/index";

const SEARCH_PAGE = 100;

interface PdfSearchProps {
  document: PdfInfo;
  range: PdfRangePort;
  index: PdfIndexPort;
  opened: boolean;
  goToPage: (page: number) => void;
}

export function PdfSearch({ document, range, index, opened, goToPage }: PdfSearchProps) {
  const [state, setState] = useState<PdfIndexState | null>(null);
  const [loading, setLoading] = useState(true);
  const [running, setRunning] = useState(false);
  const [indexError, setIndexError] = useState("");
  const [queryInput, setQueryInput] = useState("");
  const [search, setSearch] = useState({ query: "", offset: 0, attempt: 0 });
  const [searching, setSearching] = useState(false);
  const [searchError, setSearchError] = useState("");
  const [results, setResults] = useState<PdfSearchHit[]>([]);
  const inputRef = useRef<HTMLInputElement>(null);
  const indexing = useRef<AbortController | null>(null);
  const hasText = state?.hasText;
  const complete = state?.status === "complete";

  useEffect(() => {
    let active = true;
    void index.status(document.id).then((value) => {
      if (active) setState(value);
    }, () => {
      if (active) setIndexError("Nie udało się odczytać istniejącego indeksu.");
    }).finally(() => { if (active) setLoading(false); });
    return () => { active = false; indexing.current?.abort(); };
  }, [document.id, index]);

  useEffect(() => {
    if (opened) inputRef.current?.focus();
  }, [opened]);

  useEffect(() => {
    if (!search.query) return;
    let active = true;
    let pending = false;
    async function readResults() {
      if (pending) return;
      pending = true;
      try {
        const hits = await index.search(search.query, search.offset, document.id);
        if (active) {
          setResults(hits);
          setSearchError("");
        }
      } catch {
        if (active) setSearchError("Nie udało się wyszukać w książce.");
      } finally {
        pending = false;
        if (active) setSearching(false);
      }
    }
    void readResults();
    const timer = running ? window.setInterval(() => { void readResults(); }, 600) : undefined;
    return () => { active = false; window.clearInterval(timer); };
  }, [document.id, index, running, search]);

  async function startIndex() {
    if (indexing.current) return;
    const controller = new AbortController();
    indexing.current = controller;
    setIndexError("");
    setRunning(true);
    let session: LocalPdf | undefined;
    try {
      session = await openLocalPdf(document, range, controller.signal);
      await indexLocalPdf(index, document.id, session, controller.signal, setState);
    } catch (error) {
      if (!controller.signal.aborted) {
        const code = error && typeof error === "object" && "code" in error ? error.code : "";
        setIndexError(code === "busy"
          ? "Inna książka jest w trakcie indeksowania. Spróbuj ponownie za chwilę."
          : "Indeksowanie zostało przerwane. Możesz wznowić je od zapisanej strony.");
      }
    } finally {
      if (session) await session.close().catch(() => undefined);
      const finalState = await index.status(document.id).catch(() => undefined);
      if (indexing.current === controller) {
        if (finalState !== undefined) setState(finalState);
        indexing.current = null;
        setRunning(false);
      }
    }
  }

  return (
    <aside className="pdf-search-panel" id="pdf-book-search" aria-label="Wyszukiwanie w książce" hidden={!opened}>
      <form className="pdf-search-form" role="search" onSubmit={(event) => {
        event.preventDefault();
        const query = queryInput.trim();
        if (!query) return;
        if (new TextEncoder().encode(query).byteLength > 240) {
          setSearchError("Fraza jest za długa. Wpisz krótszy fragment.");
          return;
        }
        setSearching(true);
        setSearchError("");
        setResults([]);
        setSearch({ query, offset: 0, attempt: search.attempt + 1 });
      }}>
        <label htmlFor="pdf-book-query">Szukaj w książce</label>
        <div>
          <input ref={inputRef} id="pdf-book-query" type="search" placeholder="Wpisz frazę" value={queryInput} maxLength={240}
            onChange={(event) => setQueryInput(event.target.value)} />
          <button type="submit" title="Szukaj" aria-label="Szukaj" disabled={!queryInput.trim()}><Search size={16} aria-hidden="true" /></button>
        </div>
      </form>
      <section className="pdf-index-summary" aria-label="Indeks tekstu">
        <p role="status">{loading ? "Sprawdzanie indeksu…"
          : running ? (state?.pageCount ? `Indeksowanie · ${state.completedPages} z ${state.pageCount} stron` : "Uruchamianie indeksowania…")
            : complete ? (hasText ? "Indeks gotowy" : "Skan bez warstwy tekstowej")
              : state?.completedPages ? `Zapisano indeks do strony ${state.completedPages}` : "Książka czeka na indeksowanie"}</p>
        {running && state?.pageCount ? <progress max={state.pageCount} value={state.completedPages} aria-label="Postęp indeksowania" /> : null}
        {running ? <button type="button" className="pdf-index-action" onClick={() => indexing.current?.abort()}><Square size={13} aria-hidden="true" /> Anuluj indeksowanie</button>
          : !loading && !complete && <button type="button" className="pdf-index-action" onClick={() => void startIndex()}>
            {state?.completedPages ? "Wznów indeksowanie" : "Indeksuj tekst"}
          </button>}
        {indexError && <p className="pdf-error-text" role="alert">{indexError}</p>}
      </section>
      {searchError && <p className="pdf-error-text" role="alert">{searchError}</p>}
      {search.query && !searchError && (
        <div className="pdf-search-results" aria-busy={searching}>
          {searching && <p role="status">Wyszukiwanie…</p>}
          {!searching && results.length === 0 && <p role="status">
            {complete && !hasText ? "Brak tekstu do przeszukania."
              : !complete ? "Brak trafień we fragmencie już zapisanym w indeksie." : "Brak trafień."}
          </p>}
          {results.length > 0 && <ul>
            {results.map((result) => <li key={`${result.documentId}:${result.page}`}>
              <button type="button" onClick={() => goToPage(result.page)}>
                <strong>Strona {result.page}</strong>
                {result.snippet && <span>{result.snippet}</span>}
              </button>
            </li>)}
          </ul>}
          {(search.offset > 0 || results.length === SEARCH_PAGE) && <div className="pdf-result-controls">
            <button type="button" disabled={searching || search.offset === 0} onClick={() => {
              setSearching(true); setSearch({ ...search, offset: Math.max(0, search.offset - SEARCH_PAGE) });
            }}>Poprzednie</button>
            <button type="button" disabled={searching || results.length < SEARCH_PAGE} onClick={() => {
              setSearching(true); setSearch({ ...search, offset: search.offset + SEARCH_PAGE });
            }}>Następne</button>
          </div>}
        </div>
      )}
    </aside>
  );
}
