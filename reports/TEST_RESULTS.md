# Wyniki prób · v9.2 (R10–R13, pełny lokalny OCR Ollama, Secret Service, natywny Tauri) i historia v9.1 / v8.1 / v7

## Próby v9.2 · 12 grudnia 2026 r.

**Środowisko:** `Linux 7.3.8-arch1-1 x86_64` (Arch Linux), `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1 (3acc79c0c 2026-11-05)`, `gnome-keyring-daemon`, `/usr/bin/ollama` (zainstalowany; 0 pobranych modeli, demon nieuruchamiany), Node.js `v26.15.0`, Firefox headless (WebDriver BiDi), Xvfb + WebKitGTK (Tauri 2.13 release probe), tryb offline Rust (`--locked --offline`), **zerowy budżet rzeczywistych zapytań API (0 USD)**.

| Próba | Polecenie / scenariusz | Wynik | Dowód |
|---|---|---|---|
| **Rzeczywisty test Secret Service (oba etapy, powtórzony w v9.2)** | `bash tools/secrets/run-private-keyring-test.sh` | **PASS (kod wyjścia `0`)** — Etap 1 `linux_absent_service_is_unavailable`: **PASS** (0.05 s); Etap 2 `linux_private_keyring_lifecycle_and_lock`: **PASS** (0.88 s) | Zapis, odczyt, rotacja klucza, izolacja zakresów, usuwanie, blokada portfela i szyfrowanie DH na jednorazowym `gnome-keyring-daemon` bez aktywacji usług użytkownika i bez dotykania KWallet. |
| **Testy jednostkowe i integracyjne Rust (profil domyślny)** | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --lib` | **83 passed, 0 failed, 2 ignored** (2.16 s) | Zawiera pełne testy regresji **R10–R13**, migrację v6→v7 `0007_ai_actual_spend.sql`, test end-to-end lokalnego OCR Ollama (od PNG z `tEXt` po `.tex` i blokadę podmiany na zdalny model), R05–R09, wspólny kontrakt 4 dostawców oraz regresję P1–P4. |
| **Testy Rust z `local-latex`** | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib` | **84 passed, 0 failed, 3 ignored** (2.16 s) | Pełna regresja `local-latex` + P4 + v9.2. |
| **Formatowanie i Clippy** | `cargo fmt --manifest-path src-tauri/Cargo.toml --check` oraz `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --offline --all-targets -- -D warnings` | **PASS** (0 błędów, 0 ostrzeżeń) | Czysta kompilacja wszystkich celów (w tym z `.retry(reqwest::retry::never())` i nowymi komendami OCR Ollama). |
| **Natywna próba Tauri WebKitGTK (release probe: T02, T05, R13, Ollama IPC)** | `pnpm tauri build --no-bundle --config ... -- --locked --offline` + `xvfb-run ... python3 -B tests/desktop/run-probe.py src-tauri/target/release/mathnotes` | **PASS (`PASS P1`, 0 żądań HTTP z webview)** | W prawdziwym oknie Tauri WebKitGTK przeszły: `library_list`, odmowa `ipc_probe_denied`, blokada CSP `img-src`, kanał T05, `ai_ocr_catalog` (4 dostawców, Ollama niezweryfikowane przed odkryciem), **R13** (PNG z chunkiem `tEXt` `Author\0PrivateUserR13` przy `rotation: 0` → metadane usunięte w 100%, inny SHA-256), `ai_ocr_prepare` (obrót+kadr), `ai_ocr_estimate`, odrzucenie modelu tekstowego oraz bramy lokalnego OCR Ollama (`unapproved`, `unverifiedModel`). [probe.js](../tests/desktop/probe.js) |
| **Przeglądarkowy scenariusz OCR (Firefox BiDi)** | `node tests/ocr/check.mjs` (Vite `127.0.0.1:1420` + headless Firefox BiDi `127.0.0.1:9222`) | **PASS** (`Runtime fetch attempts: 0`) | PNG/JPEG, oczyszczanie metadanych, pochodzenie, niepewność, odrzucenie błędnego pliku, anulowanie, błąd autora, ręczna korekta, eksport `.tex`, obrót/reset, katalog 4 dostawców, wycena R07, odrzucenie modelu tekstowego i jawna blokada zdalna/O03. [check.mjs](../tests/ocr/check.mjs) |
| **Budowa frontendu i izolacja portów Tauri** | `pnpm build` (`tsc && vite build`) + `grep -rn "@tauri-apps" src/` | **PASS** (372 ms) | Czysta budowa; importy `@tauri-apps` wyłącznie w `src/platform/tauri/` (`desktop.ts`, `tex.ts`, `pdf.ts`, `ocr.ts`). |
| **Walidacja korpusu T07** | `python3 tools/ocr/rehearse.py --validate-only` | **PASS** (`OK: 24 obrazów, 24 przypisane strony, 5 pytań`) | Integralność zestawu kontrolnego v0.1.0. |
| **Sprawdzenie zainstalowanych modeli Ollama (read-only)** | Odczyt `~/.ollama/models/manifests`, `/var/lib/ollama/.ollama/models/manifests`, `/usr/share/ollama/.ollama/models/manifests` | **0 zainstalowanych modeli** | Katalog `~/.ollama/models/manifests` istnieje i jest pusty; nie uruchamiano `ollama serve` i nie pobierano wag. |

