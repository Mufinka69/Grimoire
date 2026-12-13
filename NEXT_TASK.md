# MathNotes · stan przekazania (v9.2 · R10–R13, audyt 4 dostawców, lokalny przepływ OCR Ollama)

## Gałąź, punkty przywracania i stan Git

- **Gałąź robocza:** `review/v9` (gotowa do **zewnętrznej recenzji v9.2**; **nie łączyć z `master` przed odbiorem właściciela**).
- **Główna gałąź produkcyjna:** `master` (odebrany v7, commit `e1aac572e60467281ad528b0700d42530f0c5584`).
- **Zachowane gałęzie i punkty przywracania (niemodyfikowane):**
  - `review/v8` → `e82b4f36996bfc79d13c122c67eb08b62715fb54` (warunkowo zaakceptowany v8.1)
  - `backup/v8-before-claude` → `65ecef86ede788890a119cf5640721e792f1ff22` (snapshot pracy Codexa)
  - `backup/v8-before-gemini` → `78e7e1ac90e3261aa378cbeb48de66616231f265` (snapshot pracy Claude)
- **Zatrzymanie implementacji:** Zgodnie z poleceniem po domknięciu `v9.2` dalsza implementacja jest zatrzymana i projekt zostaje przekazany do zewnętrznej recenzji.

## Zadania zakończone w v9.2 (budżet rzeczywistych wywołań API = 0 USD, pobranych modeli Ollama = 0)

- **R10 · Przekroczenie budżetu rozmowy — NAPRAWIONE:** usunięto niekontrolowane odejmowanie `u64` w [chat.rs](src-tauri/src/ai/chat.rs); `Grant::can_admit` i `Gate::can_admit` wymuszają odmowę kolejnych płatnych prób po przekroczeniu limitu rozmowy mimo wolnego budżetu sesji (zero ryzyka niedomiaru i paniki).
- **R11 · Trwała księga rzeczywistych wydatków — NAPRAWIONE:** migracja v7 [0007_ai_actual_spend.sql](src-tauri/migrations/0007_ai_actual_spend.sql) rozdziela limit autoryzacji od nieograniczonego `actual_spent` i bieżących `open_reserved` (w `ai_sessions` i `ai_consents`) oraz `actual_cost` w `ai_attempts`; zachowana pełna spójność SQLite i pamięci także przy równoległych zwrotach (zwrot z innej próby nigdy nie przywraca budżetu po przekroczeniu limitu) oraz po restarcie (`recover_after_restart`).
- **R12 · Faktycznie lokalne wykonanie Ollama — NAPRAWIONE:**
  - statyczne wpisy Ollama w katalogu są oznaczone jako niezweryfikowane (`model_version: None`, `live_enabled: false`) i nie mogą uruchomić inferencji,
  - `Manifest` i `OcrManifest` ([context.rs](src-tauri/src/ai/context.rs)) wpinają pełny `digest` (`model_version`) przed zapieczętowaniem SHA-256,
  - odpowiedzi `/api/tags` (≤ 1 MiB) i `/api/show` (≤ 512 KiB) są ograniczone przez `read_bounded_body` ([http_stream.rs](src-tauri/src/ai/http_stream.rs)),
  - bezpośrednio przed `POST /api/chat` [ollama.rs](src-tauri/src/ai/ollama.rs) ponownie weryfikuje lokalność i digest przez `/api/tags` + `/api/show` (odrzucając podmianę digestu, `remote_host`, `remote_model`, zdalne `FROM` w `modelfile` i błędy odczytu),
  - udokumentowano technicznie egzekwowalną izolację sieciową procesu Ollama (systemd `IPAddressDeny=any` + `IPAddressAllow=127.0.0.1/8` lub `unshare --net`) wymaganą przed dopuszczeniem prywatnych notatek ([OCR_EVALUATION.md](docs/OCR_EVALUATION.md)).
- **R13 · Bezwarunkowe natywne przygotowanie PNG i JPEG — NAPRAWIONE:** usunięto ścieżkę pomijającą natywne przygotowanie nieprzekształconego PNG w [OcrWorkspace.tsx](src/features/ocr/OcrWorkspace.tsx); w trybie desktopowym każdy PNG i JPEG przechodzi bezwarunkowo przez Rust `ai_ocr_prepare` (a w przeglądarce [localImage.ts](src/features/ocr/localImage.ts) re-enkoduje każdy JPEG i każdy PNG z chunkami pomocniczymi), oryginał pozostaje oddzielny od oczyszczonego kadru, a zgoda wiąże się dokładnie z przygotowanymi bajtami; dodano test Rust i natywną sondę Tauri WebKitGTK dla PNG z chunkiem `tEXt`.
- **Końcowy audyt 4 dostawców (OpenAI, Anthropic, Gemini, Ollama):** dodano jawne `.retry(reqwest::retry::never())` w [http_stream.rs](src-tauri/src/ai/http_stream.rs), potwierdzono brak podwójnego naliczania, limity zasobów, niegwarantowaną górną granicę estymacji oraz spójność publicznych ID/cenników ([OCR_EVALUATION.md](docs/OCR_EVALUATION.md)).
- **Kompletna ścieżka lokalnego OCR Ollama (UI → IPC → OcrDraft → korekta → `.tex`):** [ocr_commands.rs](src-tauri/src/ai/ocr_commands.rs) (`ai_ocr_ollama_prepare_manifest`, `ai_ocr_ollama_run`, `ai_ocr_ollama_cancel` + `Profile::open_ai_connection` + `Chat::with_local_registry_owned`) → [tauri/ocr.ts](src/platform/tauri/ocr.ts) → [OcrWorkspace.tsx](src/features/ocr/OcrWorkspace.tsx), zweryfikowana end-to-end na kontrolowanym serwerze HTTP oraz w natywnej sondzie Tauri WebKitGTK.
- **Stan lokalnych modeli Ollama i kandydaci sprzętowi:** sprawdzono read-only `~/.ollama/models/manifests` (**0 zainstalowanych modeli**); przedstawiono 3 kandydatów wizyjnych dla AMD Radeon 16 GB VRAM + 32 GB RAM (`qwen2.5vl:7b`, `qwen3-vl:8b`, `llama3.2-vision:11b`) i instrukcję uruchomienia po osobnej zgodzie właściciela ([OCR_EVALUATION.md](docs/OCR_EVALUATION.md)).

