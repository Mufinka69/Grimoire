# MathNotes · stan przekazania (v9.1 · R05–R09, T38a/T38b, natywne IPC OCR)

## Gałąź, punkty przywracania i stan Git

- **Gałąź robocza:** `review/v9` (gotowa do **zewnętrznej recenzji v9.1**; **nie łączyć z `master` przed odbiorem właściciela**).
- **Główna gałąź produkcyjna:** `master` (odebrany v7, commit `e1aac57`).
- **Zachowane gałęzie i punkty przywracania (niemodyfikowane):**
  - `review/v8` → `e82b4f36996bfc79d13c122c67eb08b62715fb54` (warunkowo zaakceptowany v8.1)
  - `backup/v8-before-claude` → `65ecef86ede788890a119cf5640721e792f1ff22` (snapshot pracy Codexa)
  - `backup/v8-before-gemini` → `78e7e1ac90e3261aa378cbeb48de66616231f265` (snapshot pracy Claude)
- **Zatrzymanie implementacji:** Zgodnie z poleceniem po domknięciu `v9.1` dalsza implementacja jest zatrzymana i projekt zostaje przekazany do zewnętrznej recenzji.

## Zadania zakończone w v9.1 (budżet rzeczywistych wywołań API = 0 USD)

- **R05 · Rzeczywisty błąd Secret Service (`T24` / `R04`) — NAPRAWIONE I ZALICZONE:**
  - Potwierdzona przyczyna `InvalidEntry`: GNOME Keyring automatycznie dopisuje standardowy atrybut `xdg:schema = org.freedesktop.Secret.Generic`, odrzucany wcześniej przez `actual.len() == expected.len()` w `exact_attributes`.
  - [linux.rs](src-tauri/src/ai/secrets/linux.rs): `exact_attributes` wymaga dokładnego dopasowania `application`, `provider-id`, `recipient-id` i dopuszcza wyłącznie jeden opcjonalny atrybut `("xdg:schema", "org.freedesktop.Secret.Generic")` (odrzucając obce schematy i dodatkowe atrybuty).
  - `bash tools/secrets/run-private-keyring-test.sh` przechodzi **oba etapy z kodem wyjścia `0`** na rzeczywistym, odizolowanym `gnome-keyring-daemon` (zapis, odczyt, rotacja, izolacja zakresów, usuwanie, blokada, DH encryption).
- **R06 · Anulowanie po rozpoczęciu HTTP — NAPRAWIONE:** `Event::Started` emitowane bezpośrednio przed `.send()` we wszystkich adapterach; anulowanie w trakcie oczekiwania na nagłówki zachowuje 100% rezerwacji, a anulowanie przed I/O zwraca pełną rezerwację.
- **R07 · Rozliczanie kosztów, obrazów i przekroczeń budżetu — NAPRAWIONE:** osobne `ImageTokenModel` per dostawca (`OpenAiHighDetail`, `AnthropicPatches28`, `GeminiTiles768`, `LocalPatches28`), jawne `ImageBilling::IncludedInInputTokens` (zero podwójnego naliczania), pełna instrukcja OCR w estymacji, blokada niewycenialnych modeli zdalnych (`Failure::Budget`) oraz `BudgetSettlement` + `charge_overrun` blokujące kolejne żądania po przekroczeniu budżetu.
- **R08 · Limity HTTP, proxy i parser URL — NAPRAWIONE:** łączny deadline (`DEFAULT_TOTAL_TIMEOUT = 90 s`) na połączenie, wysyłkę, nagłówki, strumień i błędy; bezwarunkowe `.no_proxy()`; `redirect::Policy::none()`; brak ponowień; ścisła walidacja przez `reqwest::Url::parse`.
- **R09 · Ograniczenia odpowiedzi OCR i zdarzeń SSE — NAPRAWIONE:** limity `MAX_OCR_RESPONSE_BYTES` (256 KiB), `MAX_TEXT_RESPONSE_BYTES` (512 KiB), `MAX_STREAM_BYTES` (4 MiB), `MAX_SSE_EVENTS` (8 192) oraz pre-alokacyjna walidacja `MAX_BLOCKS`/`MAX_UNCERTAINTIES` (256).
- **T38a · Google Gemini:** [gemini.rs](src-tauri/src/ai/gemini.rs) — `streamGenerateContent?alt=sse`, klucz wyłącznie w nagłówku `x-goog-api-key`, `systemInstruction`, brak `tools`, modele `gemini-4-neon`, `gemini-4-hydrogen`, `gemini-3.8-flash`, `gemini-3.5-flash-lite`, OCR, obsługa `thought: true` / `thoughtsTokenCount` i `SAFETY`.
- **T38b · Lokalne modele wizyjne (Ollama):** [ollama.rs](src-tauri/src/ai/ollama.rs) — wyłącznie literalny loopback (`127.0.0.1`/`[::1]`), `no_proxy()`, `discover_loopback` rozróżniający tekst vs wizję i odfiltrowujący modele zdalne/chmurowe (`:cloud`, `remote_host`, `remote_model`, `size == 0`), NDJSON streaming, 0 USD, obsługa 404/niedostępnego serwera oraz komenda IPC `ai_ollama_discover`.
- **Wspólny katalog i natywne IPC OCR w UI:** [tauri/ocr.ts](src/platform/tauri/ocr.ts) podłączony w [main.tsx](src/main.tsx) → [App.tsx](src/app/App.tsx) → [OcrWorkspace.tsx](src/features/ocr/OcrWorkspace.tsx) (wspólny katalog 4 dostawców, natywne `ai_ocr_prepare`/`ai_ocr_estimate` i odkrywanie Ollama; zero importów `@tauri-apps` w widokach).
- **Plan ewaluacji OCR (`T07`/`T42`/`O03`):** zaktualizowany w [docs/OCR_EVALUATION.md](docs/OCR_EVALUATION.md) dla wszystkich 4 dostawców i sprzętu właściciela (AMD Radeon 16 GB VRAM / 32 GB RAM).