### Dowody regresji R10–R13 oraz lokalnego przepływu OCR Ollama

- **R10 (`r10_conversation_overrun_no_panic_and_r11_concurrent_refund_never_resurrects_budget`):** budżet rozmowy `2_000`, budżet sesji `50_000`; próba z kosztem rzeczywistym `5_000` (> limit rozmowy) kończy się bez paniki/niedomiaru `u64`, zapisuje `actual_spent = 5_000`, `debited = 2_000`, a kolejna płatna próba w tej rozmowie jest natychmiast odrzucana (`Failure::Budget`) mimo dostępnych `45_000` w budżecie sesji.
- **R11 (`r10_conversation_overrun_no_panic_and_r11_concurrent_refund_never_resurrects_budget` + `actual_spend_migration_upgrades_v6_and_preserves_open_and_settled_ledger`):** w tym samym teście równoległa druga próba rezerwuje `4_000` przed przekroczeniem limitu, pierwsza przekracza budżet sesji `10_000` rzeczywistym kosztem `15_000`, a późniejsze anulowanie drugiej próby (zwrot `4_000`) zwalnia jedynie `open_reserved` i **nie przywraca żadnego budżetu** (`actual_spent = 15_000 > budget = 10_000` → kolejne próby odrzucone także po restarcie profilu). Migracja v6→v7 zachowuje rozliczone wydatki i otwarte rezerwacje z kopią zapasową SQLite.
- **R12 (`r12_ollama_pre_inference_verification_blocks_remote_swap_digest_change_and_oversized_metadata`):**
  - podmiana lokalnego modelu na zdalny (`remote_host` w `/api/show`) po wcześniejszym `discover_loopback` blokuje inferencję przed `POST /api/chat` (`chat_hits == 0`),
  - zmiana `digest` w `/api/tags` po wykryciu blokuje inferencję przed `POST /api/chat`,
  - błąd HTTP 500 z `/api/show` blokuje inferencję (fail-closed),
  - odpowiedź `/api/tags` > 1 MiB zostaje odrzucona przez `read_bounded_body`,
  - niezweryfikowany model ze statycznego katalogu (`model_version: None`) jest odrzucany przed jakimkolwiek żądaniem sieciowym.
- **R13 (`r13_untransformed_png_with_text_metadata_is_stripped_and_reencoded` + natywna sonda WebKitGTK `tests/desktop/probe.js`):** nieprzekształcony PNG (`rotation: 0, crop: None`) z wstrzykniętym poprawnym CRC chunkiem `tEXt` (`Author\0PrivateUserR13`) przechodzi bezwarunkowo przez natywny `ai_ocr_prepare` → `tEXt` i wartość prywatna zostają całkowicie usunięte, `prepared.sha256 != raw_sha256`, a oczyszczony PNG przechodzi `ai_ocr_estimate`.
- **Pełna ścieżka lokalnego OCR Ollama (`local_ollama_ocr_end_to_end_pipeline_manifest_approval_draft_edit_and_tex_export`):** PNG z chunkiem `tEXt` → `prepare_image_dto` (usunięcie metadanych) → `discover_ollama_into_state` (przypięty digest) → `prepare_ollama_manifest_with_profile` (niezmienny manifest wiążący `image_sha256` i `digest`) → odrzucenie bez `confirmed_by_user` lub ze złym `manifest_hash` → `run_ollama_ocr_dto` (kontrolowany serwer loopback, 0 metadanych w przesłanych bajtach, zwrot `OcrDraft` z polskimi znakami, błędem autora `a_{2}+1 &= 3` i blokiem `illegible`) → ręczna korekta → eksport samodzielnego `.tex` → test negatywny podmiany modelu na zdalny po przygotowaniu manifestu (`status == failed`, 0 dodatkowych `POST /api/chat`).

### Próby niewykonane (jawnie odnotowane)

- **Rzeczywiste wywołania zewnętrznych API (OpenAI, Anthropic, Gemini)** oraz **pobieranie/uruchamianie rzeczywistych wag Ollama na GPU AMD Radeon 16 GB VRAM** — celowo niewykonane (budżet = 0 USD, zakaz pobierania modeli i zakaz produkcyjnego OCR na prywatnych danych bez zgody właściciela).
- **Pełny odbiór Ubuntu 24.04 LTS (`T06a`), redystrybucja bundla LaTeX (`T06b`), natywne próby Windows** — pozostają otwarte bez zmian.
- **Niezależna recenzja cross-model** — w tej sesji wykonano wyłącznie samodzielny audyt na Gemini 4 Neon.

## Historyczne dowody · v9.1, v9, v8.1 i v7

- **v9.1 (`fd4937f`):** R05–R09, T38a, T38b — 78 passed (domyślny) / 79 passed (`local-latex`), oba etapy Secret Service PASS.
- **v8.1 (`e82b4f3`):** R01–R03 warunkowo zatwierdzone.
- **v7 (odebrany na `master`):** [docs/V7_REPORT.md](../docs/V7_REPORT.md#wznowienie-v7--12-grudnia-2026-r).
