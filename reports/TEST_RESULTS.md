# Wyniki prób · v9 (T27, T28, T30/O05, domknięcie PNG CRC / R04) i historia v8.1 / v7

## Próby v9 · 12 grudnia 2026 r.

**Środowisko:** `Linux 7.3.8-arch1-1 x86_64` (Arch Linux), `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1 (3acc79c0c 2026-11-05)`, Node.js `v26.15.0`, Firefox headless (WebDriver BiDi), tryb offline Rust (`--locked --offline`), **zerowy budżet rzeczywistych zapytań API (0 USD)**.

| Próba | Polecenie / scenariusz | Wynik | Dowód |
|---|---|---|---|
| Testy jednostkowe i integracyjne Rust (profil domyślny) | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --lib` | **73 passed, 0 failed, 2 ignored** (0.64 s) | Obejmuje pełny pakiet loopback HTTP dla OpenAI (T27) i Anthropic (T28), EXIF/obrót/kadr/multipage (T30), PNG CRC (`IHDR`/`IDAT`/`IEND`), lokalne IPC OCR oraz pełną regresję P1–P4 + R01–R03 |
| Testy Rust z `local-latex` | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib` | **74 passed, 0 failed, 3 ignored** (0.62 s) | Pełna regresja `local-latex` + P4 + v9 |
| Formatowanie i Clippy | `cargo fmt --manifest-path src-tauri/Cargo.toml --check` oraz `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --offline --all-targets -- -D warnings` | **0 błędów, 0 ostrzeżeń** | Czysta kompilacja wszystkich celów z `reqwest 0.13`, `base64 0.23`, `crc32fast 1` |
| Przeglądarkowy scenariusz OCR T30 (Firefox BiDi) | `node tests/ocr/check.mjs` (Vite `127.0.0.1:1429` + headless Firefox BiDi `127.0.0.1:9231`) | **PASS** (`Runtime fetch attempts: 0`) | PNG/JPEG, pochodzenie, niepewność, odrzucenie błędnego pliku z zachowaniem korekty, anulowanie, błąd autora, ręczna edycja, eksport `.tex`, obrót +90° ze zmianą SHA-256, reset, wybór modelu, wycena (`2026-12-12`), odrzucenie modelu tekstowego i jawna blokada zdalnego modelu przed zatwierdzeniem/R04/O03. [check.mjs](../tests/ocr/check.mjs) |
| Budowa frontendu (TS + Vite) | `pnpm build` (`tsc && vite build`) | **PASS** (352 ms) | Czysta kompilacja TS i paczki produkcyjnej; importy `@tauri-apps` wyłącznie w `src/platform/tauri/` |
| Walidacja korpusu T07 | `python3 tools/ocr/rehearse.py --validate-only` | **PASS** (`OK: 24 obrazów, 24 przypisane strony, 5 pytań`) | Integralność zestawu kontrolnego v0.1.0 bez regresji |
| R04 · Izolowany test D-Bus / Secret Service | `bash tools/secrets/run-private-keyring-test.sh` | **Etap 1 PASS** (`linux_absent_service_is_unavailable`: 1 passed, 0.04 s); **Etap 2 BLOCKED (`EXIT_CODE=2`)** | Utwardzona izolacja `dbus.conf` bez `<standard_session_servicedirs/>` (zero ryzyka auto-aktywacji `ksecretd`/`kwalletd6`). Etap 2 nadal zablokowany brakiem `gnome-keyring-daemon` na hoście Arch (polecenie dla właściciela: `sudo pacman -S gnome-keyring`). **Test Etapu 2 nie jest zaliczony.** |

### Nowe dowody testowe v9

