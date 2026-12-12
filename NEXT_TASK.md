# MathNotes · stan przekazania (v9 · Wariant A)

## Gałąź, punkty przywracania i stan Git

- **Gałąź robocza:** `review/v9` (utworzona z `review/v8` `e82b4f36996bfc79d13c122c67eb08b62715fb54`, gotowa do **zewnętrznej recenzji**; **nie łączyć z `master` przed odbiorem właściciela**).
- **Główna gałąź produkcyjna:** `master` (odebrany v7, commit `e1aac57`).
- **Zachowane gałęzie i punkty przywracania (niemodyfikowane):**
  - `review/v8` → `e82b4f36996bfc79d13c122c67eb08b62715fb54` (warunkowo zaakceptowany v8.1)
  - `backup/v8-before-claude` → `65ecef86ede788890a119cf5640721e792f1ff22` (snapshot pracy Codexa)
  - `backup/v8-before-gemini` → `78e7e1ac90e3261aa378cbeb48de66616231f265` (snapshot pracy Claude)
- **Zatrzymanie implementacji:** Zgodnie z poleceniem po domknięciu `v9` dalsza implementacja jest zatrzymana i projekt zostaje przekazany do zewnętrznej recenzji.

## Zadania zakończone na `review/v9` (budżet rzeczywistych wywołań API = 0 USD)

- **Domknięcie uwag v8.1:**
  - Jawna weryfikacja CRC-32 (`crc32fast`) każdego chunka PNG — w tym końcowego `IDAT` i końcowego `IEND` — z testami regresji w [provider/tests.rs](src-tauri/src/ai/provider/tests.rs).
  - Utwardzony skrypt [tools/secrets/run-private-keyring-test.sh](tools/secrets/run-private-keyring-test.sh) z minimalnym `dbus.conf` bez `<standard_session_servicedirs/>` (brak auto-aktywacji `ksecretd`/`kwalletd6`). Etap 1 **PASS**; Etap 2 nadal **BLOCKED (`rc=2`)** do instalacji `gnome-keyring` (nie modyfikowano KWallet użytkownika).
- **T27 · Adapter OpenAI:** [openai.rs](src-tauri/src/ai/openai.rs) + [http_stream.rs](src-tauri/src/ai/http_stream.rs) — Responses API (`/v1/responses`), tekst + wizja (`input_image` base64), `store: false`, brak `tools`, SSE, anulowanie, błędy, brak ponowień i przekierowań, HTTPS + dokładny host, rozliczenie zużycia (`price_version: 2026-12-12`).
- **T28 · Adapter Anthropic:** [anthropic.rs](src-tauri/src/ai/anthropic.rs) + [adapter_tests.rs](src-tauri/src/ai/adapter_tests.rs) — Messages API (`/v1/messages`), ten sam port `Provider`, obrazy przed tekstem, brak `tools`, wspólny pakiet testów kontraktu i przełączanie dostawcy w tej samej rozmowie.
- **Kontrola kosztów i bezpieczeństwo adapterów:** `ProviderRegistry` kierujący po pełnym `(provider_id, recipient_id, model_id)`, `Pricing` + `settle_usage` (zwrot nadwyżki tylko przy `Complete`/`Limited` z `final_report == true`; zachowanie 100% rezerwacji przy błędach/przerwaniu/niepewnym użyciu), wiązanie ręcznej zgody i zgody rozmowy z `credential_revision`, sprawdzenie cofnięcia/anulowania tuż przed HTTP. [provider.rs](src-tauri/src/ai/provider.rs) · [chat.rs](src-tauri/src/ai/chat.rs)
- **T30 / O05 · Przygotowanie OCR (backend + UI w trybie testowym):** `Image::prepare_with_options` (EXIF Orientation 1..=8 przed usunięciem metadanych, `strip_jpeg_metadata_segments` przed `zune-jpeg`, obrót `0/90/180/270°`, kadrowanie, czysty PNG + SHA-256), `OcrPageRef` + `merge_page_latex`, lokalne komendy IPC `ai_ocr_catalog`, `ai_ocr_prepare`, `ai_ocr_estimate` (`live_enabled: false` dla zdalnych modeli, zero sieci) oraz rozszerzony widok [OcrWorkspace.tsx](src/features/ocr/OcrWorkspace.tsx) z podglądem dokładnych pikseli, obrotem, kadrem, wyborem modelu, wyceną, jawnym zatwierdzeniem obrazu, porównaniem z ręczną korektą i eksportem `.tex`.
- **Kolejni dostawcy (T38) i przygotowanie ewaluacji T07/T42 (O03):** zweryfikowano mapowanie Google Gemini i Ollama na wspólny port `Provider` ([docs/P4_FOUNDATION.md](docs/P4_FOUNDATION.md)) oraz zaktualizowano [docs/OCR_EVALUATION.md](docs/OCR_EVALUATION.md) o aktualne modele, cenniki 12.12.2026, wymagane próbki, progi i proponowany budżet `O03` (2,00–3,50 USD).

