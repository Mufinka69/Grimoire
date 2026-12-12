# Raport przeglądu · v8 (fundament P4) i recenzja v7

## Przegląd bezpieczeństwa i architektury v8 · 12 grudnia 2026 r.

> [!IMPORTANT]
> **Status niezależności recenzji:** W tej sesji nie było dostępnego odrębnego modelu innego dostawcy do niezależnej recenzji cross-model. Przegląd wykonał wydzielony subagent `Security and Architecture Reviewer` w trybie tylko do odczytu (osobna konwersacja bez historii implementacji), działający na tym samym modelu **Gemini 4 Neon (High)**. Nie przedstawiamy tego przeglądu jako zewnętrznej, niezależnej recenzji innego dostawcy — **niezależna recenzja zewnętrzna na GitHubie pozostaje wymagana przed odbiorem v8**.

### Zakres przeglądu
Oceniono prywatność, autoryzację danych, magazyn sekretów, kontrolę kosztów, współbieżność, trwałość, obsługę awarii, idempotencję, granice zaufania oraz zgodność z `docs/ARCHITECTURE.md` i `docs/DECISIONS.md` dla plików `src-tauri/src/ai/*`, `src-tauri/migrations/0005_ai_attempts.sql`, `0006_ai_ledger.sql`, `src-tauri/src/storage/mod.rs`, `src-tauri/src/lib.rs`, `src-tauri/build.rs` oraz `src-tauri/capabilities/default.json`.

### Ustalenia i status poprawek

Brak ustaleń `CRITICAL`. Wykryto 2 `HIGH`, 6 `MEDIUM`, 6 `LOW` oraz 4 uwagi `INFO`.