- **T27 i T28 (kontrakt loopback HTTP):** testy `openai_and_anthropic_pass_shared_contract_chat_ocr_settlement_and_provider_switch` oraz `remote_adapters_enforce_errors_no_retries_no_redirects_cancel_and_manual_key_rotation` i `production_endpoints_require_https_and_exact_recipient_host` w [adapter_tests.rs](../src-tauri/src/ai/adapter_tests.rs) potwierdzają:
  - OpenAI Responses API i Anthropic Messages API za tym samym portem `Provider`, brak `tools`, `store: false`, poprawne nagłówki autoryzacji (`Bearer` / `x-api-key`),
  - przełączanie OpenAI ↔ Anthropic w tej samej rozmowie przy zachowaniu lokalnej historii,
  - wysyłkę OCR z weryfikacją dokładnego SHA-256 zdekodowanego base64 PNG wysłanego w żądaniu HTTP,
  - rozliczenie rzeczywistego `Usage` ze zwrotem nadwyżki rezerwacji (i zachowaniem 100% rezerwacji przy błędach/przerwaniu/niepewnym zużyciu),
  - zero automatycznych ponowień (licznik żądań HTTP = 1 przy `500`/`429`), odrzucenie przekierowania `302` (`redirect::Policy::none()`), obsługę `401`, `429` + `Retry-After`, `400` context limit, `refusal` i urwanego strumienia SSE,
  - natychmiastowe anulowanie przed startem (0 żądań HTTP, pełny zwrot rezerwacji) oraz w trakcie strumienia SSE (utrzymanie rezerwacji),
  - unieważnienie jednorazowej zgody ręcznej po rotacji klucza API (`credential_revision`), blokadę przy zablokowanym magazynie sekretów, wymóg HTTPS + dokładnego hosta w produkcji oraz brak kluczy API w bazie SQLite.
- **Domknięcie PNG CRC (R02):** test `image_validator_enforces_full_jpeg_progressive_and_png_crc_idat_and_sanitization` w [provider/tests.rs](../src-tauri/src/ai/provider/tests.rs) odrzuca uszkodzenie 1 bitu CRC-32 osobno w `IHDR`, końcowym `IDAT` oraz końcowym `IEND` dla obu wejść (`from_prepared` i `prepare_from_untrusted`).
- **T30 / O05 (EXIF, obrót, kadr, multipage, lokalne IPC):**
  - `exif_orientation_rotation_crop_and_multipage_merge_preserve_semantics` w [provider/tests.rs](../src-tauri/src/ai/provider/tests.rs) weryfikuje autentyczny JPEG 24×12 z `APP1 Exif\0\0 Orientation=6` i czerwonym narożnikiem (0..8, 0..6): wynikowy czysty PNG ma wymiary 12×24, brak bajtów `Exif` oraz **zweryfikowane piksele czerwone przesunięte z lewego górnego do prawego górnego narożnika**; dodatkowo testuje obrót +90°, kadrowanie, odrzucenie kadru poza granicami oraz sortowanie i zachowanie notacji autora w `merge_page_latex`.
  - `catalog_and_prepare_rotate_crop_and_estimate_work_without_network` w [ocr_commands.rs](../src-tauri/src/ai/ocr_commands.rs) potwierdza działanie lokalnych komend `ai_ocr_catalog` (`live_enabled: false` dla zdalnych modeli), `ai_ocr_prepare` i `ai_ocr_estimate` bez sieci.

## Historyczne dowody · v8.1 i v7

- **v8.1 (poprawki R01–R04, commit `e82b4f3`):** 68 passed (domyślny) / 69 passed (`local-latex`), `pnpm build` PASS, R01–R03 zamknięte i warunkowo zaakceptowane przez zewnętrznego recenzenta.
- **v7 (odebrany na `master`):** pełne wyniki w [docs/V7_REPORT.md](../docs/V7_REPORT.md#wznowienie-v7--12-grudnia-2026-r). Otwarte pozostają: R04 Etap 2, odbiór Ubuntu 24.04 (T06a), prawa redystrybucji LaTeX (T06b), natywne próby Windows oraz rzeczywista ewaluacja OCR (T07/T42/O03).
