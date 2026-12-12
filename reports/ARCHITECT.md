# Architektura · v8 (fundament P4) i stan v7

## Fundament P4 · v8

Szczegółowy opis granic i kontraktu P4 znajduje się w [docs/P4_FOUNDATION.md](../docs/P4_FOUNDATION.md) oraz [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md#kontrakt-dostawcy-ai).

| Obszar | Implementacja i granice |
|---|---|
| Kontrakt dostawcy (T22) | Wspólny trait `Provider` (katalog `ModelSpec` z `model_version`, `execution`, `image_limits`, `requires_credential`; preflight `estimate`; strumień `generate` z jednym zdarzeniem końcowym i brakiem automatycznych ponowień). Instrukcja systemowa (`SystemPolicy`) oddzielona od danych. Publiczna bramka `Chat::new` przyjmuje w v8 wyłącznie `DeterministicProvider` i modele `Execution::Local`. [Port](../src-tauri/src/ai/provider.rs) |
| Kontekst i manifest (T23) | `Source::Note`, `Source::Pdf`, `Source::PdfAnchor` w półotwartych zakresach bajtów UTF-8. Rust czyta dokładnie wskazane wersje, zapisuje SHA-256 i pełne przechodnie pochodzenie historii (`Manifest::history()`). Odpięcie źródła wyklucza zależne tury przy zachowaniu tur niezależnych. [Selektor](../src-tauri/src/ai/context.rs) |
| Magazyn sekretów (T24) | Natywne porty `CredentialStore` i `CredentialReader` (również dla `Arc<S>`). Linux: Secret Service bezpośrednio przez gniazdo Unix `/run/user/{uid}/bus` z kontrolą `peer_cred().uid()`, szyfrowaniem DH i walidacją adresu (w tym `,guid=<hex>`). Każda zmiana klucza tworzy nową `CredentialRevision`. Komendy IPC (`ai_credential_status/set/remove`) akceptują wyłącznie białą listę katalogu dostawców, zerują pamięć wejściową (`zeroize`) i nie zwracają sekretów. Miejsce na adapter Windows (Credential Manager w P7) wyznacza gałąź `#[cfg(not(target_os = "linux"))]`. [Port](../src-tauri/src/ai/secrets.rs) · [Linux](../src-tauri/src/ai/secrets/linux.rs) · [IPC](../src-tauri/src/ai/secrets_commands.rs) |
| Zgoda, budżet i historia (T25/T40) | Migracje SQLite v5 (`ai_conversations`, `ai_attempts`) i v6 (`ai_sessions`, `ai_consents` z `credential_revision`). Porządek blokad: `gate -> db`. Zapis próby, dowodu autoryzacji i atomowej rezerwacji w jednej transakcji przed wywołaniem adaptera. Zgoda rozmowy wiąże odbiorcę, model, `credential_revision`, zakresy i limity (`per_attempt`, `total`). Panika adaptera sprzątana przez RAII `ActiveGuard`. Restart w jednej transakcji oznacza `running -> interrupted (processLost)` i zamyka sesje oraz zgody (`sessionEnd`). [Bramka](../src-tauri/src/ai/chat.rs) · [Migracja v5](../src-tauri/migrations/0005_ai_attempts.sql) · [Migracja v6](../src-tauri/migrations/0006_ai_ledger.sql) |
| Kontrakt przyszłego OCR | Niezależny od SHA-256 próbek syntetycznych. `Image::from_prepared` weryfikuje chunki PNG, wymiary JPEG `SOF0–SOF2` i odrzuca metadane (`eXIf`, `tEXt`, `iTXt`, `zTXt`, `APP1`, `APP13`, `COM`). `OcrDraft` przechowuje bloki tekstu, matematyki i nieczytelnych miejsc (`Block::Illegible`) oraz prostokąty niepewności z sanitacją komentarzy (ochrona przed wstrzyknięciem TeX). `OcrReview` oddziela obraz, wynik rozpoznania i korektę oraz wymusza jawne zatwierdzenie przed eksportem `.tex`. `Chat::prepare_ocr`/`send_ocr` dopuszczają wyłącznie ręczną zgodę (O02) i nie zapisują bajtów obrazu w SQLite. [Kontrakt OCR](../src-tauri/src/ai/ocr.rs) |
| Wieloagentowość | `AGENTS.md` pozostaje wspólnym źródłem zasad; narzędziowe punkty wejścia to `.codex/`, `CLAUDE.md` i `GEMINI.md` (AGY ładuje `AGENTS.md` i `GEMINI.md` natywnie). [AGENTS.md](../AGENTS.md) |

## Dotychczas odebrana architektura · v7

| Obszar | Implementacja i granice |
|---|---|
| Czytnik PDF | PDF.js pobiera ograniczone zakresy przez własny port. Czytnik i indeksacja mają osobne sesje workera. Pozycja, kotwice i indeks są trwałe w SQLite. [Czytnik](../src/features/pdf/PdfReader.tsx) · [Magazyn](../src-tauri/src/pdf_reader.rs) |
| Skład Arch | Opcjonalny adapter składa zapisaną migawkę z przypiętych lokalnych zasobów przez stdin w bubblewrap z cgroup. [Profil](../docs/LATEX_ARCH_LOCAL.md) · [Adapter](../src-tauri/src/latex/arch.rs) |
| Eksport `.tex` | GTK wybiera cel; adapter Linuksa sprawdza tożsamość i stosuje atomową publikację z zachowaniem wypartej wersji przy zmianie ścieżki. [Adapter](../src-tauri/src/tex_export/linux.rs) |
| Prototyp OCR (v7) | Lokalny podgląd i deterministyczny adapter na próbkach `pl-03`/`pl-04`; ręczna korekta i eksport `.tex`. [Prototyp](../docs/OCR_LOCAL_PROTOTYPE.md) |

Arch Linux jest środowiskiem deweloperskim. Nadal otwarte pozostają: redystrybucja i licencje profilu LaTeX, izolacja i instalacja na Ubuntu 24.04, natywne próby Windows oraz ocena rzeczywistej jakości OCR (O03). [Audyt profilu](../docs/LATEX_PL_EN.md) · [Projekt Ubuntu](../docs/LATEX_SUPERVISOR_PROPOSAL.md) · [Przenośność](../docs/WINDOWS_PORTABILITY.md)
