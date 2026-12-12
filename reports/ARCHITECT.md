# Architektura · v8.1 (fundament P4 + poprawki R01–R04) i stan v7

## Fundament P4 · v8 / v8.1

Szczegółowy opis granic i kontraktu P4 znajduje się w [docs/P4_FOUNDATION.md](../docs/P4_FOUNDATION.md) oraz [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md#kontrakt-dostawcy-ai).

| Obszar | Implementacja i granice |
|---|---|
| Kontrakt dostawcy (T22) | Wspólny trait `Provider` (katalog `ModelSpec` z `model_version`, `execution`, `image_limits`, `requires_credential`; preflight `estimate`; strumień `generate` z jednym zdarzeniem końcowym i brakiem automatycznych ponowień). Instrukcja systemowa (`SystemPolicy`) oddzielona od danych. Publiczna bramka `Chat::new` przyjmuje wyłącznie `DeterministicProvider` i modele `Execution::Local`. [Port](../src-tauri/src/ai/provider.rs) |
| Kontekst i manifest (T23) | `Source::Note`, `Source::Pdf`, `Source::PdfAnchor` w półotwartych zakresach bajtów UTF-8. Rust czyta dokładnie wskazane wersje, zapisuje SHA-256 i pełne przechodnie pochodzenie historii (`Manifest::history()`). Odpięcie źródła wyklucza zależne tury przy zachowaniu tur niezależnych. [Selektor](../src-tauri/src/ai/context.rs) |
| Magazyn sekretów (T24, R04) | Natywne porty `CredentialStore` i `CredentialReader` (również dla `Arc<S>`). Linux: Secret Service bezpośrednio przez gniazdo Unix `/run/user/{uid}/bus` z kontrolą `peer_cred().uid()`, szyfrowaniem DH i walidacją adresu (w tym `,guid=<hex>`). Komendy IPC (`ai_credential_status/set/remove`) z białą listą katalogu dostawców i zerowaniem pamięci (`zeroize`). Odtwarzalna procedura izolowanych testów D-Bus: [run-private-keyring-test.sh](../tools/secrets/run-private-keyring-test.sh). [Port](../src-tauri/src/ai/secrets.rs) · [Linux](../src-tauri/src/ai/secrets/linux.rs) · [IPC](../src-tauri/src/ai/secrets_commands.rs) |
| Zgoda, budżet i trwałość (T25/T40, R03) | Migracje SQLite v5 (`ai_conversations`, `ai_attempts`) i v6 (`ai_sessions`, `ai_consents` z `credential_revision`). Porządek blokad: `gate -> db`. Atomowa transakcja rezerwacji przed wywołaniem adaptera. `ActiveGuard` rozbrajany wyłącznie po pomyślnej finalizacji transakcji i zdjęciu slotu `gate.active`; błędy zapisu w `Sink::finish()`/`OcrSink::finish()` cofają transakcję, zachowują rezerwację i w best-effort oznaczają `interrupted (storage)`. Restart w jednej transakcji zamyka `running -> interrupted (processLost)` oraz kończy sesje i zgody (`sessionEnd`). [Bramka](../src-tauri/src/ai/chat.rs) · [Migracja v5](../src-tauri/migrations/0005_ai_attempts.sql) · [Migracja v6](../src-tauri/migrations/0006_ai_ledger.sql) |
| Kontrakt i sanitacja OCR (R01–R02) | Niezależny od SHA-256 próbek syntetycznych. `Image::prepare_from_untrusted` i `Image::from_prepared` wykonują pełne dekodowanie w limitach (8 MiB, 64 MiB pikseli, 8192 px, 16 Mpx, 64 skany JPEG): `png 0.18.1` (CRC-32, kolejność `IHDR`/`IDAT`/`IEND`, brak APNG i danych po `IEND`) oraz `zune-jpeg 0.5.15` (`DecoderOptions::new_safe()`, pełny skan `SOI..EOI` przez wszystkie skany progresywne, brak trailing bytes po `EOI`, odrzucanie metadanych w całym strumieniu) z przekodowaniem do czystego PNG bez metadanych. `OcrDraft` + `OcrReview` (wymagane `approve()` przed `export_tex()`) + `Chat::prepare_ocr`/`send_ocr` (wyłącznie ręczna zgoda O02). [Kontrakt OCR](../src-tauri/src/ai/ocr.rs) |
| Przyszła wieloplatformowość i priorytet OCR | Analiza wariantów dla Linux, Windows, Android, iOS i WWW (P8–P10), wielostronicowego OCR z aparatu, synchronizacji bez kopiowania pliku SQLite, magazynów sekretów bez synchronizacji kluczy oraz propozycja przyspieszenia OCR (`O05`) — wyłącznie dokumentacja do decyzji właściciela. [Analiza](../docs/CROSS_PLATFORM_ANALYSIS.md) · [Decyzje](../docs/DECISIONS.md) |

## Dotychczas odebrana architektura · v7

| Obszar | Implementacja i granice |
|---|---|
| Czytnik PDF | PDF.js pobiera ograniczone zakresy przez własny port; pozycja, kotwice i indeks są trwałe w SQLite. [Czytnik](../src/features/pdf/PdfReader.tsx) · [Magazyn](../src-tauri/src/pdf_reader.rs) |
| Skład Arch | Opcjonalny adapter składa zapisaną migawkę z przypiętych lokalnych zasobów przez stdin w bubblewrap z cgroup. [Profil](../docs/LATEX_ARCH_LOCAL.md) · [Adapter](../src-tauri/src/latex/arch.rs) |
| Eksport `.tex` | GTK wybiera cel; adapter Linuksa sprawdza tożsamość i stosuje atomową publikację. [Adapter](../src-tauri/src/tex_export/linux.rs) |
| Prototyp OCR (v7) | Lokalny podgląd i deterministyczny adapter na próbkach `pl-03`/`pl-04`; ręczna korekta i eksport `.tex`. [Prototyp](../docs/OCR_LOCAL_PROTOTYPE.md) |
