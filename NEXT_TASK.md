# MathNotes · stan przekazania (v10.1-fix · naprawa regresji istniejących baz v8, selekcji binarium launchera i raportowania błędów)

## Gałąź, punkty przywracania i stan Git

- **Gałąź robocza:** `review/v10` (kontynuacja od `4dc9697`; gotowa do **zewnętrznej recenzji v10.1**; **nie scalać do `master` przed odbiorem właściciela**).
- **Główna gałąź produkcyjna:** `master` (odebrany v7, `e1aac572e60467281ad528b0700d42530f0c5584`).
- **Zachowane wcześniejsze gałęzie (niemodyfikowane):**
  - `review/v9` → `d39c3d8432617870f4668c47fe2bb497d49f2d7d` (warunkowo zaakceptowane v9.2)
  - `review/v8` → `e82b4f36996bfc79d13c122c67eb08b62715fb54` (v8.1)
  - `backup/v8-before-claude` → `65ecef86ede788890a119cf5640721e792f1ff22`
  - `backup/v8-before-gemini` → `78e7e1ac90e3261aa378cbeb48de66616231f265`
- **Zatrzymanie implementacji:** Zgodnie z poleceniem po domknięciu `v10.1` dalsza implementacja jest zatrzymana i projekt zostaje przekazany do zewnętrznej recenzji.

## Zadania zakończone w v10.1 (budżet zewnętrznych API = 0 USD, zero prywatnych notatek)

1. **Weryfikacja pełnego przepływu rzeczywistego OCR w natywnym GUI Tauri (`WebKitGTK`):**
   - Natywna próba GUI wykryła krytyczny błąd runtime niewidoczny w testach jednostkowych Rust: `tauri::async_runtime::spawn_blocking` uruchamia blok wewnątrz kontekstu Tokio (`Handle::try_current().is_ok()`), przez co `http_stream::run_async` natychmiast zwracało `ProviderError::Transport` w GUI. Przeniesiono blokujące komendy IPC Ollama na dedykowany wątek OS (`spawn_os_blocking` w [ocr_commands.rs](src-tauri/src/ai/ocr_commands.rs)) i dodano `ai_ollama_status` do ACL ([build.rs](src-tauri/build.rs), [capabilities/default.json](src-tauri/capabilities/default.json)).
   - [tests/desktop/live_ocr_flow.py](tests/desktop/live_ocr_flow.py) zaliczył pełny przepływ w natywnym oknie Tauri: otwarcie widoku OCR → wczytanie i przygotowanie próbki R13 → wykrycie modeli przez zweryfikowany mostek HMAC → manifest → ręczna zgoda → rzeczywista inferencja `qwen3-vl:8b-instruct` → podgląd zdjęcia i wygenerowanego LaTeX (KaTeX) → ręczna korekta PL → natywny eksport `.tex` → anulowanie kolejnej próby z zachowaniem ręcznej korekty. Zrzut: [docs/screenshots/v10_1-live-ocr-gui.png](docs/screenshots/v10_1-live-ocr-gui.png).
2. **Porównanie `qwen3-vl:8b` (Thinking) vs `qwen3-vl:8b-instruct` i pełny pomiar zasobów:**
   - Zweryfikowano oficjalne manifesty `registry.ollama.ai`: `qwen3-vl:8b-instruct` (`6,19 GB / 5,77 GiB`) i `qwen2.5vl:7b` (`5,97 GB / 5,56 GiB`). Za jawną zgodą właściciela pobrano `qwen3-vl:8b-instruct` (`70e58e37beb15464e19aa903dedb2cba828b89c0fb186f75ff2738c7347b96eb`), pozostawiając `qwen3-vl:8b` nietknięty.
   - Na 6 identycznych próbkach syntetycznych (`pl-01`–`pl-06`):
     - **`qwen3-vl:8b-instruct` (JSON Schema + `repeat_penalty=1.15`):** **6/6** poprawnych JSON (`done=stop`), **`0,94–1,77 s`** warm (`6,13 s` cold start — **~66× szybciej**), **0 błędów polskich znaków**, błąd autora `pl-04` zachowany, `illegible` jawnie oznaczony w `pl-03`; VRAM **`8,49–8,85 GiB`** / `15,92 GiB`, GPU `96–100%`, **pełny RAM wszystkich procesów inferencji** `5036 MiB` (`4,92 GiB`, w tym `/usr/lib/ollama/llama-server` `4985,5 MiB`) przy ładowaniu i `2239 MiB` (`2,19 GiB`) w stanie ustalonym.
     - **`qwen3-vl:8b` (Thinking, `format="json"`):** **3/6** poprawnych JSON (`pl-03`, `pl-05`, `pl-06` wyczerpały `6144` tok. na `thinking`), **`51,6–121,7 s`** (śr. `92,9 s`), 2 błędy PL, błąd autora `pl-04` zachowany; VRAM **`8,57 GiB`**, GPU `98–100%`, **pełny RAM wszystkich procesów inferencji** `5203 MiB` (`5,08 GiB`, a `6222 MiB` w próbie JSON Schema).