## Wyniki testów (Arch Linux x86_64, `rustc 1.100.1`, `--locked --offline`, budżet API = 0)

- `bash tools/secrets/run-private-keyring-test.sh`: **PASS (kod wyjścia `0`)** — Etap 1 PASS (0.05 s) + Etap 2 PASS (0.88 s) na jednorazowym `gnome-keyring-daemon`
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --lib`: **83 passed, 0 failed, 2 ignored** (2.16 s)
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib`: **84 passed, 0 failed, 3 ignored** (2.16 s)
- `cargo fmt --check` oraz `cargo clippy --locked --offline --all-targets -- -D warnings`: **PASS** (0 błędów, 0 ostrzeżeń)
- Natywna próba Tauri WebKitGTK release probe (`tests/desktop/run-probe.py`): **PASS (`PASS P1`, 0 żądań HTTP z webview)** — w tym R13 PNG z `tEXt` przy `rotation: 0`, `ai_ocr_catalog`, `ai_ocr_prepare`, `ai_ocr_estimate`, odrzucenie tekstu oraz bramy `ai_ocr_ollama_run` (`unapproved`) i `ai_ocr_ollama_prepare_manifest` (`unverifiedModel`)
- Firefox headless BiDi (`node tests/ocr/check.mjs`): **PASS** (`Runtime fetch attempts: 0`)
- `pnpm build`: **PASS** (372 ms; importy `@tauri-apps` wyłącznie w `src/platform/tauri/`)
- `python3 tools/ocr/rehearse.py --validate-only`: **PASS** (`OK: 24 obrazów, 24 przypisane strony, 5 pytań`)
- Szczegóły: [reports/TEST_RESULTS.md](reports/TEST_RESULTS.md) · [reports/REVIEWER.md](reports/REVIEWER.md) · [reports/ARCHITECT.md](reports/ARCHITECT.md)

## Pozostałe blokady i ograniczenia

1. **Zewnętrzna niezależna recenzja `review/v9` (`v9.2`):** w tej sesji wykonano wyłącznie samodzielny audyt autora na Gemini 4 Neon (brak niezależnego modelu recenzującego innego dostawcy).
2. **Pierwszy rzeczywisty test lokalnego OCR (Ollama) i ewaluacja chmurowa (`T07` / `T42` / `O03`):**
   - brak pobranych lokalnych modeli Ollama (`~/.ollama/models/manifests` jest puste) — pobranie wymaga osobnej zgody właściciela;
   - przed użyciem prywatnych notatek z lokalnym Ollama wymagane jest uruchomienie procesu Ollama w izolacji sieciowej OS (R12);
   - ewaluacja jakości OCR wymaga zebrania i zamrożenia 24 odręcznych zdjęć (`T07`) oraz osobnej zgody na budżet `O03` dla dostawców chmurowych. Wywołania chmurowe pozostają zablokowane (`live_enabled: false`).
3. **Otwarte blokady wydaniowe sprzed v8:** izolacja i odbiór Ubuntu 24.04 (`T06a`), prawa redystrybucji i źródła bundla LaTeX (`T06b`), natywne próby Windows.

## Następny rekomendowany etap (po odbiorze zewnętrznej recenzji v9.2 i zgodzie właściciela)

1. **Odbiór i scalenie `review/v9` do `master`** po pozytywnej zewnętrznej recenzji `v9.2` (pełny odbiór fundamentu P4, `T24`, `T27`, `T28`, `T30`, `T38a`, `T38b` oraz `R05–R13`).
2. **Pierwsza kontrolowana próba rzeczywistego lokalnego OCR na syntetycznych próbkach T07** (za osobną zgodą właściciela na pobranie 1–3 wag Ollama na AMD Radeon 16 GB VRAM i opcjonalnie budżet `O03` dla porównania z OpenAI/Anthropic/Gemini), a po spełnieniu progów `D12`/`T07` — wdrożenie produkcyjnego `T32`/`T33`.
3. **Równoległy etap P4 (0 USD, bez czekania na odręczny korpus T07):** `T26` (panel rozmowy, zarządzanie kluczami API `ai_credential_*`, podgląd manifestu i tryby zgody) oraz `T36`/`T37` (wersjonowany FTS5/BM25 RAG).

## Ograniczenia obowiązujące przy przejęciu pracy

- Nie modyfikować `backup/v8-before-claude`, `backup/v8-before-gemini`, `review/v8` ani `master` bez odbioru.
- Nie wykonywać `force push`, nie tworzyć archiwów `.tar.gz`/`.zip`.
- Zachować zerowy budżet rzeczywistych zapytań API i nie pobierać modeli Ollama ani nie uruchamiać produkcyjnego OCR na prywatnych danych bez osobnej zgody właściciela.
- Nie rozpoczynać implementacji RAG ani P8–P10 bez osobnej zgody właściciela.
