# MathNotes · stan przekazania (v8.1)

## Gałąź, punkty przywracania i stan Git

- **Gałąź robocza:** `review/v8` (zgodna z `origin/review/v8`, gotowa do ponownej niezależnej recenzji zewnętrznej; **nie łączyć z `master` przed odbiorem właściciela**).
- **Główna gałąź produkcyjna:** `master` (odebrany v7, commit `e1aac57`).
- **Punkty przywracania (niemodyfikowane):**
  - `backup/v8-before-claude` → `65ecef86ede788890a119cf5640721e792f1ff22` (snapshot pracy Codexa)
  - `backup/v8-before-gemini` → `78e7e1ac90e3261aa378cbeb48de66616231f265` (snapshot pracy Claude)
- **Zatrzymanie implementacji:** Zgodnie z poleceniem po domknięciu `v8.1` dalsza implementacja jest zatrzymana do czasu zewnętrznej recenzji i decyzji właściciela.

## Zadania zakończone (v8 + poprawki v8.1)

- **Fundament P4 (`v8`):** T22 (kontrakt dostawców i `DeterministicProvider`), T23 (kontekst, `PdfAnchor`, manifest, odpinanie źródeł), T24 (port sekretów, Linux Secret Service, komendy IPC z białą listą i `zeroize`), T25 i T40 (migracje v5/v6, trwała księga budżetu i zgód, `credential_revision`, wyścigi, idempotencja, odzyskiwanie po awarii), produkcyjny kontrakt OCR oraz wieloagentowa konfiguracja (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.codex/`).
- **Poprawki recenzji zewnętrznej (`v8.1`):**
  - **R01 (JPEG):** pełny skan `SOI..EOI` przez wszystkie skany progresywne, odrzucanie danych po `EOI` i metadanych w całym strumieniu, bezpieczne dekodowanie `zune-jpeg 0.5.15` (`DecoderOptions::new_safe()`) i przekodowanie do czystego PNG w `Image::prepare_from_untrusted`. [ocr.rs](src-tauri/src/ai/ocr.rs)
  - **R02 (PNG):** weryfikacja kolejności chunków (`IHDR`/`IDAT`/`IEND`, brak APNG i trailing bytes), CRC-32 oraz pełna dekompresja IDAT przez `png 0.18.1` (limit 64 MiB). [ocr.rs](src-tauri/src/ai/ocr.rs)
  - **R03 (SQLite / `ActiveGuard`):** rozbrajanie `ActiveGuard` dopiero po sukcesie transakcji końcowej i zdjęciu slotu `gate.active`; obsługa błędów zapisu i cofniętego `release()` w `Sink::finish()`/`OcrSink::finish()` z best-effort `interrupted (storage)` bez zwalniania rezerwy oraz testy z restartem procesu. [chat.rs](src-tauri/src/ai/chat.rs)
  - **R04 (Secret Service):** odtwarzalny skrypt izolowanych testów [tools/secrets/run-private-keyring-test.sh](tools/secrets/run-private-keyring-test.sh) (Etap 1 PASS; Etap 2 uczciwie zwraca kod `2` BLOCKED przy braku `gnome-keyring-daemon`).
- **Rozszerzenie dokumentacji przyszłościowej (bez implementacji P5–P10):**
  - [docs/CROSS_PLATFORM_ANALYSIS.md](docs/CROSS_PLATFORM_ANALYSIS.md) — analiza architektury dla Linux, Windows, Android, iOS i WWW, wielostronicowego OCR, synchronizacji bez kopiowania SQLite, sekretów i LaTeX.
  - Zaktualizowane [docs/ROADMAP.md](docs/ROADMAP.md) (P0–P7 uzgodnione z przyszłymi P8–P10), [docs/REQUIREMENTS.md](docs/REQUIREMENTS.md) (przyszłe M1–M3), [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/DECISIONS.md](docs/DECISIONS.md) (propozycje `O05` i `O06` + uzasadnienie `png`/`zune-jpeg`) oraz [docs/TASKS.md](docs/TASKS.md).

## Wyniki testów (Arch Linux x86_64, `rustc 1.100.1`, `--locked --offline`, budżet API = 0)

- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline`: **68 passed, 0 failed, 2 ignored**
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib`: **69 passed, 0 failed, 3 ignored**
- `bash tools/secrets/run-private-keyring-test.sh`: **Etap 1 PASS** (`linux_absent_service_is_unavailable`), **Etap 2 BLOCKED (rc=2)** (brak `gnome-keyring-daemon` na hoście; `ksecretd` wymaga promptu GUI)
- `cargo fmt --check` oraz `cargo clippy --locked --offline --all-targets -- -D warnings`: **0 błędów, 0 ostrzeżeń**
- `pnpm build`: **PASS**
- Szczegóły: [reports/TEST_RESULTS.md](reports/TEST_RESULTS.md) · [reports/REVIEWER.md](reports/REVIEWER.md) · [reports/ARCHITECT.md](reports/ARCHITECT.md)

## Pozostałe blokady i punkty otwarte

1. **Zewnętrzna recenzja v8.1 i decyzja właściciela:** zatwierdzenie poprawek R01–R04, włączenia `review/v8` do `master` oraz rozstrzygnięcie propozycji **O05** (przyspieszenie ścieżki OCR) i **O06** (kierunek P8–P10).
2. **R04 · Etap 2 (`linux_private_keyring_lifecycle_and_lock`):** wymaga uruchomienia [tools/secrets/run-private-keyring-test.sh](tools/secrets/run-private-keyring-test.sh) w środowisku z `gnome-keyring-daemon` (np. Ubuntu 24.04 LTS lub Arch z zainstalowanym `gnome-keyring`).
3. **Otwarte blokady wydaniowe sprzed v8:** redystrybucja i licencje bundla LaTeX (T06b), nadzorca i odbiór Ubuntu 24.04 LTS (T06a), natywne testy Windows oraz korpus odręczny + zgoda budżetowa O03 dla oceny jakości OCR (T07/T42/T32).

## Rekomendowany zakres kolejnego etapu (v9 — po odbiorze v8.1 i zgodzie właściciela)

- **Wariant A (jeśli właściciel zatwierdzi propozycję `O05` — priorytet OCR):** adaptery wizyjne za wspólnym portem `Provider` (OpenAI `T27`, Anthropic `T28`, opcjonalnie Gemini/lokalny za tym samym portem — testowane wyłącznie na syntetycznych odpowiedziach z budżetem 0) + przygotowanie kadru i podglądu pikseli (`T30`) z `Image::prepare_from_untrusted` + przygotowanie do oceny jakości `T07`/`T42` po dostarczeniu próbek odręcznych i osobnej decyzji budżetowej `O03`.
- **Wariant B (ścieżka bazowa P4 bez przyspieszania OCR):** `T36` + `T37` (wersjonowany FTS5/BM25 i ewaluacja bazy P4 na korpusie syntetycznym) oraz `T26` (panel rozmowy z podglądem manifestu, ustawieniami kluczy `ai_credential_*`, domyślnym trybem ręcznym i strumieniem).

## Ograniczenia obowiązujące przy przejęciu pracy

- Nie modyfikować `backup/v8-before-claude` ani `backup/v8-before-gemini`.
- Nie wykonywać `force push`, nie tworzyć archiwów `.tar.gz`/`.zip`, nie scalać do `master` bez odbioru.
- Zachować zerowy budżet rzeczywistych zapytań API w testach.
- Nie rozpoczynać implementacji v9 ani P5–P10 bez wyraźnej zgody właściciela.