3. **Strukturyzowane wyjście JSON Schema (`format: <schema>`):**
   - Potwierdzono obsługę pełnego JSON Schema przez `ollama 0.40.21` na obu modelach i wdrożono `ocr_response_json_schema()` w [http_stream.rs](src-tauri/src/ai/http_stream.rs) oraz [ollama.rs](src-tauri/src/ai/ollama.rs) z adaptacyjnym `repeat_penalty = 1.15` wyłącznie dla modeli niezgłaszających zdolności `"thinking"` (eliminuje pętle powtórzeń na `illegible` bez psucia śladów Thinking).
4. **Użyteczność widoku OCR (`OcrWorkspace.tsx` + `ocr.css`):**
   - Odznaka statusu uwierzytelnionego mostka HMAC, pasek postępu ze spinnerem i zegarem na żywo (`Czas trwania`), czas trwania ostatniej operacji (`durationMs`), anulowanie z zachowaniem poprawek, podgląd wygenerowanego LaTeX w offline KaTeX obok zdjęcia, czytelne polskie komunikaty błędów (`failureMessage`) oraz ochrona i jednoklikowe przywracanie ręcznych poprawek.
5. **Skrypt uruchomieniowy jednym poleceniem i bezpieczeństwo mostka lokalnego:**
   - [tools/ocr/run-mathnotes-isolated.sh](tools/ocr/run-mathnotes-isolated.sh) uruchamia izolowane Ollama + MathNotes w jednym terminalu i automatycznie zamyka procesy oraz usuwa token przy wyjściu.
   - [tools/ocr/isolated-ollama-bridge.py](tools/ocr/isolated-ollama-bridge.py) + [tools/ocr/run-ollama-isolated.sh](tools/ocr/run-ollama-isolated.sh) + [ollama.rs](src-tauri/src/ai/ollama.rs) / [ocr_commands.rs](src-tauri/src/ai/ocr_commands.rs): wzajemne uwierzytelnienie token (`0600`, poza przestrzenią montowań `bwrap`) + HMAC-SHA256 (`X-MathNotes-Bridge-Proof`), blokada `Origin` i fałszywego `Host`, biała lista 3 ścieżek (`/api/tags`, `/api/show`, `/api/chat`), brak cichego powrotu na `:11434` przy błędnym `MATHNOTES_OLLAMA_URL`, tryb fail-closed `MATHNOTES_OLLAMA_REQUIRE_ISOLATED=1`.
6. **Naprawa regresji migracji `0008` → `0009`, launchera i raportowania błędów (v10.1-fix):**
   - Przywrócono niezmienną migrację [0008_ai_cost_kind.sql](src-tauri/migrations/0008_ai_cost_kind.sql) (`4d6a1abad...` z `0670dcf`) i przeniesiono rygorystyczną klasyfikację JSON1 do nowej migracji [0009_ai_cost_kind_reclassify.sql](src-tauri/migrations/0009_ai_cost_kind_reclassify.sql) (`SCHEMA_VERSION = 9`), z obsługą upgrade'u baz z `0670dcf` i `4dc9697` oraz dalszym odrzucaniem zmodyfikowanych checksumów w [storage/mod.rs](src-tauri/src/storage/mod.rs). Rozwiązuje błąd wczytywania biblioteki i tworzenia notatek na istniejących bazach bez usuwania danych użytkownika.
   - Wprowadzono deterministyczny znacznik `.rodata` (`MATHNOTES_BUILD_MARKER` w [build.rs](src-tauri/build.rs), [lib.rs](src-tauri/src/lib.rs), [main.rs](src-tauri/src/main.rs)) oraz statyczną weryfikację znacznika `app` i świeżości w [tools/ocr/run-mathnotes-isolated.sh](tools/ocr/run-mathnotes-isolated.sh) (`--check-binary`, `--release`), a także przebudowano czyste binarium release z `dist/`. Eliminuje uruchamianie starego/testowego frontendu „Odbiór IPC i CSP”.
   - Zastąpiono generyczne ukrywanie błędów i `[object Object]` typowanymi komunikatami w [lib.rs](src-tauri/src/lib.rs) (`invalidSchema`, `unsafePath`, szczegóły I/O i SQLite), [LibraryList.tsx](src/features/library/LibraryList.tsx), [App.tsx](src/app/App.tsx), [useNoteDraft.ts](src/features/editor/useNoteDraft.ts), [ocr_commands.rs](src-tauri/src/ai/ocr_commands.rs) i [probe.js](tests/desktop/probe.js).

