# Raport przeglądu bezpieczeństwa i poprawek · v9 oraz historia v8.1 / v8 / v7

## Przegląd własny v9 (12 grudnia 2026 r.)

> [!IMPORTANT]
> **Brak niezależnej recenzji cross-model w tej sesji:** Cała implementacja oraz kontrola bezpieczeństwa v9 zostały wykonane na jednym modelu (**Gemini 4 Neon**) bez niezależnego modelu recenzującego innego dostawcy. Poniższy przegląd stanowi **samodzielny audyt autora (self-review)** i **nie zastępuje niezależnej recenzji zewnętrznej** — gałąź `review/v9` zostaje przekazana zewnętrznemu recenzentowi do właściwej oceny przed jakimkolwiek odbiorem lub uruchomieniem O03.

### Zweryfikowane obszary bezpieczeństwa v9

| Obszar | Zweryfikowane zabezpieczenia i lokalizacja | Status |
|---|---|---|
| **Prywatność i zero wycieków danych** | Adaptery [openai.rs](../src-tauri/src/ai/openai.rs) (`store: false`) i [anthropic.rs](../src-tauri/src/ai/anthropic.rs) przesyłają wyłącznie dane z `AuthorizedRequest` (jawny manifest lub jeden przygotowany obraz PNG); zero `tools`, zero dostępu do FS. Klucz API trafia wyłącznie w nagłówku `Authorization: Bearer` / `x-api-key`, nigdy w URL, logach, błędach ani SQLite (potwierdzone skanem pliku SQLite w [adapter_tests.rs](../src-tauri/src/ai/adapter_tests.rs)). Zdalne modele w `ai_ocr_catalog` i UI pozostają zablokowane (`live_enabled: false`) do R04/O03. | Zweryfikowane (testy loopback) |
| **Bezpieczeństwo HTTP / TLS** | [http_stream.rs](../src-tauri/src/ai/http_stream.rs): twarde `redirect::Policy::none()` (test `302`), `https_only(true)` w produkcji, dokładne dopasowanie hosta `expected_host` w `validate_endpoint` (odrzucenie `@`, `\r`, `\n`, złego schematu/hosta), timeout połączenia (15 s) i kawałka strumienia (60 s), limit rozmiaru zdarzenia SSE (`1 MiB`) i ciała błędu (`16 KiB`), zero automatycznych ponowień (test licznika żądań HTTP = 1 przy `500`/`429`). | Zweryfikowane (testy loopback) |
| **Autoryzacja, rotacja kluczy i cofnięcie** | `ProviderRegistry` routuje po pełnym `(provider_id, recipient_id, model_id)`. W [chat.rs](../src-tauri/src/ai/chat.rs) zarówno zgoda ręczna (`approve`/`approve_ocr`), jak i zgoda rozmowy wiążą `credential_revision` — rotacja klucza unieważnia zgodę przed wysyłką. Sprawdzenie anulowania i cofnięcia zachodzi atomowo w `admit`/`admit_ocr` oraz tuż przed wysłaniem HTTP w `race_cancel`. | Zweryfikowane |
| **Kontrola kosztów i budżetu** | Rozliczenie `compute_refund` + `settle_usage` w [chat.rs](../src-tauri/src/ai/chat.rs) i [provider.rs](../src-tauri/src/ai/provider.rs) zwraca nadwyżkę wyłącznie dla `Complete`/`Limited` z `Usage.final_report == true` i znanym cennikiem (lub anulowania przed `Started`). Każdy błąd, przerwanie, brak `OcrDraft` lub brak końcowego raportu zużycia zachowuje 100% rezerwacji. | Zweryfikowane |
| **Bezpieczeństwo obrazów OCR (R01/R02/T30)** | [ocr.rs](../src-tauri/src/ai/ocr.rs): jawny `crc32fast` na **każdym** chunku PNG (w tym końcowym `IDAT` i `IEND` — domknięcie uwagi recenzenta v8.1). Dla JPEG odczyt EXIF Orientation (1..=8) przed usunięciem metadanych, **wycięcie wszystkich `APP1..APP15`/`COM` (`strip_jpeg_metadata_segments`) przed przekazaniem strumienia do `zune-jpeg` w trybie ścisłym** (zmniejsza powierzchnię ataku dekodera i eliminuje błędy parsowania EXIF w dekoderze) oraz przekodowanie do czystego PNG związanego SHA-256 ze zgodą. Lokalne komendy IPC [ocr_commands.rs](../src-tauri/src/ai/ocr_commands.rs) mają `deny_unknown_fields`, limit 12 MiB base64 i działają w `spawn_blocking`. | Zweryfikowane |
| **Izolacja D-Bus / Secret Service (R04)** | Skrypt [run-private-keyring-test.sh](../tools/secrets/run-private-keyring-test.sh) używa własnego minimalnego `dbus.conf` bez `<standard_session_servicedirs/>`, eliminując ryzyko aktywacji `ksecretd`/`kwalletd6` użytkownika. Nie modyfikowano KWallet. | **Częściowe — Etap 2 nadal ZABLOKOWANY** |

