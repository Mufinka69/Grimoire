# MathNotes · stan przekazania (v8)

## Gałąź, punkty przywracania i stan Git

- **Gałąź robocza:** `review/v8` (zgodna z `origin/review/v8`).
- **Główna gałąź produkcyjna:** `master` (odebrany v7, commit `e1aac57`). Nie wprowadzać v8 do `master` przed niezależną recenzją i odbiorem właściciela.
- **Punkty przywracania (niemodyfikowane):**
  - `backup/v8-before-claude` → `65ecef86ede788890a119cf5640721e792f1ff22` (snapshot pracy Codexa)
  - `backup/v8-before-gemini` → `78e7e1ac90e3261aa378cbeb48de66616231f265` (snapshot pracy Claude)
- **Ostatni commit kodu przed aktualizacją dokumentacji:** `7b82a7837a0e8ae4bf0f99bec791a4795bc5e293` (po nim commit z aktualizacją dokumentacji, raportów i tego pliku).

## Zadania zakończone w ramach v8 (gotowe do niezależnej recenzji i odbioru)

- **Skrypt lokalnego składu Arch:** `--check` na przypiętym profilu v7 przeszedł i odrzucił starsze binarium. [Procedura](docs/LATEX_ARCH_LOCAL.md#przygotowanie-deweloperskie)
- **T22 · Kontrakt dostawców AI:** port `Provider`, `ModelSpec` (z `model_version`, `image_limits`, `requires_credential`), estymacja, strumień zdarzeń, anulowanie, mapowanie błędów i `DeterministicProvider`. [provider.rs](src-tauri/src/ai/provider.rs)
- **T23 · Kontekst i manifest:** `Source::Note`, `Source::Pdf`, `Source::PdfAnchor`, półotwarte zakresy UTF-8, SHA-256, publiczny wgląd `Manifest::history()`, usuwanie zależnych tur po odpięciu źródła i przycinanie historii do limitu kontekstu. [context.rs](src-tauri/src/ai/context.rs)
- **T24 · Magazyn kluczy API (implementacja + IPC + D-Bus bez demona):** `CredentialStore`/`CredentialReader` (+ `Arc<S>`), Linux Secret Service po gnieździe Unix (UID + DH + `,guid=`), komendy IPC `ai_credential_status/set/remove` z białą listą katalogu i zerowaniem pamięci (`zeroize`), brak wycieków do SQLite/IPC/logów, punkt rozszerzenia dla Windows. [secrets.rs](src-tauri/src/ai/secrets.rs) · [secrets_commands.rs](src-tauri/src/ai/secrets_commands.rs)
- **T25 i T40 · Historia, zgoda i trwały budżet:** migracje v5 i v6 (`ai_conversations`, `ai_attempts`, `ai_sessions`, `ai_consents` z `credential_revision`), atomowa rezerwacja w transakcji przed adapterem, wyścigi rezerwacji i `revoke`/`allow_conversation`, rotacja klucza unieważniająca zgodę rozmowy, idempotencja (`Duplicate`), RAII `ActiveGuard` przy panice, transakcyjne odzyskiwanie po restarcie (`processLost`/`sessionEnd`). [chat.rs](src-tauri/src/ai/chat.rs)
- **Produkcyjny kontrakt przyszłego OCR:** niezależny od SHA-256 próbek syntetycznych, walidacja PNG/JPEG bez metadanych (`EXIF`/`tEXt`/`COM`), `Block::Illegible`, obsługa nieczytelnych kadrów, sanitacja komentarzy, `OcrReview` z wymuszeniem `approve()` przed `export_tex()`, zachowanie polskich znaków i błędów autora, bramka `Chat::prepare_ocr`/`send_ocr` (wyłącznie ręczna zgoda O02, brak bajtów obrazu w SQLite). [ocr.rs](src-tauri/src/ai/ocr.rs)
- **Wieloagentowa konfiguracja repozytorium:** `AGENTS.md` jako nadrzędne źródło zasad, zachowane `.codex/`, dodane `CLAUDE.md` i `GEMINI.md` z `@AGENTS.md` (AGY ładuje `AGENTS.md` i `GEMINI.md` natywnie).

## Wyniki testów (Arch Linux x86_64, `rustc 1.100.1`, tryb offline, budżet API = 0)

- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline`: **67 passed, 0 failed, 2 ignored**
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib`: **68 passed, 0 failed, 3 ignored**
- Prywatna sesja `dbus-daemon` (brak Secret Service): `ai::secrets::tests::linux_absent_service_is_unavailable`: **1 passed, 0 failed**
- `cargo fmt --check` oraz `cargo clippy --locked --offline --all-targets -- -D warnings`: **0 błędów, 0 ostrzeżeń**
- `pnpm build`: **PASS**
- Szczegóły: [reports/TEST_RESULTS.md](reports/TEST_RESULTS.md) · [reports/REVIEWER.md](reports/REVIEWER.md) · [reports/ARCHITECT.md](reports/ARCHITECT.md)

## Znane problemy, ograniczenia i otwarte blokady

1. **Brak niezależnej recenzji cross-model dla v8:** przegląd bezpieczeństwa wykonano w osobnym kontekście read-only na tym samym modelu (Gemini 4 Neon High) i naprawiono wszystkie zgłoszone H1–H2, M1–M6, L1–L5. Wymagana jest niezależna recenzja zewnętrzna na GitHubie przed włączeniem do `master`.
2. **T24 test z żywym jednorazowym demonem Secret Service (`linux_private_keyring_lifecycle_and_lock`):** pozostał ignorowany na tym hoście Arch (brak `gnome-keyring-daemon`; nie dotykano prywatnego `kwalletd6` użytkownika). Do uruchomienia w środowisku z jednorazowym demonem Secret Service (np. Ubuntu 24.04 lub Arch z `gnome-keyring`).
3. **Otwarte blokady wydaniowe sprzed v8 (niezależne od fundamentu P4):**
   - publiczna redystrybucja i licencje silnika Tectonic oraz bundla PL+EN (T06b),
   - izolacja nadzorcy i odbiór instalacyjny na Ubuntu 24.04 LTS (T06a),
   - natywne próby Windows (T06, T24 Credential Manager, zapis plików, WebView2),
   - rzeczywista jakość OCR, korpus odręczny i decyzja O03 (T07/T42/T32).

## Następne konkretne zadanie

1. **Odbiór v8:** przekazać gałąź `review/v8` do niezależnej recenzji zewnętrznej i odbioru właściciela (wraz z opcjonalnym uruchomieniem `linux_private_keyring_lifecycle_and_lock` na jednorazowym demonie Secret Service).
2. **Po odbiorze v8 (kolejny etap P4, bez rozpoczynania P5/P7/v9 bez zgody właściciela):**
   - **T36 + T37:** wersjonowany podział i dobór FTS5/BM25 po wersjach wybranych źródeł i ewaluacja bazy P4 na syntetycznym korpusie,
   - **T26:** panel rozmowy (wybór kontekstu i modelu, podgląd manifestu, ustawienia kluczy przez `ai_credential_*`, oba tryby zgody z domyślnym trybem ręcznym, cofanie, strumień),
   - następnie **T27 + T28** (adaptery OpenAI i Anthropic za portem `Provider`, z wyszukiwaniem po pełnym `Target` i rozliczeniem cennikowym).

## Wymagania i ograniczenia istotne dla kontynuacji

- Nie modyfikować gałęzi `backup/v8-before-claude` ani `backup/v8-before-gemini`.
- Nie wykonywać `force push` ani nie tworzyć archiwów `.tar.gz`/`.zip`.
- Zachować zerowy budżet rzeczywistych zapytań zewnętrznych API w testach.
- Nie rozpoczynać P5, P7 ani v9 bez wyraźnej zgody właściciela.
- Nie deklarować obsługi Windows ani rzeczywistej jakości OCR bez natywnych/jakościowych prób.