## Wyniki testów (Arch Linux x86_64, `rustc 1.100.1`, `--locked --offline`, budżet API = 0)

- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --lib`: **73 passed, 0 failed, 2 ignored** (0.64 s)
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib`: **74 passed, 0 failed, 3 ignored** (0.62 s)
- `cargo fmt --check` oraz `cargo clippy --locked --offline --all-targets -- -D warnings`: **0 błędów, 0 ostrzeżeń**
- `pnpm build`: **PASS** (352 ms)
- Firefox headless BiDi (`node tests/ocr/check.mjs`): **PASS** (`Runtime fetch attempts: 0`)
- `python3 tools/ocr/rehearse.py --validate-only`: **PASS** (`24 obrazów, 24 przypisane strony, 5 pytań`)
- `bash tools/secrets/run-private-keyring-test.sh`: **Etap 1 PASS**, **Etap 2 BLOCKED (`EXIT_CODE=2`)** — brak `gnome-keyring-daemon`
- Szczegóły: [reports/TEST_RESULTS.md](reports/TEST_RESULTS.md) · [reports/REVIEWER.md](reports/REVIEWER.md) · [reports/ARCHITECT.md](reports/ARCHITECT.md)

## Pozostałe blokady i wymagane działania

1. **Zewnętrzna niezależna recenzja `review/v9`:** w tej sesji wykonano wyłącznie samodzielny przegląd na Gemini 4 Neon (brak niezależnego modelu recenzującego).
2. **R04 · Etap 2 Secret Service (blokuje pełny odbiór T24 i odblokowanie rzeczywistych wywołań API):** na Arch Linux właściciel powinien zainstalować pakiet poleceniem `sudo pacman -S gnome-keyring`, a następnie uruchomić `bash tools/secrets/run-private-keyring-test.sh` (albo wykonać test na referencyjnym Ubuntu 24.04 LTS).
3. **Ewaluacja jakości OCR (`T07` / `T42` / `O03`):** wymaga zebrania i zamrożenia 24 rzeczywistych odręcznych fotografii (≥ 3 autorów, 2 niezależnych adnotatorów) oraz osobnej zgody właściciela na budżet `O03` (2,00–3,50 USD) przed jakąkolwiek płatną próbą i przed wdrożeniem produkcyjnego `T32`/`T33`.
4. **Otwarte blokady wydaniowe sprzed v8:** nadzorca i izolacja Ubuntu 24.04 (`T06a`), prawa redystrybucji i źródła bundla LaTeX (`T06b`), natywne próby Windows.

## Następny rekomendowany etap (po recenzji v9 i decyzji właściciela)

1. **Domknięcie R04 (`T24`):** uruchomienie `run-private-keyring-test.sh` z `gnome-keyring-daemon` na Arch i/lub Ubuntu 24.04.
2. **Wariant OCR (kontynuacja `O05`):** po zamrożeniu odręcznych próbek `T07` i zgodzie budżetowej `O03` — wykonanie porównania `T42` (OpenAI + Anthropic, opcjonalnie wcześniej niezależne zadanie `T38` z adapterem Google Gemini i lokalnym Ollama), a po przejściu progów jakości — wdrożenie produkcyjnego `T32`/`T33` (zapis wyniku do notatki z historią).
3. **Równoległy wariant P4 (jeśli odręczny korpus `T07` jeszcze się zbiera):** `T38` (adaptery Gemini + lokalny Ollama za wspólnym portem `Provider` na loopbacku) lub `T26`/`T36`/`T37` (panel czatu z podglądem manifestu i ustawieniami kluczy + FTS5/BM25 RAG).

## Ograniczenia obowiązujące przy przejęciu pracy

- Nie modyfikować `backup/v8-before-claude`, `backup/v8-before-gemini` ani `review/v8`.
- Nie wykonywać `force push`, nie tworzyć archiwów `.tar.gz`/`.zip`, nie scalać do `master` bez odbioru.
- Zachować zerowy budżet rzeczywistych zapytań API bez osobnej zgody właściciela na `O03`.
- Nie rozpoczynać implementacji P8–P10 ani pełnego RAG bez osobnej zgody właściciela.