### Wykryte problemy podczas v9 (naprawione w tej sesji) i pozostałe blokady

1. **Wykryty i naprawiony błąd podczas implementacji T30:** przy dodawaniu testu EXIF Orientation=6 wyszły dwie rzeczy: (a) uszkodzony bajt DQT w ręcznej próbce testowej (zastąpiono autentycznym JPEG 24×12 z czerwonym narożnikiem i weryfikacją pikseli po obrocie), oraz (b) przekazanie segmentów `APP1`/`COM` bezpośrednio do `zune-jpeg` zwiększało powierzchnię ataku — wprowadzono `strip_jpeg_metadata_segments` po pełnym skanie `SOI..EOI` i odczycie EXIF, dzięki czemu `zune-jpeg` dekoduje wyłącznie czysty strumień pikseli w `strict_mode(true)`.
2. **Pozostała blokada bezpieczeństwa — R04 Etap 2 (`linux_private_keyring_lifecycle_and_lock`):** na hoście Arch Linux brak pakietu `gnome-keyring` (`gnome-keyring-daemon`). Zgodnie z zasadami nie instalowano uprzywilejowanych pakietów systemowych bez zgody właściciela.
   - **Wymagane polecenie dla właściciela (Arch Linux):** `sudo pacman -S gnome-keyring`
   - **Następnie powtórzyć:** `bash tools/secrets/run-private-keyring-test.sh`
   - Do czasu zaliczenia Etapu 2 **T24 nie ma pełnego odbioru**, a rzeczywiste wywołania zdalnych API pozostają zablokowane.
3. **Drobna uwaga do rozważenia przed produkcyjnym T32/O03:** w `http_stream::validate_endpoint` warto na kolejnym etapie użyć pełnego parsera URL (`reqwest::Url::parse`) z weryfikacją `scheme() == "https"`, `host_str() == Some(expected_host)`, `username().is_empty()`, `password().is_none()` i `port().is_none()` jako dodatkowej warstwy ponad obecną walidacją tekstową (obecnie wszystkie endpointy produkcyjne są stałymi literałami `OPENAI_ENDPOINT` / `ANTHROPIC_ENDPOINT`, więc nie przyjmują wejścia użytkownika).
4. **Otwarte blokady wydaniowe (bez zmian od v8.1):** nadzorca i odbiór Ubuntu 24.04 LTS (`T06a`), prawa redystrybucji i źródła bundla LaTeX (`T06b`), natywne próby Windows oraz odręczny korpus `T07` + decyzja budżetowa `O03` dla ewaluacji `T42`.

---

## Historia poprawek v8.1 (R01–R04) i wcześniejszych recenzji

- **v8.1 (commit `e82b4f3`):** R01 (JPEG progressive + `zune-jpeg`), R02 (PNG CRC + `png 0.18.1`), R03 (`ActiveGuard` + obsługa błędów SQLite w `finish()`) — warunkowo zatwierdzone przez zewnętrznego recenzenta; R04 pozostało otwarte.
- **v8 (commit `7b82a78`, subagent read-only Gemini 4 Neon High):** wykryto i naprawiono H1, H2 (`credential_revision`), M1–M6, L1–L5.
- **v7 (niezależna recenzja GPT-6.2 Astra):** [docs/V7_REVIEW.md](../docs/V7_REVIEW.md).
