# Wyniki prób · v9.1 (R05–R09, Secret Service, 4 dostawcy, natywne IPC Tauri) i historia v9 / v8.1 / v7

## Próby v9.1 · 12 grudnia 2026 r.

**Środowisko:** `Linux 7.3.8-arch1-1 x86_64` (Arch Linux), `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1 (3acc79c0c 2026-11-05)`, `gnome-keyring-daemon` (zainstalowany przez właściciela), Node.js `v26.15.0`, Firefox headless (WebDriver BiDi), Xvfb + WebKitGTK (Tauri 2.13), tryb offline Rust (`--locked --offline`), **zerowy budżet rzeczywistych zapytań API (0 USD)**.

| Próba | Polecenie / scenariusz | Wynik | Dowód |
|---|---|---|---|
| **R05 · Rzeczywisty test Secret Service (oba etapy)** | `bash tools/secrets/run-private-keyring-test.sh` | **PASS (kod wyjścia `0`)** — Etap 1 `linux_absent_service_is_unavailable`: **PASS** (0.05 s); Etap 2 `linux_private_keyring_lifecycle_and_lock`: **PASS** (0.87 s; potwierdzono 2× z rzędu) | Zapis, odczyt, rotacja klucza, izolacja zakresów, usuwanie, blokada portfela i szyfrowanie DH na rzeczywistym, odizolowanym `gnome-keyring-daemon` bez aktywacji usług użytkownika i bez dotykania KWallet. [linux.rs](../src-tauri/src/ai/secrets/linux.rs) · [run-private-keyring-test.sh](../tools/secrets/run-private-keyring-test.sh) |
| **Testy jednostkowe i integracyjne Rust (profil domyślny)** | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --lib` | **78 passed, 0 failed, 2 ignored** (2.13 s) | Obejmuje R05 (`attribute_matching_allows_only_generic_xdg_schema_alongside_exact_scope`), R06, R07, R08, R09, wspólny kontrakt wszystkich 4 dostawców (OpenAI, Anthropic, Gemini, Ollama), T30 EXIF/obrót/kadr/IPC i pełną regresję P1–P4 |
| **Testy Rust z `local-latex`** | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib` | **79 passed, 0 failed, 3 ignored** (2.12 s) | Pełna regresja `local-latex` + P4 + v9.1 |
| **Formatowanie i Clippy** | `cargo fmt --manifest-path src-tauri/Cargo.toml --check` oraz `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --offline --all-targets -- -D warnings` | **PASS** (0 błędów, 0 ostrzeżeń) | Czysta kompilacja wszystkich celów z nowymi modułami `gemini.rs` i `ollama.rs` |
| **Natywna próba Tauri WebKitGTK (IPC + ACL + CSP)** | `pnpm tauri build --debug --no-bundle --config ... -- --locked --offline` + `xvfb-run ... python3 -B tests/desktop/run-probe.py src-tauri/target/debug/mathnotes` | **PASS (`PASS P1`, 0 żądań HTTP z webview)** | W prawdziwym oknie Tauri WebKitGTK przeszły: `library_list`, odmowa `ipc_probe_denied`, blokada CSP `img-src`, kanał T05 oraz **natywne IPC OCR**: `ai_ocr_catalog` (4 dostawców), `ai_ocr_prepare` (obrót 90° + kadr 16×12 + SHA-256), `ai_ocr_estimate` (OpenAI 255 tok., Gemini 258 tok., Ollama 0 USD) i odrzucenie modelu tekstowego (`unsupportedImage`). [probe.js](../tests/desktop/probe.js) |
| **Przeglądarkowy scenariusz OCR (Firefox BiDi)** | `node tests/ocr/check.mjs` (Vite `127.0.0.1:1429` + headless Firefox BiDi `127.0.0.1:9231`) | **PASS** (`Runtime fetch attempts: 0`) | PNG/JPEG, pochodzenie, niepewność, odrzucenie błędnego pliku, anulowanie, błąd autora, ręczna korekta, eksport `.tex`, obrót/reset, katalog 4 dostawców (OpenAI/Anthropic/Gemini/Ollama), wycena R07, odrzucenie modelu tekstowego i jawna blokada zdalna/O03. [check.mjs](../tests/ocr/check.mjs) |
| **Budowa frontendu (TS + Vite)** | `pnpm build` (`tsc && vite build`) | **PASS** (571 ms) | Czysta budowa; importy `@tauri-apps` wyłącznie w `src/platform/tauri/` (`desktop.ts`, `tex.ts`, `pdf.ts`, `ocr.ts`) |
| **Walidacja korpusu T07** | `python3 tools/ocr/rehearse.py --validate-only` | **PASS** (`OK: 24 obrazów, 24 przypisane strony, 5 pytań`) | Integralność zestawu kontrolnego v0.1.0 |