## Wyniki testów regresji (Arch Linux x86_64, `rustc 1.100.1`, `--locked --offline`)

- `python3 -B tests/desktop/v10_1_regression_flow.py` (domyślny `bash tools/ocr/run-mathnotes-isolated.sh` bez `--dev`, istniejąca baza v10 schema 8 → v9, biblioteka, nowa notatka, izolowany OCR `qwen3-vl:8b-instruct` + sprzątanie): **PASS**
- Natywna próba na jednorazowej kopii rzeczywistego profilu użytkownika (`~/.local/share/com.mathnotes.app/profile` → `/tmp`, oryginał nietknięty): **PASS** (`user_version=9`, `3` istniejące + `1` nowa notatka, `1` folder)
- `run-mathnotes-isolated.sh --check-binary` (odrzucenie starej sondy z 12.12, syntetycznej `probe` i `stale`; akceptacja świeżego `release`) + `--print-build-info`: **PASS**
- `bash tools/ocr/run-ollama-isolated.sh --verify-only`: **PASS**
- `bash tools/secrets/run-private-keyring-test.sh`: **PASS (kod wyjścia `0`)** — Etap 1 PASS (0.03 s) + Etap 2 PASS (0.88 s)
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --lib`: **91 passed, 0 failed, 3 ignored**
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib`: **92 passed, 0 failed, 4 ignored** (2.19 s)
- `cargo fmt --check` + `cargo clippy --locked --offline --all-targets -- -D warnings`: **PASS**
- `pnpm build`: **PASS** (780 ms)
- `node tests/browser/workspace.mjs` + `node tests/ocr/check.mjs` (Firefox BiDi): **PASS** (`Runtime fetch attempts: 0`)
- Szczegóły: [docs/OCR_EVALUATION.md](docs/OCR_EVALUATION.md) · [reports/TEST_RESULTS.md](reports/TEST_RESULTS.md) · [reports/REVIEWER.md](reports/REVIEWER.md) · [reports/ARCHITECT.md](reports/ARCHITECT.md)

## Pozostałe blokady i ograniczenia

1. **Zewnętrzna recenzja `review/v10` (v10.1):** w tej sesji wykonano wyłącznie samodzielny audyt na Gemini 4 Neon.
2. **Właściwy odbiór jakości OCR (`T07`/`T42`/`O03`):** syntetyczne próby `pl-01`–`pl-06` nie zastępują ewaluacji na zamrożonym korpusie odręcznych fotografii; do obserwacji na rękopisach pozostają `\cancel{}` (`pl-05`), drobne znaki na marginesie (`pl-06`) oraz silnie rozmyte ułamki piętrowe (`pl-04`).
3. **Otwarte blokady wydaniowe sprzed v8:** izolacja i odbiór Ubuntu 24.04 (`T06a`), prawa redystrybucji i źródła bundla LaTeX (`T06b`), natywne próby Windows.

## Ograniczenia obowiązujące przy przejęciu pracy

- Nie modyfikować `master`, `review/v9`, `review/v8`, `backup/v8-before-claude` ani `backup/v8-before-gemini`.
- Nie wykonywać `force push`, nie tworzyć archiwów `.tar.gz`/`.zip`.
- Zachować budżet zewnętrznych API = 0 USD, nie pobierać kolejnych modeli Ollama, nie usuwać istniejących modeli i nie przetwarzać prywatnych notatek bez osobnej zgody właściciela.
