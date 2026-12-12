# Wyniki prób · v8 (fundament P4) i dowody v7

## Próby v8 · 12 grudnia 2026 r.

**Środowisko:** `Linux 7.3.8-arch1-1 x86_64` (Arch Linux), `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1 (3acc79c0c 2026-11-05)`, tryb offline (`--locked --offline`), **zerowy budżet rzeczywistych zapytań API** (zero połączeń sieciowych z zewnętrznymi dostawcami AI).

| Próba | Polecenie / scenariusz | Wynik | Dowód |
|---|---|---|---|
| Testy jednostkowe i integracyjne Rust (profil domyślny) | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline` | **67 passed, 0 failed, 2 ignored** (0.22 s) | [provider/tests.rs](../src-tauri/src/ai/provider/tests.rs) · [chat/tests.rs](../src-tauri/src/ai/chat/tests.rs) · [secrets/tests.rs](../src-tauri/src/ai/secrets/tests.rs) · [secrets_commands.rs](../src-tauri/src/ai/secrets_commands.rs) · [storage/tests.rs](../src-tauri/src/storage/tests.rs) |
| Testy Rust z `local-latex` | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib` | **68 passed, 0 failed, 3 ignored** (0.23 s) | Regresja modułów v7 + nowe moduły P4 |
| Linux Secret Service — brak demona na prywatnej sesji D-Bus | Prywatny `dbus-daemon` w `/tmp/mathnotes-t24.*`, `cargo test ... ai::secrets::tests::linux_absent_service_is_unavailable -- --ignored --exact` | **1 passed, 0 failed** (0.04 s) | [secrets/tests.rs](../src-tauri/src/ai/secrets/tests.rs) |
| Formatowanie i Clippy | `cargo fmt --check` oraz `cargo clippy --locked --offline --all-targets -- -D warnings` | **0 błędów, 0 ostrzeżeń** | Czysty build `dev` i `test` |
| Budowa frontendu (regresja TS + Vite) | `pnpm build` (`tsc && vite build`) | **PASS** (610 ms) | Brak regresji UI/TS |
| Skrypt lokalnego składu Arch (z początku v8) | `--check` na przypiętym profilu v7 i odrzucenie starszego binarium | **PASS** | [Procedura Arch](../docs/LATEX_ARCH_LOCAL.md#przygotowanie-deweloperskie) |

### Zakres zweryfikowany nowymi testami v8

- **T22 (`ai::provider::tests`):** katalog modeli, oddzielenie polityki od danych, estymacja, strumień zdarzeń, limit wyjścia z zachowaniem UTF-8, `RateLimited`, `Refused`, `Transport`, `IncompleteResponse`, anulowanie przed i po pierwszej delcie, brak możliwości wizyjnych, brak poświadczenia (`Authentication`).
- **T23 (`ai::chat::tests`):** przypinanie rewizji dwóch notatek, stron PDF i zaznaczenia `Source::PdfAnchor`, skróty SHA-256, publiczny podgląd `Manifest::history()`, odpięcie źródła wykluczające zależne tury przy zachowaniu tur niezależnych, przycinanie opcjonalnej historii do limitu kontekstu.
- **T24 (`ai::secrets::tests`, `ai::secrets_commands::tests`, `ai::chat::tests`):** walidacja zakresu (w tym biała lista katalogu w IPC) i klucza, redakcja w `Debug`, walidacja adresu D-Bus (w tym `,guid=<hex>`, odrzucenie TCP/obcych gniazd), uszkodzone wpisy, rotacja `CredentialRevision`, brak znacznika testowego w SQLite (`profile.sqlite3`/WAL/SHM), w `Attempt`, `Manifest`, `authorization` i odpowiedziach JSON IPC, blokada wysyłki przy `Missing`/`Locked`/`Unavailable` przed rezerwacją budżetu.
- **T25 i T40 (`ai::chat::tests`, `storage::tests`):** migracje v4→v6 i v5→v6 z kopią zapasową, trwały zapis `ai_sessions` i `ai_consents` (w tym `credential_revision`), odrzucenie powtórzonego wysłania (`Duplicate`), wyścig równoległych rezerwacji bez przekroczenia budżetu, wyścig `revoke()`/`allow_conversation()`, zawężenie zakresu (`narrow`) i fail-closed przy błędzie zapisu, unieważnienie zgody rozmowy po rotacji klucza, anulowanie przed startem ze zwrotem rezerwy w pamięci i SQLite, utrata procesu po `admit` (`Interrupted`/`processLost` bez zwolnienia rezerwy i zamknięcie zgód `sessionEnd`), sprzątanie po panice adaptera (`ActiveGuard`) oraz kaskadowe usuwanie rozmowy przy `foreign_keys = ON`.
- **Kontrakt OCR (`ai::provider::tests`, `ai::chat::tests`):** walidacja chunków PNG i wymiarów JPEG `SOF0–SOF2`, odrzucenie metadanych (`tEXt`, `APP1`/EXIF), dowolny obraz PNG poza `pl-03`/`pl-04` na niezależnym adapterze testowym, obsługa całkowicie nieczytelnego kadru i `Block::Illegible`, sanitacja wielowierszowych etykiet i separatorów Unicode, odrzucenie znaków NUL, ręczna korekta w `OcrReview` oddzielona od rozpoznania, wymuszenie `approve()` przed `export_tex()` oraz zachowanie polskich znaków i błędów autora.

### Ograniczenia prób v8

- Test `ai::secrets::tests::linux_private_keyring_lifecycle_and_lock` jest nadal ignorowany w tym środowisku, ponieważ na hoście nie zainstalowano `gnome-keyring-daemon` (nie modyfikowano prywatnego portfela `kwalletd6` użytkownika).
- Nie uruchamiano płatnych zapytań zewnętrznych API ani rzeczywistych modeli OCR (budżet = 0).

## Historyczne dowody odebranego zakresu · v7

Wyniki pochodzą z prób v7 na Arch Linux x86_64 ([Raport v7](../docs/V7_REPORT.md#wznowienie-v7--12-grudnia-2026-r)):

| Próba | Wynik i dowód |
|---|---|
| Budowa i Rust | Obie budowy Tauri `--no-bundle`, format i Clippy przeszły (36 testów zwykłej konfiguracji, 37 z `local-latex` + test z rzeczywistym profilem). |
| Czytnik i edytor | Firefox oraz natywny WebKitGTK przeszły scenariusze z restartem i 500-stronicowym PDF bez sieci. [Czytnik](../tests/desktop/reader_flow.py) · [Edytor](../tests/desktop/editor_flow.py) · [Firefox](../tests/browser/workspace.mjs) |
| Izolacja i skład | Odtworzono przypięty Tectonic; przeszły kontrole plików, sieci, czasu, pamięci, tmpfs i anulowania. [Korpus](../tools/latex-pl-en/check.py) |
| Eksport i OCR (v7) | GTK potwierdził zapis UTF-8 i potwierdzoną podmianę; Firefox potwierdził zero wywołań `fetch`. [GTK](../tests/desktop/tex_flow.py) · [Firefox](../tests/ocr/check.mjs) |
| IPC i CSP | Wydaniowy webview uzyskał `PASS P1`. [Scenariusz](../tests/desktop/run-probe.py) |

Nadal otwarte pozostają: odbiór instalacyjny i izolacyjny Ubuntu 24.04, natywne próby Windows, warunki redystrybucji profilu LaTeX oraz ocena rzeczywistej jakości OCR. [Blokady wydania](../docs/V7_REPORT.md#blokady-wydania)