### Dowody regresji R05–R09 oraz T38a/T38b

- **R05:** `ai::secrets::linux::attribute_matching_allows_only_generic_xdg_schema_alongside_exact_scope` + oba etapy `bash tools/secrets/run-private-keyring-test.sh` (kod wyjścia `0`).
- **R06:** `ai::adapter_tests::r06_cancel_while_waiting_for_http_headers_preserves_reservation_on_openai_and_anthropic` — serwer loopback odbiera pełne żądanie HTTP, sygnalizuje odbiór kanałem i opóźnia nagłówki o 2 s; klient anuluje w trakcie oczekiwania → status `Cancelled`, `released_microusd == 0`, rezerwacja zachowana w SQLite.
- **R07:** `ai::adapter_tests::r07_pricing_reference_values_no_double_counting_overrun_and_unpriceable_blocking` — ręcznie wyliczone wartości dla OpenAI (`960×720 → 765`, `4000×2000 → 1105`), Anthropic (`960×720 → 910`), Gemini (`300×300 → 258`, `960×720 → 516`), brak podwójnego naliczania (`cost_microusd(1000, 500, 765) == 7000`, `conservative_debit == 8400`), blokada niewycenialnego modelu zdalnego (`Failure::Budget`) oraz przekroczenie rezerwacji przez rzeczywiste `Usage` (20 000 > budżet 10 000 → `debited == 10_000` i blokada kolejnego żądania z `Failure::Budget`).
- **R08:** `ai::adapter_tests::r08_total_request_timeout_and_r09_bounded_ocr_response_and_sse_events` + `production_endpoints_require_https_and_exact_recipient_host` — powolny strumień SSE (co 30 ms < 1 s `chunk_timeout`) przerwany łącznym limitem 200 ms (`incomplete_response`, `released == 0`); walidacja `Url::parse` odrzuca `user:pass@`, port `:8443`, `#frag`, `\r\n`, `http://localhost:...`, `0.0.0.0`, LAN IP i dopuszcza literalny `127.0.0.1` / `[::1]` oraz `https` na dokładnym hoście.
- **R09:** ten sam test przesyła 270 małych zdarzeń SSE po 1 KiB (> 256 KiB) na OCR → `MalformedResponse`, brak `OcrDraft`, `released == 0`; JSON z 260 blokami (> 256) odrzucony przed alokacją.
- **T38a / T38b:** `ai::adapter_tests::t38a_gemini_and_t38b_ollama_pass_shared_contract_discovery_and_four_provider_switch` — wykrywanie Ollama (`/api/tags` + `/api/show`) rozróżniające wizję (`qwen2.5vl:7b`) i tekst (`qwen2.5:14b`) z odfiltrowaniem `:cloud`/`remote_host`/`size == 0`, odrzucenie nieloopbackowych adresów, Gemini chat + OCR z kluczem wyłącznie w `x-goog-api-key`, pomijaniem `thought: true` i rozliczeniem `thoughtsTokenCount`, Ollama NDJSON OCR (0 USD), obsługa 404/niedostępnego serwera, odmowa `SAFETY` i brak wycieku klucza Gemini do SQLite.

### Próby niewykonane (jawnie odnotowane)

- **Rzeczywiste wywołania zewnętrznych API (OpenAI, Anthropic, Gemini)** oraz **pobieranie i pomiar modeli Ollama na GPU AMD Radeon 16 GB VRAM** — celowo niewykonane (budżet = 0 USD, zakaz pobierania dużych modeli bez zgody właściciela).
- **Pełny odbiór na Ubuntu 24.04 LTS (`T06a`), redystrybucja bundla LaTeX (`T06b`), natywne próby Windows** — pozostają otwarte bez zmian od v7/v8.
- **Niezależna recenzja cross-model** — brak drugiego dostawcy modelu w tej sesji (wykonano wyłącznie samodzielny audyt na Gemini 4 Neon).

## Historyczne dowody · v9, v8.1 i v7

- **v9 (`38ceb95`):** 73 passed (domyślny) / 74 passed (`local-latex`); zewnętrzny recenzent wskazał R05–R09 (wszystkie zamknięte w v9.1).
- **v8.1 (`e82b4f3`):** R01–R03 warunkowo zatwierdzone.
- **v7 (odebrany na `master`):** [docs/V7_REPORT.md](../docs/V7_REPORT.md#wznowienie-v7--12-grudnia-2026-r).