## Wyniki testów (Arch Linux x86_64, `rustc 1.100.1`, `--locked --offline`, budżet API = 0)

- `bash tools/secrets/run-private-keyring-test.sh`: **PASS (kod wyjścia `0`)** — Etap 1 PASS (0.05 s) + Etap 2 PASS (0.87 s) na jednorazowym `gnome-keyring-daemon`
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --lib`: **78 passed, 0 failed, 2 ignored** (2.13 s)
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib`: **79 passed, 0 failed, 3 ignored** (2.12 s)
- `cargo fmt --check` oraz `cargo clippy --locked --offline --all-targets -- -D warnings`: **PASS** (0 błędów, 0 ostrzeżeń)
- Natywna próba Tauri WebKitGTK w Xvfb (`tests/desktop/run-probe.py`): **PASS (`PASS P1`)** — w tym `ai_ocr_catalog`, `ai_ocr_prepare`, `ai_ocr_estimate` i odrzucenie modelu tekstowego (0 żądań z webview)
- Firefox headless BiDi (`node tests/ocr/check.mjs`): **PASS** (`Runtime fetch attempts: 0`)
- `pnpm build`: **PASS** (571 ms)
- `python3 tools/ocr/rehearse.py --validate-only`: **PASS** (`24 obrazów, 24 przypisane strony, 5 pytań`)
- Szczegóły: [reports/TEST_RESULTS.md](reports/TEST_RESULTS.md) · [reports/REVIEWER.md](reports/REVIEWER.md) · [reports/ARCHITECT.md](reports/ARCHITECT.md)

## Pozostałe blokady i ograniczenia

1. **Zewnętrzna niezależna recenzja `review/v9` (`v9.1`):** w tej sesji wykonano wyłącznie samodzielny audyt autora na Gemini 4 Neon (brak niezależnego modelu recenzującego innego dostawcy).
2. **Ewaluacja jakości OCR (`T07` / `T42` / `O03`):** wymaga zebrania i zamrożenia 24 rzeczywistych odręcznych fotografii (≥ 3 autorów, 2 adnotatorów), osobnej zgody właściciela na budżet `O03` (ok. 3,00–3,50 USD dla 3 dostawców chmurowych) oraz osobnej zgody na pobranie lokalnych modeli Ollama na AMD Radeon 16 GB VRAM. Wywołania produkcyjne pozostają zablokowane.
3. **Otwarte blokady wydaniowe sprzed v8:** izolacja i odbiór Ubuntu 24.04 (`T06a`), prawa redystrybucji i źródła bundla LaTeX (`T06b`), natywne próby Windows.

## Następny rekomendowany etap (po odbiorze zewnętrznej recenzji v9.1 i zgodzie właściciela)

1. **Odbiór i scalenie `review/v9` do `master`** po pozytywnej zewnętrznej recenzji `v9.1` (obejmującej pełny odbiór `T24`, `T27`, `T28`, `T30`, `T38a`, `T38b` oraz `R05–R09`).
2. **Właściwa ewaluacja OCR (`T07` / `T42` / `O03`):** po dostarczeniu 24 odręcznych zdjęć i zatwierdzeniu budżetu `O03` (oraz zgody na pobranie wybranych wag Ollama) — uruchomienie kontrolowanego porównania OpenAI + Anthropic + Gemini + Ollama, wybór modelu na podstawie progów `D12`/`T07`, a następnie realizacja produkcyjnego `T32`/`T33` (zapis transkrypcji do notatki z historią).
3. **Równoległy etap P4 (bez kosztów API, jeśli odręczny korpus `T07` jeszcze powstaje):** `T26` (panel rozmowy z ustawieniami kluczy API `ai_credential_*`, podglądem manifestu i trybami zgody) oraz `T36`/`T37` (wersjonowany FTS5/BM25 RAG na korpusie syntetycznym).

## Ograniczenia obowiązujące przy przejęciu pracy

- Nie modyfikować `backup/v8-before-claude`, `backup/v8-before-gemini` ani `review/v8`.
- Nie wykonywać `force push`, nie tworzyć archiwów `.tar.gz`/`.zip`, nie scalać do `master` bez odbioru.
- Zachować zerowy budżet rzeczywistych zapytań API i nie pobierać modeli Ollama bez osobnej zgody właściciela.
- Nie rozpoczynać implementacji P8–P10 ani pełnego RAG bez osobnej zgody właściciela.