| ID | Waga | Ustalenie | Lokalizacja | Status i dowód poprawki |
|---|---|---|---|---|
| H1 | HIGH | Wyścig `Chat::revoke()` z `Chat::allow_conversation()` po przedwczesnym zwolnieniu blokady `gate` przed zapisem w SQLite. | `src-tauri/src/ai/chat.rs` | **Naprawione.** `revoke()` trzyma blokadę `gate` przez aktualizację SQLite (kolejność `gate -> db`). Potwierdzone wielowątkowym testem `concurrent_revoke_allow_panic_cleanup_and_conversation_delete_stay_consistent`. |
| H2 | HIGH | Zgoda rozmowy (`ai_consents` / `Grant`) nie wiązała `CredentialRevision` (wymóg `ARCHITECTURE.md:121`), więc rotacja klucza nie unieważniała aktywnej zgody. | `0006_ai_ledger.sql`, `src-tauri/src/ai/chat.rs` | **Naprawione.** Dodano `ai_consents.credential_revision` i weryfikację w `authorize()`/`admit()`. Test `keyed_model_enforces_credentials_and_never_persists_api_key` potwierdza odrzucenie (`Failure::Unapproved`) po rotacji klucza. |
| M1 | MEDIUM | `OcrReview::export_tex()` nie wymagało wcześniejszego `approve()`. | `src-tauri/src/ai/ocr.rs` | **Naprawione.** Dodano `OcrExportError::Unapproved` i wymuszenie `self.approved` przed eksportem. |
| M2 | MEDIUM | `Image::from_prepared` nie weryfikowało wymiarów JPEG `SOF` ani usunięcia metadanych PNG/JPEG (`EXIF`/`tEXt`/`COM`). | `src-tauri/src/ai/ocr.rs` | **Naprawione.** Dodano `validate_png()` i `validate_jpeg()` weryfikujące strukturę chunków, wymiary `SOF0–SOF2` i odrzucające metadane. Potwierdzone testem `image_validator_verifies_jpeg_dimensions_and_rejects_metadata_and_nul_transcripts`. |
| M3 | MEDIUM | Komendy IPC `ai_credential_*` dopuszczały dowolną parę `(provider_id, recipient_id)` spoza katalogu dostawców. | `src-tauri/src/ai/secrets.rs`, `secrets_commands.rs` | **Naprawione.** Dodano jawną białą listę katalogu `CATALOG_CREDENTIAL_SCOPES` i walidację w `parse_catalog_scope()`. |
| M4 | MEDIUM | Brak `impl CredentialStore/CredentialReader for Arc<S>` utrudniał współdzielenie instancji `SystemCredentialStore` i muteksu `operations`; uwaga dot. wywołania z `tokio::spawn_blocking`. | `src-tauri/src/ai/secrets.rs` | **Naprawione / udokumentowane.** Dodano `impl` dla `Arc<S>` oraz udokumentowano granicę `BlockingCredentials` (wątek roboczy OS) vs bezpośrednie `CredentialReader` na `Arc<SystemCredentialStore>` dla kodu async (T26). |
| M5 | MEDIUM | `validate_address()` odrzucało poprawne adresy D-Bus z parametrem `,guid=<hex>`. | `src-tauri/src/ai/secrets/linux.rs` | **Naprawione.** Zaakceptowano opcjonalny poprawny `,guid=<hex>` przy zachowaniu odrzucania obcych gniazd, `;` i innych transportów. |
| M6 | MEDIUM | Panika w `Provider::generate()` mogła pozostawić zajęty slot `gate.active` i próbę w stanie `'running'`. | `src-tauri/src/ai/chat.rs` | **Naprawione.** Wprowadzono RAII `ActiveGuard` z `Drop` sprzątającym `gate.active` i oznaczającym `interrupted` (`internalError`). Potwierdzone testem z `catch_unwind`. |
| L1 | LOW | Przepuszczanie `'\0'`, separatorów linii Unicode (`U+0085/2028/2029`) i brak limitów rozmiaru w `OcrDraft::bind()`. | `src-tauri/src/ai/ocr.rs` | **Naprawione.** Dodano limity liczby elementów/rozmiaru, odrzucanie `'\0'` oraz pełną sanitację `sanitize_comment()`. |
| L2 | LOW | `Chat::narrow()` anulowało również niezależne próby ręczne/OCR oraz wychodziło bez `gate.revoke` przy błędzie blokady `db`. | `src-tauri/src/ai/chat.rs` | **Naprawione.** Ograniczono anulowanie do prób pod daną zgodą (`active.consent == Some(consent)`) i zachowano fail-closed dla błędu `db`. |
| L3 | LOW | `recover_after_restart()` wykonywało trzy osobne `UPDATE` bez transakcji. | `src-tauri/src/ai/mod.rs` | **Naprawione.** Objęto `BEGIN IMMEDIATE; ... COMMIT;`. |
| L4 | LOW | `SetCredentialInput.api_key` nie było zerowane przy przedwczesnym odrzuceniu struktury. | `src-tauri/src/ai/secrets_commands.rs` | **Naprawione.** Dodano `impl Drop for SetCredentialInput` wywołujące `zeroize()`. |
| L5 | LOW | Duplikaty w Secret Service blokowały również `remove()`. | `src-tauri/src/ai/secrets/linux.rs` | **Naprawione.** `remove()` usuwa wszystkie dokładnie pasujące wpisy dla zakresu, przy zachowaniu ścisłego `InvalidEntry` w `read()`/`status()`. |
| L6 | LOW | Brak automatycznego zamykania poprzedniej sesji przy tworzeniu drugiej instancji `Chat` w tym samym procesie. | `src-tauri/src/ai/chat.rs` | **Odnotowane na T26.** W aplikacji produkcyjnej istnieje jedna instancja `Chat` na otwarty profil; w T26 warto dodać jawne zamknięcie sesji przy zamykaniu okna. |

### Otwarte uwagi na kolejne etapy (INFO)
- Rozliczenie raportowanego `Usage` względem konserwatywnej rezerwy oraz wyszukiwanie modeli po pełnym `Target` (nie samym `model_id`) będą wymagane przy podłączaniu rzeczywistych cenników i wielu dostawców w T27/T28.
- Brak testu z żywym, jednorazowym demonem Secret Service (`linux_private_keyring_lifecycle_and_lock`) na tym hoście Arch (brak `gnome-keyring-daemon`).

---

## Historyczna niezależna recenzja v7

Ponowny przegląd v7 wykonał GPT-6.2 Astra; właściciel odebrał czytnik, eksport `.tex`, lokalny skład Arch i prototyp OCR w granicach udokumentowanych prób. Szczegóły i wagi są w raporcie źródłowym [docs/V7_REVIEW.md](../docs/V7_REVIEW.md) oraz [reports/TEST_RESULTS.md](TEST_RESULTS.md).
