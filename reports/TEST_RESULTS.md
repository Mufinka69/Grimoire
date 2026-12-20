# Wyniki prób · v10.4.1

**19–20 grudnia 2026 r.** Arch Linux x86_64 (`7.3.8-arch1-1`), `rustc 1.100.1`, Node `26.15.0`, pnpm `12.28.0`. Gałąź `review/v10.4.1`, baza `93d04673c5e7a7e9c3e881c3bbaf6510970d7009`. Budżet rzeczywistych zewnętrznych API **0 USD**, zero wysłanych prywatnych notatek i zero pobranych modeli. Próby z dodatnim syntetycznym limitem i kluczem wykonywano na atrapach loopback lub w przestrzeni sieciowej z samym `lo`, z jednorazowymi profilami. Rzeczywista inferencja dotyczyła wcześniej zainstalowanego lokalnego Qwen3-VL Instruct.

## Zaliczone próby końcowe

| Próba | Wynik i dowód |
|---|---|
| `cargo test --locked --offline --manifest-path src-tauri/Cargo.toml` | **PASS, 107/107**, 0 nieudanych, 4 ignorowane przez konfigurację zestawu. Mocki wszystkich dostawców, bramka zgody, anulowanie, zliczanie tokenów, niepełne odpowiedzi, SQLite i pełna regresja domenowa. |
| Rust z `--features local-latex` | **PASS, 108/108**, 0 nieudanych, 5 ignorowanych przez konfigurację zestawu. Testy T14/T15, kontrakty i lokalny pomocnik. |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` i `cargo clippy --locked --offline --manifest-path src-tauri/Cargo.toml --all-features --all-targets -- -D warnings` | **PASS**. Końcowy Clippy bez ostrzeżeń. |
| `cloud_ocr_native_manifest_gate_binds_approval_budget_and_request_for_all_providers` | **PASS**. Trzy lokalne serwery/adaptery, odmowa i spóźniona akceptacja po cancel, powtórzenie, zmieniony hash, zerowy limit, 401/429, błędy JSON, zgodność odbiorcy i wersji manifestu z żądaniem, `MEDIA_RESOLUTION_HIGH`/1120 i `standard_only`. Brak transmisji przy odmowie. |
| `cloud_gemini_malformed_usage_timeout_and_cancel_keep_reservation`, `cloud_ocr_cumulative_usage_and_storage_failure_keep_known_overrun` | **PASS**. Niepełne/sprzeczne liczniki, timeout i cancel przed nagłówkami, ≥rezerwacja, znane przekroczenie Gemini 449760 µUSD, liczniki kumulacyjne Claude 5100 µUSD. Awaria końcowego UPDATE z triggerem w SQLite, przechowane 199840 µUSD i odmowa kolejnego żądania. Istniejące R06–R11 nadal zaliczone. |
| `bash tools/secrets/run-private-keyring-test.sh` | **PASS**. Dwa testy ignorowane w zwykłym zestawie uruchomiono osobno, po 1 zaliczonym. Brak usługi (0,04 s) i jednorazowy odblokowany/zablokowany keyring (0,87 s), wyłącznie syntetyczny klucz. |
| `pnpm build` | **PASS**. TypeScript + Vite. Ostrzeżenie rozmiaru chunka PDF.js >500 kB. |
| `node tests/editor/preview.mjs`, `node tests/editor/validation.mjs`, `node tests/ocr/cloud-port.mjs` | **PASS**. 6 przypadków T10, walidacja poprawnego/nieobsługiwanego/błędnego LaTeX i ograniczenie strukturalnych diagnostyk dla 256 KiB niepoprawnego tekstu. Routing cancel do właściwego dostawcy wraz z powtórzeniem i blokadą podwójnego uruchomienia. |
| `python3 -B -m unittest discover -s tests/ocr -p 'test_real_benchmark_*.py'` oraz `python3 -B tools/ocr/rehearse.py --validate-only` | **PASS, 12 testów**, 24 obrazy, 24 przypisane strony, 5 pytań. Nowe próby dowodu authorization, literalnego potwierdzenia właściciela, markerów generatora i odmowy poza splitem. Żaden test nie uruchamiał prywatnego benchmarku. |
| Firefox BiDi workspace, `--library`, `--editor`, `--pdf`, `tests/ocr/check.mjs` | **PASS, 5 scenariuszy**. Workspace 800×600/1280×800, klawiatura i błędy profilu. Biblioteka obejmuje rzeczywiste kliknięcie ikony/nazwy, aktywację, osobny chevron, menu, drag, klawiaturę, breadcrumbs i trwałość rozwinięcia. Edytor, autosave, konflikt i T14/T15, PDF/indeks/pozycja. OCR obejmuje pełny podgląd pionowy, blokadę roboczego i błędnego kadru, świeżą zgodę, granicę długości, znak spoza BMP, ochronę niewyeksportowanego tekstu i 0 prób runtime fetch. |
| `pnpm tauri build --no-bundle -- --locked --offline` | **PASS**, świeże binarium release. Znacznik `MATHNOTES_FRONTEND_KIND=app;SCHEMA_VERSION=10;IPC_OLLAMA_STATUS=1`. SHA-256 `2a3feaf75606d91651b6a58ce9bfac87b5c140ce366cf205ae12e6f566d649a7`. Ostrzeżenie identyfikatora `.app` dla macOS. |
| Natywne release Tauri: `library_flow.py`, `editor_flow.py`, `reader_flow.py`, `tex_flow.py --export-only` | **PASS, 4 scenariusze** w Xvfb/D-Bus z odciętą siecią. Folder przełącza się fizycznym kliknięciem, zachowuje stan po restarcie i podczas menu. Drag, breadcrumbs, szerokość, edytor, SIGKILL/restart, historia i zapis, 500-stronicowy PDF, indeks, kotwica po obrocie, eksport UTF-8 i odmowa nadpisania. |
| Natywne release `cloud_ocr_flow.py` oraz `cloud_ocr_flow.py --native-consent` | **PASS, 2 scenariusze**. Pierwszy przy budżecie 0 USD, drugi z syntetycznym kluczem i limitem 500000 µUSD wewnątrz bubblewrap (prywatny `/run/user/1000`, D-Bus pod przypiętą ścieżką, tożsamość procesu gnoma-keyring sprawdzona przed wpisaniem klucza, tylko `lo`). Próba niezastosowanego zaznaczenia w aktywnej chmurze kończy się blokadą. Zaakceptowanie checkboxa po odrzuceniu kadru pokazuje natywny dialog z pełnym SHA-256 i możliwością pełnego rozmiaru. Odmowa w GTK pozostawia zero `ai_attempts` i zachowany wcześniejszy LaTeX. |
| Natywna sonda IPC/CSP `run-probe.py` | **PASS P1** na osobnym binarium debug z produkcyjną stroną próbną (znacznik `probe`, schema 10) w bubblewrap z odciętą siecią. Jedno kontrolne żądanie HTTP na loopback, zero z webview. Odmowa niedozwolonego IPC, CSP img-src, stany kolejki, manifest i blokada cloud przy zerowym budżecie. Release aplikacji sprawdzono w pozostałych scenariuszach. |
| `XDG_RUNTIME_DIR=/tmp bash tools/ocr/run-ollama-isolated.sh --verify-only` | **PASS**. ENETUNREACH dla IPv4/IPv6, prywatny loopback, wagi RO, token niewidoczny w sandboxie, odmowa 403 bez tokenu, z Origin i dla /api/pull, wzajemny HMAC. |
| `tests/desktop/live_ocr_flow.py` | **PASS**, rzeczywiste lokalne OCR w świeżym release `qwen3-vl:8b-instruct`, porcie 11451, izolowany mostek HMAC i zewnętrzna przestrzeń bubblewrap z samym loopback. Syntetyczne zdjęcie R13, 83 znaki LaTeX, zachowana korekta, eksport `.tex` (367 B) i anulowanie. Brak twierdzenia o jakości na realnym korpusie. |

Niezależny recenzent uruchomił osobno podstawę `93d04673` z `cargo test --offline --locked --lib ai::` (60 zaliczonych, 4 pominięte, 0 błędów) oraz syntetyczny test Node portu. Odtworzył wysyłkę starego kadru, ucięcie końcówki transkrypcji, nieuzasadnione zwroty rezerwacji i utratę przekroczenia po awarii SQLite. Sprawdził poprawkę kadrowania na podstawionym porcie oraz poprawkę awaryjnego kosztu. Ustalenia i ograniczenia recenzji są w [REVIEWER](REVIEWER.md).

## Odtworzenie i odnotowane problemy prób

- Zestawy Rust uruchomiono po zezwoleniu na lokalne sockety w testach mock. Pierwsza próba w sandboxie odmawiała bind na loopback. Po poprawieniu oczekiwanej wartości Gemini 258→1120 i wykonaniu pełnych prób zezwalających na loopback uzyskano powyższe wyniki. Pierwszy Clippy wskazał zagnieżdżone `if` w odczycie liczników Gemini, po korekcie zaliczono `-D warnings`.
- Pierwsze uruchomienie przeglądarki po wznowieniu wymagało osobnej sesji headless/loopback. Test biblioteki dwa razy zatrzymał się na fokusie Ctrl+P po Ctrl+B. Oczekiwanie na rzeczywisty fokus przełącznika przed kolejnym skrótem ustabilizowało próbę. Końcowy scenariusz PASS. Natywna biblioteka najpierw zatrzymała się na roli AT-SPI menu (`combo box` zamiast `button`), fizyczne kliknięcie w jego granice potwierdziło zachowanie. Pozostałe scenariusze natywne zakończone.
- Próba prywatnego keyringu w zwykłej sesji `dbus-run-session` została odrzucona przez produkcyjną walidację przypiętej ścieżki socketu. Próba montowania tmpfs w `unshare --map-current-user` nie dostała uprawnień. Bubblewrap z prywatnym `/run/user/1000` i własną konfiguracją D-Bus umożliwił bezpieczny test rzeczywistego SystemCredentialStore. Pierwsza próba z prawidłowym socketem miała błędną rolę przycisku AT-SPI. Odmowę i dodatkową regresję kadru powtórzono na końcowym binarium, obie zaliczone. Test sprawdza właściciela procesu usługi przed zapisem syntetycznego klucza.
- W Xvfb odnotowano istniejące komunikaty DRI3, portalu dokumentów/FUSE i dconf. Próby zakończyły się według warunków UI, SQLite i systemu plików. Tryb z odciętą siecią nie wymagał portalu do transmisji danych. Przegląd obrazów i profili dotyczył syntetycznych próbek.

Polecenia bazowe, sterowniki i przygotowanie PDF opisano w [P1_REVIEW](../docs/P1_REVIEW.md) oraz historycznych sekcjach tego raportu. Do natywnej bramki dodatniego testowego budżetu służy odtwarzalny launcher `bash tests/desktop/run-cloud-consent.sh`, który zaliczono na końcowym binarium. Tworzy prywatny bubblewrap z `--unshare-user --unshare-net`, tymczasowym `/run/user/<uid>`, D-Bus pod przypiętą ścieżką i osobnym Xvfb. Próby można powtórzyć na syntetycznej bazie bez dostępu do realnego magazynu kluczy. Logi robocze i zrzuty pozostają w `/tmp/mathnotes-v1041-*`; raport i sterowniki są trwałym materiałem w repozytorium.

## Ograniczenia i próby pozostałe do odbioru

- Standardowe zestawy ignorują pomocnik benchmarku `benchmark_prompt_and_normalize_hook` (aktywny przy odrębnym protokole), specjalną próbę żywego Qwen3-VL Thinking i dwa testy Secret Service. Secret Service uruchomiono osobno; funkcjonalną regresję realnego lokalnego OCR wykonano natywnie na zainstalowanym wariancie Instruct. Próba specjalna Thinking pozostała pominięta.
- `local-latex` zawiera dodatkową ignorowaną próbę `arch_profile_runs_saved_source_and_cancels_the_sandbox`. Brak skonfigurowanego, przypiętego profilu Tectonic i zasobów w środowisku prób, dlatego tej próby i pełnego składu wydaniowego nie wykonano. Testy kontraktów `local-latex`, podglądu i eksportu zakończone. Nie kwalifikowano Ubuntu/Windows.
- Żadnych rzeczywistych wywołań OpenAI, Anthropic ani Gemini. Dostęp konta, rzeczywiste zachowanie modeli, fakturowanie i dokładność na rzeczywistych notatkach pozostają do osobnej autoryzacji i pomiaru. Końcowy kandydat oczekuje na niezależną recenzję ChatGPT.

---

# Wyniki prób · v10.4

**18–19 grudnia 2026 r.** Arch Linux x86_64, gałąź `review/v10.4`, baza `review/v10.3.2` (`a3fef58`). Budżet rzeczywistych zewnętrznych API **0 USD**. Zero prywatnych notatek wysłanych do usług i zero pobranych modeli. Próby wykorzystują syntetyczne obrazy i PDF, tymczasowe profile, lokalne serwery mock lub wcześniej zainstalowany model Ollama.

## Wyniki zakończonych prób

| Próba | Wynik i zakres |
|---|---|
| Rust domyślny · `cargo test --locked --offline --manifest-path src-tauri/Cargo.toml` | **PASS** 18 XII, 106 zaliczonych, 0 błędów, 4 pominięte. |
| Rust `local-latex` · to samo z `--features local-latex` | **PASS** 19 XII, 107 zaliczonych, 0 błędów, 5 pominiętych. Ukończono ostatnią przerwaną próbę. |
| Formatowanie i Clippy | **PASS** `cargo fmt --manifest-path src-tauri/Cargo.toml --check` i `cargo clippy --locked --offline --manifest-path src-tauri/Cargo.toml --all-features --all-targets -- -D warnings`. |
| OpenAI, Anthropic, Gemini · lokalne mock API | **PASS** `cloud_ocr_native_manifest_gate_binds_approval_budget_and_request_for_all_providers`, istniejące testy adapterów i ledgeru. Pełne żądania obrazowe, bez wysyłki przed zgodą, zgodny SHA-256, schema, wykluczenie kluczy z body/logów, 401, 429, błędny JSON i zachowanie kosztu mimo wadliwej odpowiedzi, powtórzenie/wygaszenie manifestu. |
| Zliczanie tokenów, niepełne odpowiedzi i anulowanie | **PASS** `cloud_gemini_malformed_usage_timeout_and_cancel_keep_reservation` plus R06–R11. Niepełne lub wadliwe usage, anulowanie podczas oczekiwania na nagłówki, timeout, zachowanie rezerwacji i nadwyżka raportowanego kosztu. |
| Prywatność przygotowanego PNG | **PASS** `cloud_preview_flattens_hidden_pixels_and_rejects_noncanonical_input`. Identyczny hash dla różnych RGB pod zerową alfą, spłaszczenie półprzezroczystości, odmowa niekanonicznych bajtów. |
| Magazyn sekretów | **PASS** 18 XII, `bash tools/secrets/run-private-keyring-test.sh`, 2 osobne testy ignorowane w domyślnym Cargo (brak usługi oraz cykl klucza/blokada w izolowanym prywatnym Secret Service). Wyłącznie syntetyczny klucz. |
| TypeScript i Vite | **PASS** `pnpm build` (tsc + Vite). Znane ostrzeżenie o chunku PDF.js > 500 kB. |
| Wydanie Tauri | **PASS** `pnpm tauri build --no-bundle -- --locked --offline`, końcowe binarium aplikacji, 19 XII. Znane ostrzeżenie identyfikatora .app dla macOS. Kontrola launchera potwierdziła `MATHNOTES_FRONTEND_KIND=app;SCHEMA_VERSION=10;IPC_OLLAMA_STATUS=1`. SHA-256 binarium `cfa3007f0756b62830e57bad0780e2aa7910f75a388fbf19e0842f9f5c0fb742`. |
| Node | **PASS** `node tests/editor/preview.mjs` (6 przypadków), `node tests/editor/validation.mjs` (pełny zestaw), `node tests/ocr/cloud-port.mjs` (syntetyczne przerwanie IPC cancel, ponowienie trafia do cloud, osobny routing Ollama). |
| Python | **PASS** `python3 -B -m unittest discover -s tests/ocr -p 'test_real_benchmark_*.py'` (11 testów); `python3 -B tools/ocr/rehearse.py --validate-only` (24 obrazy, 24 przypisane strony, 5 pytań). |
| Firefox BiDi workspace | **PASS** 19 XII `tests/browser/workspace.mjs` (800×600/1280×800, klawiatura, fokus, panele, błędy profilu i folderu). |
| Firefox BiDi biblioteka, edytor, PDF | **PASS** 18 XII `workspace.mjs --library`, `--editor`, `--pdf` (drzewo, skróty, kosz, autosave z konfliktem i historią, PDF/indeks/pozycja). |
| Firefox BiDi OCR | **PASS** 19 XII `tests/ocr/check.mjs`. PNG/JPEG/WebP, pochodzenie, kadr, koszt, odmowa modelu tekstowego, ochrona i anulowanie szkicu, cztery rodziny dostawców, 0 prób runtime fetch. |
| Natywne release Tauri z odciętą siecią | **PASS** 19 XII `library_flow.py`, `editor_flow.py`, `reader_flow.py`, `tex_flow.py --export-only`. Zmiany drzewa, odczyt po restarcie i SIGKILL, historia, 500-stronicowy PDF, indeks, kotwica po obrocie, eksport/odmowa nadpisania i ręczna korekta. |
| Natywne release Tauri cloud OCR przy budżecie 0 USD | **PASS** 19 XII `cloud_ocr_flow.py`. Syntetyczny podgląd, manifest i rezerwacja, zgoda, blokada wysyłki, poprzedni LaTeX zachowany, 0 wpisów ai_attempts, sieć odcięta. |
| Natywna sonda IPC/CSP | **PASS** 19 XII `tests/desktop/run-probe.py` na osobnym binarium debug ze stroną próbną, odcięta sieć z włączonym loopback. PASS P1, jedno kontrolne żądanie HTTP, zero z webview. Sonda sprawdza również natywny manifest cloud, koszt i bramkę budżetu 0. Pierwszą budowę wariantu release sondy przerwał SIGTERM (kod 143), powtórka debug przeszła. Normalne wydanie release aplikacji zbadano osobno. |
| Lokalna izolacja Ollama | **PASS** 19 XII `run-ollama-isolated.sh --verify-only`, odmowa IPv4/IPv6, lokalny loopback, wagi RO, token niewidoczny w sandboxie, odmowa nieautoryzowanego żądania, Origin i /api/pull, wzajemny HMAC. |
| Rzeczywisty lokalny OCR · release + Qwen3-VL Instruct | **PASS** 19 XII `live_ocr_flow.py`, istniejący `qwen3-vl:8b-instruct`, syntetyczne zdjęcie. Zweryfikowany izolowany mostek w odciętej zewnętrznej przestrzeni sieciowej. Rzeczywisty szkic LaTeX (83 znaki), ręczna korekta, eksport UTF-8 i anulowanie bez utraty zmian. To próba funkcjonalna, bez deklaracji dokładności na rzeczywistym korpusie. |

Zestawy z 18 XII zaliczono w pierwszej sesji implementacyjnej. Jej tymczasowe logi wygasły przed wznowieniem prac. Zestawy z 19 XII uruchomiono po ostatnich poprawkach, w tym ponownie pełną regresję natywną na końcowym wydaniu i testy mock API w wariancie local-latex. W pierwszej próbie Rust sandbox odmówił otwarcia lokalnych socketów; po dopuszczeniu loopback zakończono testy. Poprawiono także wadliwą linię statusu syntetycznego HTTP w nowym teście. Żaden test nie wymagał zewnętrznego API.

## Ujęcie wymagań v10.4 i granice wyniku

| Zakres pierwotnego zlecenia | Dowód |
|---|---|
| 1–3. Gałąź robocza, wspólny system AI, oficjalne API | Baza a3fef58, ProviderRegistry/ModelSpec, adaptery, [zweryfikowane źródła i modele](../docs/CLOUD_OCR.md). Mocki działają przez normalny natywny port i bramkę. |
| 4–5. Matematyczna transkrypcja i UI | Wspólna polityka zachowania treści i błędów, schemat, surowe i znormalizowane wyniki oraz niepewności. Model, status, klucz, koszt, zgoda i wynik w dotychczasowym oknie OCR. Regresja webview i ochrony v10.3.2. |
| 6–7. Prywatność, zgoda i koszty | Istniejący magazyn sekretów, kanoniczny PNG, nierozszerzony CSP, wąskie IPC, rezerwacja, jednorazowa zgoda, raporty i anulowanie. Domyślne limity 0 i odrębne konta API. |
| 8. Benchmark | Import z zatwierdzonych prób lokalnego ledgeru, identyczny digest, zachowanie dev/val/final, niezależne referencje, ułamki, macierze, znaki, kompletność, halucynacje, składnia, koszty i powtarzalność. 11 testów syntetycznych infrastruktury, brak płatnego eksperymentu. |
| 9–12. Wymagania, portfolio i roadmapa | [README po angielsku (4 diagramy Mermaid)](../README.md), [AI_DEVELOPMENT](../docs/AI_DEVELOPMENT.md), [REQUIREMENTS](../docs/REQUIREMENTS.md), [ROADMAP](../docs/ROADMAP.md), [ARCHITECTURE](../docs/ARCHITECTURE.md). Zaplanowano v10.6/v10.7 i konsekwencje wieloplatformowe, bez implementacji silników. |
| 13–14. Próby, raporty i przekazanie | Powyższe wyniki, [przegląd](REVIEWER.md), [architektura](ARCHITECT.md) i [NEXT_TASK](../NEXT_TASK.md). Odbiór zewnętrzny pozostaje otwarty. |

## Zrzuty ekranu z końcowego natywnego wydania (dane wyłącznie syntetyczne)

- [Biblioteka i edytor](v10.4/library-editor.png), [czytnik i indeks PDF](v10.4/pdf-reader.png).
- [Cloud OCR, konfiguracja klucza, szacunek i zgoda](v10.4/cloud-ocr-zero-budget.png).
- [Blokada wysyłki przy budżecie 0 USD, zachowany poprzedni szkic](v10.4/cloud-ocr-blocked.png).
- [Rzeczywisty lokalny OCR z istniejącym modelem Instruct](v10.4/local-ocr.png).

## Próby niewykonane i otwarte obszary przed odbiorem

- **Płatne API i jakość chmury** — wszystkie testy providerów były lokalnymi mockami. Brak rzeczywistej autoryzacji kont, dostępności poszczególnych modeli, rachunku operatora, pomiaru dokładności lub porównania na prywatnych notatkach. Wymagana osobna zgoda właściciela na dane i budżet oraz aktualizacja cennika, w tym zapowiedziana zmiana Gemini 4 w styczniu 2027.
- **Budżet** — lokalna rezerwacja jest kalkulacją z cennika i heurystyk tokenów, rzeczywiste przekroczenia rozlicza dostawca. Po błędzie lub anulowaniu bez finalnych liczników pozostaje obciążenie konserwatywne.
- **Izolowany skład Tectonic** — test w ignorowanej próbie wymaga przypiętego profilu Arch i delegacji zasobów. Sprawdzono kontrakty, podgląd, walidację, lokalny eksport i budowę/testy z flagą local-latex. Pełny odbiór składu wydaniowego w tym cyklu pozostaje otwarty.
- **Inne platformy** — Ubuntu 24.04, Windows, produkcyjny web, Android i iOS/iPadOS nie były testowane. Nie uruchamiano benchmarku realnych notatek, dodatkowego hooka złożonych próbek i ignorowanej próby Thinking. Przepływ Instruct zweryfikowano natywnie.
- **Recenzja i odbiór** — zamknięta niezależna wewnętrzna recenzja kodu ze wskazanymi korektami i powtórkami. Zewnętrzna recenzja ChatGPT i akceptacja właściciela nadal wymagana. Nie rozpoczęto v10.5.

## Pliki zmienione względem review/v10.3.2

- `NEXT_TASK.md`
- `README.md`
- `docs/AI_DEVELOPMENT.md`
- `docs/ARCHITECTURE.md`
- `docs/CLOUD_OCR.md`
- `docs/DECISIONS.md`
- `docs/OCR_EVALUATION.md`
- `docs/PROGRESS.md`
- `docs/REQUIREMENTS.md`
- `docs/ROADMAP.md`
- `docs/TASKS.md`
- `reports/ARCHITECT.md`
- `reports/REVIEWER.md`
- `reports/TEST_RESULTS.md`
- `reports/v10.4/cloud-ocr-blocked.png`
- `reports/v10.4/cloud-ocr-zero-budget.png`
- `reports/v10.4/library-editor.png`
- `reports/v10.4/local-ocr.png`
- `reports/v10.4/pdf-reader.png`
- `src-tauri/build.rs`
- `src-tauri/capabilities/default.json`
- `src-tauri/src/ai/adapter_tests.rs`
- `src-tauri/src/ai/anthropic.rs`
- `src-tauri/src/ai/chat.rs`
- `src-tauri/src/ai/gemini.rs`
- `src-tauri/src/ai/http_stream.rs`
- `src-tauri/src/ai/ocr.rs`
- `src-tauri/src/ai/ocr_commands.rs`
- `src-tauri/src/ai/openai.rs`
- `src-tauri/src/ai/provider.rs`
- `src-tauri/src/ai/secrets_commands.rs`
- `src-tauri/src/lib.rs`
- `src/features/ocr/OcrWorkspace.tsx`
- `src/features/ocr/ocr.css`
- `src/platform/contracts/ocr.ts`
- `src/platform/tauri/ocr.ts`
- `tests/desktop/cloud_ocr_flow.py`
- `tests/desktop/probe.js`
- `tests/ocr/cloud-port.mjs`
- `tests/ocr/test_real_benchmark_cloud.py`
- `tools/ocr/real_benchmark/cli.py`
- `tools/ocr/real_benchmark/cloud.py`
- `tools/ocr/real_benchmark/metrics.py`

---

# Wyniki prób · v10.3.2

18 grudnia 2026, Arch Linux x86_64, Cargo 1.100.1, pnpm 12.28.0, Firefox headless BiDi, WebKitGTK (Tauri 2). Kod aplikacji i testów w commicie `e3f0518f4b0551673d8fbdad208ed6494da18650` na gałęzi `review/v10.3.2` (baza: `review/v10.3.1` `f7af105`). Budżet zewnętrznych API = **0 USD**, bez pobierania modeli, bez prywatnych danych.

## Wyniki wykonanych prób · v10.3.2

| Próba | Polecenie / zakres | Wynik |
|---|---|---|
| Rust formatowanie | `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | **PASS** (0 błędów) |
| Rust Clippy | `cargo clippy --locked --offline --manifest-path src-tauri/Cargo.toml --all-features --all-targets -- -D warnings` | **PASS** (0 ostrzeżeń, 0 błędów) |
| Rust testy domyślne | `cargo test --locked --offline --manifest-path src-tauri/Cargo.toml` | **PASS** (`103` zaliczone, `0` błędów, `4` pominięte) |
| Rust testy z `local-latex` | `cargo test --locked --offline --manifest-path src-tauri/Cargo.toml --features local-latex` | **PASS** (`104` zaliczone, `0` błędów, `5` pominiętych) |
| TypeScript + Vite build | `pnpm exec tsc && pnpm build` | **PASS** (0 błędów TS; znane ostrzeżenie Vite o chunku `document` > 500 kB) |
| Wydanie Tauri (`--no-bundle`) | `pnpm tauri build --no-bundle -- --locked --offline` | **PASS** (znane ostrzeżenie identyfikatora `.app` dla macOS) |
| Launcher ELF | `bash tools/ocr/run-mathnotes-isolated.sh --check-binary src-tauri/target/release/mathnotes` | **PASS** (`MATHNOTES_FRONTEND_KIND=app;SCHEMA_VERSION=10;IPC_OLLAMA_STATUS=1`; SHA-256 `a6f65f2831c3b0237c4e9ebfefc0d3aa6e3b7e5c63efc9dcadb49a222a6d2b60`) |
| LaTeX podgląd i walidacja (Node) | `node tests/editor/preview.mjs` + `node tests/editor/validation.mjs` | **PASS** (`T10` 6/6 + pełny zestaw `validation.mjs`) |
| Python OCR harness i walidacja próbek | `python3 -B -m unittest discover -s tests/ocr -p 'test_real_benchmark_*.py'` + `python3 -B tools/ocr/rehearse.py --validate-only` | **PASS** (`9/9` testów w `0.853 s`; `24` obrazy, `24` strony, `5` pytań) |
| Firefox BiDi · `workspace.mjs` | `800×600`, `1280×800`, klawiatura, fokus, panele, `temporary`, `profileLocked`, `newerSchema`, `invalidSchema`, `T13` | **PASS** |
| Firefox BiDi · `workspace.mjs --library` | Kompaktowy jednowierszowy nagłówek (także przy minimalnej szerokości `176 px` bez przepełnienia), spójne wymiary ikon, podpowiedzi `Szukaj — Ctrl+P` / `Nowa notatka` / `Nowy folder`, domyślnie ukryta wyszukiwarka, otwieranie lupą i `Ctrl+P`, zamykanie `Escape` z pierwszeństwem nadrzędnego menu `Plik`, zachowanie `scrollTop` po wyszukiwaniu, pełna regresja `v10.3` i `v10.3.1` (breadcrumbs, długie ścieżki, rozdzielenie zaznaczania od szewronu, lewy górny przycisk biblioteki, auto-zamykanie menu, `F2`, drag & drop, kosz, 700 poziomów) | **PASS** |
| Firefox BiDi · `workspace.mjs --editor` | Autosave (`747 ms` / `4999 ms`), `Ctrl+S`, `Plik → Zapisz`, konflikt, historia, przywracanie, `O01`, `T14/T15` | **PASS** |
| Firefox BiDi · `workspace.mjs --pdf` | `T18/T19/T21`: ponowienie, ≤ 5 canvas, kotwica po obrocie, skok, anulowanie/wznowienie indeksu, brak trafień, skan | **PASS** |
| Firefox BiDi · `tests/ocr/check.mjs` | Test reprodukujący i regresja `v10.3.2`: ochrona niewyeksportowanego wyniku OCR bez ręcznej edycji przy imporcie kolejnego zdjęcia (anulowanie zachowuje stan), przy `Wczytaj próbkę` (anulowanie zachowuje stan), przy ponownym OCR (baner `pendingRun` bez nadpisania edytora), przy błędzie importu (zachowanie poprzedniego zdjęcia i transkrypcji), brak zbędnego monitu dla pustego edytora i po eksporcie `.tex`, przerwanie aktywnego OCR przy zamknięciu, `Runtime fetch attempts: 0` | **PASS** |
| Natywny Tauri WebKitGTK · `library_flow.py` | Xvfb `1440×960` + AT-SPI: domyślnie ukryta wyszukiwarka, 4 ikony w jednym rzędzie (`Szukaj — Ctrl+P`, `Nowa notatka`, `Nowy folder`, `Importuj dokument`), rozwijanie wyszukiwarki i zamykanie `Escape`, breadcrumbs, niezmienna pozycja lewego górnego przycisku `Biblioteka`, auto-zamykanie `Plik`, import PDF, przeciąganie, restart (`328 px`), kosz, WebP.jpg, zamknięcie OCR przez `×` (powtórzone także po ukryciu `::-webkit-search-cancel-button`) | **PASS** |
| Natywny Tauri WebKitGTK · `editor_flow.py` | Autosave, `Ctrl+S`, `Plik → Zapisz`, przeniesienie z menu kontekstowego, wyszukiwanie przez rozwiniętą wyszukiwarkę, `SIGKILL`/restart, historia, przywracanie, zapis przy zamknięciu | **PASS** |
| Natywny Tauri WebKitGTK · `reader_flow.py` | `T18/T19/T21`: import PDF przez `Importuj dokument` (w tym 500-stronicowy PDF), przeniesienie z menu kontekstowego, kotwica po obrocie i restarcie, indeks, polska fraza, stan skanu | **PASS** |
| Natywny Tauri WebKitGTK · `tex_flow.py --export-only` | Natywny eksport `.tex` (anulowanie, odmowa i potwierdzenie nadpisania, UTF-8), próbka OCR, ręczna korekta, eksport i zamknięcie okna OCR przez `×` | **PASS** |

## Próby niewykonane w tym cyklu (jawnie odnotowane)

- **Żywy model lokalny Ollama (`live_ocr_flow.py`, `v10_1_regression_flow.py`, `v10_2_gui_flow.py`, ignorowane testy Rust):** niewykonywane — adapter i mostek Ollama nie były modyfikowane.
- **Prywatny demon Secret Service (`tools/secrets/run-private-keyring-test.sh`, 2 ignorowane testy Rust):** niewykonywane — moduł sekretów nie był zmieniany.
- **Izolowany skład LaTeX z przypiętym profilem Arch Tectonic (`--features local-latex` test ignorowany, `tex_flow.py` bez `--export-only`):** niewykonywane — brak przypiętego profilu Tectonic w tym środowisku.
- **Ubuntu 24.04 i Windows:** nieuruchamiane (brak środowisk docelowych w tym cyklu).

## Zrzuty ekranu (dane syntetyczne · natywny WebKitGTK)

- **Przed (`review/v10.3.1`):** [biblioteka przed zmianą](v10.3.2/before/biblioteka-edytor.png)
- **Po (`review/v10.3.2`):** [biblioteka po uproszczeniu nagłówka](v10.3.2/after/biblioteka-edytor.png) · [biblioteka z rozwiniętą wyszukiwarką](v10.3.2/after/biblioteka-szukaj.png)

---

## Archiwum · Wyniki prób · v10.3.1

18 grudnia 2026, Arch Linux x86_64, Cargo 1.100.1, pnpm 12.28.0, Firefox headless BiDi, WebKitGTK (Tauri 2). Kod aplikacji i testów w commicie `43cc9af055273afab04e0a285364e8b26ac2ee68` na gałęzi `review/v10.3.1` (baza: `review/v10.3` `70ec516`). Budżet zewnętrznych API = **0 USD**, bez pobierania modeli, bez prywatnych danych.

## Wyniki wykonanych prób · v10.3.1

| Próba | Polecenie / zakres | Wynik |
|---|---|---|
| Rust formatowanie | `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | **PASS** (0 błędów) |
| Rust Clippy | `cargo clippy --locked --offline --manifest-path src-tauri/Cargo.toml --all-features --all-targets -- -D warnings` | **PASS** (0 ostrzeżeń, 0 błędów) |
| Rust testy domyślne | `cargo test --locked --offline --manifest-path src-tauri/Cargo.toml` | **PASS** (`103` zaliczone, `0` błędów, `4` pominięte) |
| Rust testy z `local-latex` | `cargo test --locked --offline --manifest-path src-tauri/Cargo.toml --features local-latex` | **PASS** (`104` zaliczone, `0` błędów, `5` pominiętych) |
| TypeScript + Vite build | `pnpm exec tsc && pnpm build` | **PASS** (0 błędów TS; znane ostrzeżenie Vite o chunku `document` > 500 kB) |
| Wydanie Tauri (`--no-bundle`) | `pnpm tauri build --no-bundle -- --locked --offline` | **PASS** (znane ostrzeżenie identyfikatora `.app` dla macOS) |
| Launcher ELF | `bash tools/ocr/run-mathnotes-isolated.sh --check-binary src-tauri/target/release/mathnotes` | **PASS** (`MATHNOTES_FRONTEND_KIND=app;SCHEMA_VERSION=10;IPC_OLLAMA_STATUS=1`; SHA-256 `8ac974049aba6c6ba51604be028ad8b0b7e4c496b1d11165d3c05fa0273c8e3e`) |
| LaTeX podgląd i walidacja (Node) | `node tests/editor/preview.mjs` + `node tests/editor/validation.mjs` | **PASS** (`T10` 6/6 + pełny zestaw `validation.mjs`) |
| Python OCR harness i walidacja próbek | `python3 -B -m unittest discover -s tests/ocr -p 'test_real_benchmark_*.py'` + `python3 -B tools/ocr/rehearse.py --validate-only` | **PASS** (`9/9` testów w `0.739 s`; `24` obrazy, `24` strony, `5` pytań) |
| Firefox BiDi · `workspace.mjs` | `800×600`, `1280×800`, klawiatura, fokus, panele, `temporary`, `profileLocked`, `newerSchema`, `invalidSchema`, `T13` | **PASS** |
| Firefox BiDi · `workspace.mjs --library` | Breadcrumbs (`Biblioteka / …`), długie ścieżki z `…` i rozwijaniem, brak `W górę`, brak `Tytuł i folder`, stabilność `top` i `scrollTop`, rozdzielenie zaznaczania folderu od szewronu, niezmienna pozycja przycisku biblioteki w lewym górnym rogu + brak przesunięcia toolbaru + `Ctrl+B`, `F2` w drzewie i na aktywnym dokumencie, auto-zamykanie `Plik` i menu kontekstowego (klik poza menu, `Escape`, otwarcie drugiego menu, zmiana fokusu), okno OCR (`×` w prawym górnym rogu, `Anuluj`, brak `Powrót`, `Escape`, ochrona niezapisanego wyniku OCR bez ręcznej korekty), drag & drop, cykle, kosz, 700 poziomów | **PASS** |
| Firefox BiDi · `workspace.mjs --editor` | Autosave (`742 ms` / `5002 ms`), `Ctrl+S`, `Plik → Zapisz` z auto-zamknięciem menu, konflikt, historia, przywracanie, `O01`, `T14/T15` | **PASS** |
| Firefox BiDi · `workspace.mjs --pdf` | `T18/T19/T21`: ponowienie, ≤ 5 canvas, kotwica po obrocie, skok, anulowanie/wznowienie indeksu, brak trafień, skan | **PASS** |
| Firefox BiDi · `tests/ocr/check.mjs` | PNG/JPEG/WebP.jpg, walidacja LaTeX, 4 dostawców, brak `Powrót`, `Anuluj`, `Escape`, ochrona niezapisanego wyniku oraz przerwanie aktywnego OCR (`AbortSignal`) przy zamknięciu, `Runtime fetch attempts: 0` | **PASS** |
| Natywny Tauri WebKitGTK · `library_flow.py` | Xvfb `1440×960` + AT-SPI na tymczasowym profilu: foldery, import PDF, breadcrumbs i nawigacja po ścieżce, niezmienna pozycja przycisku `Biblioteka` w lewym górnym rogu po zwinięciu, brak `W górę` i `Tytuł i folder`, auto-zamykanie `Plik` (klik poza menu i `Escape`), przeciąganie myszą, restart i szerokość `328 px`, zmiana nazwy, przenoszenie, kosz/przywrócenie, WebP.jpg, zamknięcie OCR przyciskiem `×` | **PASS** |
| Natywny Tauri WebKitGTK · `editor_flow.py` | Autosave, `Ctrl+S`, `Plik → Zapisz`, przeniesienie z menu kontekstowego (bez `Tytuł i folder`), `SIGKILL`/restart, wyszukiwanie, historia, przywracanie, zapis przy zamknięciu | **PASS** |
| Natywny Tauri WebKitGTK · `reader_flow.py` | `T18/T19/T21`: dwa importy GTK (w tym 500-stronicowy PDF), przeniesienie z menu kontekstowego (bez `Tytuł i folder`), kotwica po obrocie i restarcie, indeks, polska fraza, stan skanu | **PASS** |
| Natywny Tauri WebKitGTK · `tex_flow.py --export-only` | Natywny eksport `.tex` (anulowanie, odmowa i potwierdzenie nadpisania, UTF-8), próbka OCR, ręczna korekta, eksport i zamknięcie okna OCR przez `×` | **PASS** |

## Próby niewykonane w tym cyklu (jawnie odnotowane)

- **Żywy model lokalny Ollama (`live_ocr_flow.py`, `v10_1_regression_flow.py`, `v10_2_gui_flow.py`, ignorowane testy Rust `live_isolated_qwen3_vl...`):** niewykonywane — zakres `v10.3.1` nie modyfikował adaptera ani mostka Ollama.
- **Prywatny demon Secret Service (`tools/secrets/run-private-keyring-test.sh`, 2 ignorowane testy Rust):** niewykonywane — moduł kluczy nie był zmieniany.
- **Izolowany skład LaTeX z przypiętym profilem Arch Tectonic (`--features local-latex` test ignorowany, `tex_flow.py` bez `--export-only`):** niewykonywane — brak przypiętego profilu Tectonic w środowisku próby.
- **Ubuntu 24.04 i Windows:** nieuruchamiane (brak środowisk docelowych w tym cyklu).

## Zrzuty ekranu (dane syntetyczne · natywny WebKitGTK)

- **Przed (`review/v10.3`):** [biblioteka i edytor przed](v10.3.1/before/biblioteka-edytor.png) · [okno OCR przed](v10.3.1/before/ocr-modal.png)
- **Po (`review/v10.3.1`):** [biblioteka i edytor po](v10.3.1/after/biblioteka-edytor.png) · [biblioteka zwinięta](v10.3.1/after/biblioteka-zwinieta.png) · [menu kontekstowe po](v10.3.1/after/menu.png) · [okno OCR po](v10.3.1/after/ocr-modal.png)

---

## Archiwum · Wyniki prób · v10.3

17 grudnia 2026, Arch Linux x86_64, Cargo 1.100.1, pnpm 12.28.0, Firefox 162.0, WebKitGTK 2.54.4. Kod aplikacji i testów w `0893714566c4b44507112637e493cdda4e7170bc`. Poniższe wyniki końcowe zastępują cząstkowe liczby z przebiegu prac.

| Próba | Wynik |
|---|---|
| Rust domyślny | 103 zaliczone, 4 pominięte, 0 błędów |
| Rust z local-latex | 104 zaliczone, 5 pominiętych, 0 błędów |
| fmt, Clippy ze wszystkimi celami i funkcjami | Bez błędów i ostrzeżeń Clippy |
| TypeScript, Vite, wydanie Tauri bez instalatora | Zaliczone. Ostrzeżenia o pakiecie PDF powyżej 500 kB i końcówce identyfikatora .app dla macOS |
| Launcher izolowanego OCR | Kontrola release ELF przeszła ze znacznikiem schematu 10. SHA-256 lokalnego ELF to `8701bb1e614fb14605edff51a174bea04297fc9f01b91a412ea5712c935c984d` |
| Firefox BiDi | Przeszły workspace, --library, --editor, --pdf oraz OCR. Sprawdzone 800 × 600 i 1280 × 800, ponowienie odczytu, panel i skróty, kolizja nazw, strzałki, F2, Delete, Escape, przeciąganie dokumentu i gałęzi, cykl, wyszukiwanie, kosz i ustawienia. Próba indeksu w pamięci objęła 700 zagnieżdżonych folderów, 7 pełnych stron i jeden PDF |
| Firefox, ochrona zmian | Przeszły zwężenie okna przy zmianie nazwy, błąd zapisu podczas tworzenia w szufladzie, zachowanie szkicu i roboczego tytułu, konflikt generacji, odzyskanie historii i anulowanie składu na adapterze testowym |
| WebKitGTK, library_flow | Prawy przycisk, przeciąganie myszą, zagnieżdżenie, nazwa folderu, ulubione, restart, szerokość 328 px, odtworzenie drzewa i treści. PDF przeszedł zmianę tytułu, przeniesienie przez menu, kosz, przywrócenie i otwarcie. GTK przyjął WebP nazwany synthetic-webp.jpg |
| WebKitGTK, pozostałe | editor_flow, reader_flow i tex_flow --export-only przeszły. Zapis przy zamknięciu, restart po SIGKILL, historia, strona 499, kotwica po obrocie, indeks, skan, eksport .tex z anulowaniem i potwierdzaniem nadpisania, próbka OCR i ręczna korekta |
| OCR i LaTeX | Firefox PNG, JPEG, WebP.jpg i brak prób fetch w teście OCR. Rust VP8, VP8L, VP8X z EXIF, błędne ramki, rozmiar i flaga animacji. Python 9/9 testów benchmarku oraz walidacja 24 syntetycznych zdjęć. Node preview i validation przeszły |

W Xvfb wystąpiły komunikaty GTK o zdarzeniach selektora, DRI3 i portalu sesji. Scenariusze potwierdziły wynik przez UI i odczyty syntetycznej bazy. Nie uruchamiano pominiętych prób z żywym modelem, pomocnika benchmarku i dwóch prób prywatnej usługi kluczy. Dodatkowa próba składu w prawdziwej izolacji wymaga przypiętego profilu Arch z Tectonic, którego nie było w środowisku. Przetestowano eksport, podgląd, walidację, kontrakty składu i budowę z funkcją local-latex. Budżet API 0 USD, bez pobierania modeli.

[Widok drzewa](v10.3/biblioteka.png) · [Menu PDF](v10.3/menu.png) · [Uwagi recenzji](REVIEWER.md)

## Powtórzenie prób

Z katalogu repozytorium po przygotowaniu zależności zgodnie z [README](../README.md). Testy Rust korzystają z lokalnych serwerów atrap.

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --locked --offline --manifest-path src-tauri/Cargo.toml --all-features --all-targets -- -D warnings
cargo test --locked --offline --manifest-path src-tauri/Cargo.toml
cargo test --locked --offline --manifest-path src-tauri/Cargo.toml --features local-latex
pnpm exec tsc
pnpm build
pnpm tauri build --no-bundle -- --locked --offline
bash tools/ocr/run-mathnotes-isolated.sh --check-binary src-tauri/target/release/mathnotes
node tests/editor/preview.mjs
node tests/editor/validation.mjs
python3 -B -m unittest discover -s tests/ocr -p 'test_real_benchmark_*.py'
python3 -B tools/ocr/rehearse.py --validate-only
```

W osobnych terminalach uruchom `pnpm dev --port 14739 --strictPort` i `firefox --headless --no-remote --profile "$(mktemp -d)" --remote-debugging-port 19236 about:blank`. W terminalu prób wykonaj

```bash
export MATHNOTES_TEST_URL=http://localhost:14739
export MATHNOTES_FIREFOX_BIDI=ws://127.0.0.1:19236/session
node tests/browser/workspace.mjs
node tests/browser/workspace.mjs --library
node tests/browser/workspace.mjs --editor
node tests/browser/workspace.mjs --pdf
node tests/ocr/check.mjs
```

Próby natywne wymagają AT-SPI, GTK, Xvfb, xdotool i ImageMagick. Każdy skrypt korzysta z osobnego tymczasowego profilu. Funkcja uruchamia skrypty w odciętej przestrzeni sieciowej.

```bash
work=$(mktemp -d)
node tests/desktop/pdf-generate.mjs "$work/pdf" --reader
run_mathnotes_gui() {
  unshare --map-current-user --net xvfb-run -a -s '-screen 0 1440x960x24' dbus-run-session -- bash -ec '
    export ATSPI_DBUS_IMPLEMENTATION=dbus-daemon GDK_BACKEND=x11
    dbus-update-activation-environment ATSPI_DBUS_IMPLEMENTATION
    python3 -B "$@"
  ' mathnotes-gui "$@"
}
binary=src-tauri/target/release/mathnotes
run_mathnotes_gui tests/desktop/library_flow.py "$binary" "$work/pdf" "$work/images"
run_mathnotes_gui tests/desktop/editor_flow.py "$binary" "$work/images"
run_mathnotes_gui tests/desktop/reader_flow.py "$binary" "$work/pdf" "$work/images"
run_mathnotes_gui tests/desktop/tex_flow.py "$binary" "$work/images" --export-only
```

## Etapy prac

## v10.3 · L10.3a

Rust `cargo test --locked --offline --manifest-path src-tauri/Cargo.toml --lib webp` przeszedł dla syntetycznego WebP, obcięcia, nadmiarowych bajtów i zbyt dużej ramki. `pnpm exec tsc` i Firefox BiDi `tests/ocr/check.mjs` przeszły z PNG, JPEG i WebP nazwanym webp.jpg z MIME image/jpeg. Zero prób fetch w scenariuszu.

## v10.3 · L10.3b

Cargo test (locked, offline) na Arch z lokalnymi atrapami HTTP dał 100 zaliczonych, 4 pominięte. Test migracji 9 → 10 porównuje kopię i bieżący profil, sprawdza FK, hierarchię, ID, rewizję, SHA obiektu oraz pozycję PDF. Test kosza sprawdza odmowy i powrót do wyszukiwania. Historyczne kopie schematów 2 i 3 odczytujemy w testach przez SQL właściwy dla ich wersji. Porty przeszły TypeScript.

Po uwagach recenzji testy Rust dały 102 zaliczone i 4 pominięte. Dodano odmowę użycia źródła z kosza w przygotowanej próbie AI oraz odcięcie wyników i zatrzymanie indeksowania PDF w transakcji.

### Dodatkowe przypadki importu i zgodności

Rust `--lib webp` zaliczył także VP8L z alfą, VP8X z EXIF obrotu oraz odrzucenie animacji i surowego WebP w ścieżce przygotowanych danych. Eksport z OCR pomija rozszerzenie .webp w tytule. Po migracji 0010 ustawiono wersję schematu 10 w znaczniku ELF, kontroli launchera i oczekiwaniu próby aktualizacji. Test Rust porównuje znacznik z wersją obliczaną z listy migracji.

## v10.3 · L10.3c

Firefox BiDi `workspace.mjs --library` i natywny `library_flow.py` przeszły. Po nieudanej natywnej próbie HTML Drag and Drop zmieniono obsługę na Pointer Events i sprawdzono fizyczne przeciąganie przez X11 oraz działania wskaźnika BiDi. Test odtworzenia wybiera konkretną notatkę po nazwie, bo przeniesienie innej też zwiększa jej generację. Test w Firefox rozróżnia sekcję Ulubione od ikony o tej samej nazwie.

---

## Archiwum · Wyniki prób · v10.2 (benchmark rzeczywistych notatek matematycznych, prompt v3, strategie A/B/C i regresja)

## Benchmark rzeczywistych notatek matematycznych i pełna regresja · v10.2 · 17 grudnia 2026 r.

**Środowisko:** `Linux 7.3.8-arch1-1 x86_64` (Arch Linux), AMD Radeon RX 9060 XT (RADV GFX1200, 15,92 GiB VRAM), 31 GiB RAM, izolowany `ollama 0.40.21-1` (`bwrap --unshare-net`, wagi RO, mostek HMAC-SHA256, wyłącznie `qwen3-vl:8b-instruct` bez pobierania nowych modeli), `rustc 1.100.1`, `KaTeX 0.19.1`, Firefox headless BiDi, `xvfb-run` + `dbus-run-session` + AT-SPI, tryb offline Rust (`--locked --offline`), **budżet zewnętrznych API = 0 USD**. Prywatny zbiór 10 zdjęć (`private_ocr_dataset/`) jest wykluczony z Git (`.gitignore`), oryginały nietknięte, zbiór końcowy `final` nieużyty, a poniżej zapisano wyłącznie **niespersonalizowane wyniki zbiorcze** (**rzeczywista dokładność OCR pozostaje nieokreślona: `status = reference_pending`**).

| Próba | Polecenie / scenariusz | Wynik | Dowód |
|---|---|---|---|
| **Ochrona prywatnego zbioru, podział 6/2/2 i integralność oryginałów** | `git ls-files private_ocr_dataset` + `real_benchmark.cli init-manifest` + `verify_originals_intact` | **PASS** (`0` plików w Git, oryginały `10/10` nietknięte, `final` nieużyty) | Deterministyczny podział: `6 dev / 2 val / 2 final` z równowagą orientacji i oświetlenia; lokalny manifest w `private_ocr_dataset/manifest.json` (gitignored); `FINAL HOLDOUT TOUCHED: []`. |
| **Testy syntetyczne harnessu benchmarku (metryki, przygotowanie zdjęć, strategie A/B/C, importer referencji)** | `python3 -m unittest discover -s tests/ocr -p "test_real_benchmark_*.py" -v` | **9/9 PASS** (`0.61 s`) | Obejmuje rozróżnienie równoważności składniowej LaTeX vs zmiany treści matematycznej, macierze, `cases`, kolejność bloków, zachowanie cienkich kresek ułamkowych/minusów/kropek, segmentację pasową z deduplikacją, hybrydową korektę niepewnego bloku oraz odrzucanie odpowiedzi `qwen`/`ollama` jako referencji. |
| **Pomiar bazowy vs prompt `ocr-math-transcribe-v3` i 8 wariantów przygotowania zdjęć (`dev`, `n = 6`)** | `real_benchmark.cli baseline` + `preprocess-study` (`v0`–`v8`, izolowany mostek HMAC `qwen3-vl:8b-instruct`) | **Bazowy `4/6` JSON (`48,5 s`) → `v6_orient_illum_denoise` `6/6` JSON, `5/6` składnia (`10,5 s`, 0 pętli)** | Konsensusowy detektor orientacji usunął fałszywe obroty 90° na stronach pionowych; `v6_orient_illum_denoise` podniósł objętość wyjścia `2 625 → 4 505` zn. przy 4,6× krótszym czasie. Pełna tabela: [OCR_EVALUATION.md](../docs/OCR_EVALUATION.md). |
| **Porównanie strategii A / B / C (`dev` i `val`) oraz sweep `num_ctx` / `num_predict`** | `real_benchmark.cli strategy-study` (`dev` 6, `val` 2) + `param-study` (`dev` 6) na `v6_orient_illum_denoise` | **A: `5/6` (`22,1 s`) / `2/2` (`15,4 s`); B: `6/6` (`14,7 s`, 63 bloki, 9 macierzy, 6 `cases`) / `2/2` (`13,0 s`); C: `6/6` (`38,0 s`) / `2/2` (`22,5 s`, +macierz/2 `cases`)** | Sweep parametrów: `num_ctx=8192, num_predict=4096` osiągnął **`6/6` JSON i `5/6` czystego KaTeX** w `11,1 s` przy najniższym VRAM (`8 577 MiB` vs `9 710 MiB` dla `16384`). Dokładność jakościowa czeka na zatwierdzone referencje (`eval-refs` → `reference_pending`). |
| **Natywne GUI Tauri v10.2 (świeże binarium release z `ocr-math-transcribe-v3` i nowym UI)** | `pnpm tauri build --no-bundle -- --locked --offline` + `run-mathnotes-isolated.sh --check-binary` + `xvfb-run` + `dbus-run-session` + `v10_2_gui_flow.py` | **PASS** (23 s) | Zweryfikowany ELF release (`MATHNOTES_FRONTEND_KIND=app;SCHEMA_VERSION=9;IPC_OLLAMA_STATUS=1`) → HMAC → import GTK `cx-11` → automanifest (`aec3647c0053`) → zoom `125%→100%` → kadrowanie myszą z unieważnieniem manifestu i wyzerowaniem zgody (`aec3647c0053 → f0c6136d15b9 → a27691b77b5f`) → live OCR tabeli (`482` zn., czysty KaTeX) → walidator na żywo → eksport `.tex` (`755 B`). |
| **Weryfikacja zamknięcia R14–R16 (launcher non-ELF, migracja `0008→0009` realny SQL `4dc9697`, R13/HMAC/Keyring)** | Test non-ELF launchera + `cargo fmt --check` + `cargo clippy --locked --offline --all-targets -- -D warnings` + `cargo test --locked --offline --lib` (domyślne + `--features local-latex`) + `run-ollama-isolated.sh --verify-only` + `run-private-keyring-test.sh` | **PASS** (**97/97** i **98/98** Rust, `0` ostrzeżeń, `rc=0`) | Skrypt podszywający się pod znacznik ELF odrzucony w `--check-binary` i `--binary`; brak argumentów CLI → `rc=2`; migracje `0001..0009` nietknięte; `ENETUNREACH`/`EROFS`/HMAC OK; Secret Service Etap 1 (`0.03 s`) + Etap 2 (`0.91 s`) PASS. |
| **Frontend, walidacja LaTeX i scenariusze przeglądarkowe (Firefox BiDi)** | `pnpm build` + `node tests/editor/preview.mjs` + `node tests/editor/validation.mjs` + `python3 tools/ocr/rehearse.py --validate-only` + `tests/ocr/check.mjs` + `workspace.mjs` (`--editor`, `--pdf`) | **PASS** (`Runtime fetch attempts: 0`) | `tests/ocr/check.mjs` obejmuje wybór strategii A/B/C, pasy blokowe B, ręczne oznaczanie niepewnych fragmentów, historię transkrypcji, porównanie strategii i brak automatycznego nadpisywania ręcznych poprawek użytkownika. |

## Próby i benchmark przed/po · v10.2 · 13 grudnia 2026 r.

**Środowisko:** `Linux 7.3.8-arch1-1 x86_64` (Arch Linux), AMD Radeon RX 9060 XT (RADV GFX1200, 15,92 GiB VRAM), 31 GiB RAM, `ollama 0.40.21-1` (`qwen3-vl:8b-instruct` bez pobierania nowych modeli), `rustc 1.100.1`, `KaTeX 0.19.1`, Firefox headless BiDi, `xvfb-run` + `dbus-run-session` + AT-SPI, tryb offline Rust (`--locked --offline`), **budżet zewnętrznych API = 0 USD**, **zero prywatnych notatek**.

| Próba | Polecenie / scenariusz | Wynik | Dowód |
|---|---|---|---|
| **Porównanie jakości OCR PRZED (`v10.1` `39ca075`) vs PO (`v10.2`) na 12 złożonych próbkach syntetycznych (`v0.2.0-complex`)** | [make_complex_controls.py](../tools/ocr/make_complex_controls.py) + [eval_complex_ocr.py](../tools/ocr/eval_complex_ocr.py) + [score_complex_ocr.mjs](../tools/ocr/score_complex_ocr.mjs) (`qwen3-vl:8b-instruct`, izolowany mostek HMAC) | **KaTeX `10/12 → 12/12`** (`12/14 → 14/14` bloków) · składnia **`12/12`** · wierność PL **`96,1% → 97,4%`** · błędy autora **`3/3`** · nieczytelność **`1/1`** | Osobny pomiar składni, renderowania KaTeX i wierności transkrypcji: pod `v10.1` poległy `cx-11` (`\begin{tabular}` + goły PL) i `cx-12` (`\mbox`); pod `v10.2` surowe wyjście naprawiło `cx-11` i `cx-12` (`11/12` KaTeX), a deterministyczna normalizacja bezpiecznie domknęła `cx-04` (`\mbox`→`\text`) do **`12/12`** przy pełnym zachowaniu `rawLatex` i `0` samowolnych poprawek błędów autora (`g(2)=5`, `a_{n+1}=5`, `\int = 3`). Szczegóły: [OCR_EVALUATION.md](../docs/OCR_EVALUATION.md). |
| **Natywne GUI Tauri v10.2 przez domyślny launcher (`run-mathnotes-isolated.sh` bez `--dev`)** | `xvfb-run` + `dbus-run-session` + `python3 -B tests/desktop/v10_2_gui_flow.py ... --port 11438` | **PASS** (23 s) | ELF release zweryfikowany → auto-weryfikacja mostka HMAC → import GTK tabeli `cx-11-textbook-table-prose.png` → auto-manifest (`f17d9fd0c63a`, zgoda odznaczona) → powiększenie `125%` i `Dopasuj` `100%` → graficzne kadrowanie myszą z natychmiastowym unieważnieniem manifestu i wyzerowaniem zgody (`f17d9fd0c63a → 28a68280c131 → a6e21bf9d88f`) → świadome zatwierdzenie → rzeczywisty OCR tabeli (482 znaki, `\begin{array}`, **`Składnia LaTeX i podgląd KaTeX poprawne`**) → test walidatora na żywo (`tabular` → `Nieobsługiwane przez KaTeX`, `tabular + $$` → `Błąd składni LaTeX`) → eksport `.tex` (755 B). [v10_2_gui_flow.py](../tests/desktop/v10_2_gui_flow.py) · [zrzut ekranu](../docs/screenshots/v10_2-table-ocr-gui.png) |
| **Regresja natywnego GUI Tauri v10.1 (migracja v8→v9, biblioteka, nowa notatka, OCR)** | `xvfb-run` + `dbus-run-session` + `python3 -B tests/desktop/v10_1_regression_flow.py ... --port 11440` | **PASS** (14 s) | Domyślny launcher uruchomił binarium release v10.2, zmigrował bazę v8 (`0670dcf`) → v9 z kopią `schema-8-*`, wczytał bibliotekę, utworzył nową notatkę, wykonał izolowany OCR z automanifestem i posprzątał procesy. |
| **Regresja natywnego GUI: edytor, historia, zapis, SIGKILL i eksport `.tex`** | `editor_flow.py` + `tex_flow.py --export-only` (release binary v10.2, Xvfb + prywatny D-Bus) | **PASS** (oba) | Potwierdzono brak regresji biblioteki, autosave, `Ctrl+S`, `Plik → Zapisz`, restartu po `SIGKILL`, wyszukiwania, historii, eksportu `.tex` (notatka i deterministyczna próbka OCR R13). |
| **Walidacja plików nie-ELF w launcherze** | Test `run-mathnotes-isolated.sh` (`--check-binary`, `--binary`, brak argumentu) na skryptach podrabiających znacznik, sondzie ELF, starym ELF i świeżym release | **PASS** | Odrzucono podszyty skrypt nie-ELF zarówno w `--check-binary`, jak i `--binary` (`plik nie jest natywnym binarium ELF`), odrzucono sondę i stary ELF, zaakceptowano świeże `target/release/mathnotes`. |
| **Walidacja LaTeX i podgląd KaTeX (Node + offline fixtures)** | `python3 tools/ocr/rehearse.py --validate-only` + `node tests/editor/preview.mjs` + `node tests/editor/validation.mjs` | **PASS** | T10 `6/6` PASS; `validation.mjs` potwierdza rozróżnienie `valid` / `unsupported` (`tabular`, `\mbox`) / `invalid` (`tabular + $$`, zagnieżdżone `$`, niedomknięte `{`, niezgodne `\begin`/`\end`, goły Unicode PL w trybie matematycznym, literówka środowiska). |
| **Testy jednostkowe i integracyjne Rust (domyślne + `local-latex`)** | `cargo fmt --check` + `cargo clippy --locked --offline --all-targets -- -D warnings` + `cargo test --locked --offline --lib` (domyślne i `--features local-latex`) | **97/97 i 98/98 PASS** (0 failed, 4/5 ignored, 2.22 s) | Zawiera 5 testów `ai::ocr_normalize::tests::*`, test `v10_2_native_prepared_fixture_hashes_are_deterministic` oraz rozszerzony `migration_0009_accepts_superseded_4dc9697_v8_checksum_and_rejects_tampered_checksum` wykonujący **rzeczywisty historyczny SQL `0008` z commitu `4dc9697`**. |
| **Pełne scenariusze przeglądarkowe (Firefox BiDi): workspace, edytor, PDF i OCR** | `workspace.mjs`, `workspace.mjs --editor`, `workspace.mjs --pdf`, `tests/ocr/check.mjs` | **PASS** (`Runtime fetch attempts: 0`) | W tym realny drag myszą w trybie „Kadruj myszą”, zoom `125%→100%`, zwinięta sekcja „Zaawansowane” i walidacja LaTeX (`valid` / `unsupported` / `invalid`) w `OcrWorkspace`. |
| **Izolacja jądra + mostek HMAC + Secret Service (oba etapy)** | `bash tools/ocr/run-ollama-isolated.sh --verify-only` + `bash tools/secrets/run-private-keyring-test.sh` | **PASS** (`rc=0`) | Brak regresji `bwrap --unshare-net` (`ENETUNREACH`), wag RO (`EROFS`), HMAC-SHA256 ani GNOME Keyring (Etap 1 `0.03 s`, Etap 2 `0.92 s`). |

## Próby regresji po naprawie v10.1-fix · 13 grudnia 2026 r.

| Próba | Polecenie / scenariusz | Wynik | Dowód |
|---|---|---|---|
| **Rzeczywista aplikacja desktopowa uruchomiona domyślnym launcherem (bez `--dev`) na bazie v10 (schema 8)** | `xvfb-run` + `dbus-run-session` + `python3 -B tests/desktop/v10_1_regression_flow.py ... --port 11438` (uruchamia bezpośrednio `bash tools/ocr/run-mathnotes-isolated.sh`) | **PASS** (32 s) | Launcher zweryfikował i uruchomił czyste binarium release (brak „Odbiór IPC i CSP” i brak `[object Object]`), baza v10 (`0670dcf`, checksum `4d6a1abad...`) przeszła migrację `8 → 9` z kopią `schema-8-*`, biblioteka wczytała istniejącą notatkę, utworzono nową notatkę „Nowa notatka po naprawie v10.1”, wykonano rzeczywisty OCR `qwen3-vl:8b-instruct` przez mostek HMAC (`83` znaki LaTeX), reklasyfikowano niepełny raport `usage` na `conservative`, po zamknięciu `0` pozostałych procesów mostka. [v10_1_regression_flow.py](../tests/desktop/v10_1_regression_flow.py) |
| **Próba na jednorazowej kopii rzeczywistego profilu użytkownika (`~/.local/share/com.mathnotes.app/profile` → `/tmp`)** | Uruchomienie `src-tauri/target/release/mathnotes` w Xvfb/AT-SPI na kopii profilu użytkownika (oryginał nietknięty) | **PASS** | Automatyczna migracja `user_version=8 → 9`, biblioteka wczytana bez błędu, zachowane `3` istniejące notatki i `1` folder, pomyślnie utworzono i zapisano 4. notatkę (`notes=4, folders=1`). |
| **Weryfikacja selekcji binarium w launcherze i znacznika budowy** | `./src-tauri/target/release/mathnotes --print-build-info` + `run-mathnotes-isolated.sh --check-binary` (stare binarium sondy, syntetyczne `probe`, przestarzałe `stale`, świeże `release`) | **PASS** | `--print-build-info` → `MATHNOTES_FRONTEND_KIND=app;SCHEMA_VERSION=9;IPC_OLLAMA_STATUS=1`; launcher odrzucił stare binarium sondy z 12.12, syntetyczne `probe` i przestarzałe `stale`, a zaakceptował świeże binarium release. |
| **Testy jednostkowe i integracyjne Rust (domyślne + `local-latex`)** | `cargo fmt --check` + `cargo clippy --locked --offline --all-targets -- -D warnings` + `cargo test --locked --offline --lib` (domyślne i `--features local-latex`) | **91/91 i 92/92 PASS** (0 failed, 3/4 ignored, 2.19 s) | Zawiera nowe testy regresji: `migration_0009_upgrades_existing_v10_schema_8_db_preserves_notes_and_reclassifies_costs`, `migration_0009_accepts_superseded_4dc9697_v8_checksum_and_rejects_tampered_checksum`, `profile_errors_map_to_distinct_typed_command_errors`. |
| **Scenariusze przeglądarkowe (Firefox BiDi): biblioteka, błędy schematu i OCR** | `node tests/browser/workspace.mjs` + `node tests/ocr/check.mjs` | **PASS** (`Runtime fetch attempts: 0`) | W tym nowy test `invalidSchema` potwierdzający wyświetlenie rzeczywistej przyczyny błędu w panelu biblioteki oraz komunikatu błędu przy kliknięciu „Nowa notatka” zamiast milczącego braku reakcji. |
| **Formatowanie błędów `probe.js`** | Test jednostkowy `formatError()` na `{ code: "newerSchema", message: "..." }` i `Error` | **PASS** | Zwraca `newerSchema: Profil wymaga nowszej wersji MathNotes.` (zero `[object Object]`). |
| **Izolacja jądra + mostek HMAC + Secret Service (oba etapy)** | `bash tools/ocr/run-ollama-isolated.sh --verify-only` + `bash tools/secrets/run-private-keyring-test.sh` | **PASS** (`rc=0`) | Bez regresji izolacji sieciowej, RO wag, HMAC ani GNOME Keyring (Etap 1 `0.03 s`, Etap 2 `0.88 s`). |

## Próby v10.1 · 13 grudnia 2026 r.

**Środowisko:** `Linux 7.3.8-arch1-1 x86_64` (Arch Linux), GPU **AMD Radeon RX 9060 XT (RADV GFX1200, 15,92 GiB VRAM)**, 31 GiB RAM, `ollama 0.40.21-1` + `ollama-vulkan 0.40.21-1`, modele lokalne w `~/.ollama/models`: `qwen3-vl:8b-instruct` (`6,19 GB / 5,77 GiB`, SHA-256 `70e58e37beb15464e19aa903dedb2cba828b89c0fb186f75ff2738c7347b96eb`, pobrany za jawną zgodą właściciela) oraz nietknięty `qwen3-vl:8b` (`6,2 GB`, SHA-256 `9cf69da2b16d097f7def535917c4b55a95d6c7ee5700eb69ab86b01b3cfca487`), `rustc 1.100.1`, `gnome-keyring-daemon`, Firefox headless BiDi, `xvfb-run` + `dbus-run-session` + AT-SPI, tryb offline Rust (`--locked --offline`), **budżet zewnętrznych API = 0 USD**, **zero prywatnych notatek**.

| Próba | Polecenie / scenariusz | Wynik | Dowód |
|---|---|---|---|
| **Pełny przepływ rzeczywistego OCR w natywnym GUI Tauri (WebKitGTK)** | `xvfb-run` + `dbus-run-session` + `run-ollama-isolated.sh --port 11437` + `python3 -B tests/desktop/live_ocr_flow.py src-tauri/target/debug/mathnotes ...` | **PASS** (41 s łącznie z cold startem i anulowaniem) | Pełny przepływ klikany przez AT-SPI w oknie Tauri: otwarcie widoku OCR → potwierdzenie konfiguracji izolowanego mostka → natywne przygotowanie R13 (`pl-03.png`) → wykrycie modeli przez zweryfikowany mostek HMAC (automatyczny wybór `qwen3-vl:8b-instruct`) → manifest → ręczna zgoda → rzeczywista inferencja (`13,3 s` cold start, `83` znaki LaTeX) → podgląd zdjęcia + KaTeX → ręczna korekta PL → natywny eksport `.tex` (`367 B`) → anulowanie kolejnej próby z zachowaniem ręcznej korekty. [live_ocr_flow.py](../tests/desktop/live_ocr_flow.py) · [zrzut ekranu](../docs/screenshots/v10_1-live-ocr-gui.png) |
| **Weryfikacja izolacji jądra + uwierzytelnionego mostka HMAC** | `bash tools/ocr/run-ollama-isolated.sh --verify-only` | **PASS** | IPv4 i IPv6 zablokowane przez jądro (`ENETUNREACH`, `errno=101`), katalog wag RO (`EROFS`, `errno=30`), prywatny loopback OK, plik tokenu hosta niewidoczny wewnątrz `bwrap`, mostek odrzuca `403` bez tokenu, z nagłówkiem `Origin` i dla `/api/pull`, zwraca zweryfikowany `X-MathNotes-Bridge-Proof` HMAC-SHA256 dla `GET /api/tags`. |
| **Skrypt jednopoleceniowy (uruchomienie i sprzątanie)** | `bash tools/ocr/run-mathnotes-isolated.sh --binary <probe>` | **PASS** | Uruchamia izolowane Ollama na wolnym porcie (`127.0.0.1:11435`), eksportuje `MATHNOTES_OLLAMA_URL`, `MATHNOTES_OLLAMA_TOKEN_FILE` (`0600`) i `MATHNOTES_OLLAMA_REQUIRE_ISOLATED=1`, przechodzi uwierzytelnione `/api/tags` (`qwen3-vl:8b`, `qwen3-vl:8b-instruct`) i po zakończeniu usuwa procesy oraz token sesji (`0` pozostałych procesów). |
| **Porównanie `qwen3-vl:8b` (Thinking) vs `qwen3-vl:8b-instruct` + JSON Schema (`pl-01`–`pl-06`)** | Izolowany mostek HMAC + 6 identycznych próbek syntetycznych `pl-01`–`pl-06` + ciągły pomiar DRM/proc wszystkich procesów inferencji | **Instruct `6/6` (`0,94–1,77 s`) vs Thinking `3/6` (`51,6–121,7 s`)** | Instruct z JSON Schema + `repeat_penalty=1.15`: **6/6** poprawnych JSON, **0** błędów polskich znaków, błąd autora `pl-04` zachowany, `illegible` jawnie oznaczony na `pl-03`, VRAM `8,49–8,85 GiB`, RAM wszystkich procesów `5036 MiB` (ładowanie) / `2239 MiB` (warm, `llama-server` `2188 MiB` + `ollama serve` `38 MiB`). Thinking (`format="json"`): **3/6** (3× `done=length`), `51,6–121,7 s`, VRAM `8,57 GiB`, RAM łącznie `5203 MiB` (`6222 MiB` z JSON Schema bez `repeat_penalty`). Szczegóły: [OCR_EVALUATION.md](../docs/OCR_EVALUATION.md). |
| **Testy jednostkowe i integracyjne Rust (domyślne)** | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --lib` | **88 passed, 0 failed, 3 ignored** (2.2 s) | Zawiera nowe testy v10.1: `cost_kind_migration_0008_classifies_incomplete_and_non_final_usage_conservatively`, `v10_1_isolated_env_validation_fails_closed_without_fallback`, `v10_1_mutual_hmac_bridge_auth_blocks_unisolated_server_and_accepts_valid_proof`, `v10_1_spawn_os_blocking_allows_ollama_run_async_from_inside_tokio_runtime`, asercję JSON Schema + `repeat_penalty` w `local_ollama_ocr_end_to_end_pipeline...` oraz pełną regresję R01–R13 i P1–P4. |
| **Testy Rust z `local-latex`** | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib` | **89 passed, 0 failed, 4 ignored** (2.20 s) | Pełna regresja `local-latex` + P4 + v10.1. |
| **Formatowanie i Clippy** | `cargo fmt --check` + `cargo clippy --locked --offline --all-targets -- -D warnings` | **PASS** | 0 błędów, 0 ostrzeżeń. |
| **Rzeczywisty test Secret Service (oba etapy)** | `bash tools/secrets/run-private-keyring-test.sh` | **PASS (kod wyjścia `0`)** | Etap 1 PASS (0.07 s) + Etap 2 PASS (0.89 s) na jednorazowym `gnome-keyring-daemon`. |
| **Budowa frontendu (TS + Vite)** | `pnpm build` | **PASS** (733 ms) | Czysta budowa ze wszystkimi usprawnieniami `OcrWorkspace` + KaTeX `NotePreview`. |
| **Scenariusz przeglądarkowy OCR (Firefox BiDi)** | `node tests/ocr/check.mjs` | **PASS** (`Runtime fetch attempts: 0`) | Pełna regresja T30/T38 w przeglądarce bez ruchu sieciowego. |

### Próby niewykonane i ograniczenia (jawnie odnotowane)

- **Pełna ewaluacja jakości OCR na odręcznych notatkach (`T07`/`T42`/`O03`):** próby v10.1 wykonano wyłącznie na 6 syntetycznych obrazach kontrolnych `v0.1.0` — **nie stanowią pełnego odbioru jakości OCR**.
- **Zewnętrzne API (OpenAI, Anthropic, Gemini) i dodatkowe modele Ollama:** budżet zewnętrznych API = **0 USD**; pobrano wyłącznie 1 dodatkowy model zatwierdzony przez właściciela (`qwen3-vl:8b-instruct`).
- **Niezależna recenzja cross-model:** w tej sesji wykonano wyłącznie samodzielny audyt na Gemini 4 Neon.
- **Otwarte blokady wydaniowe sprzed v8:** odbiór Ubuntu 24.04 (`T06a`), redystrybucja bundla LaTeX (`T06b`), natywne próby Windows.

## Historyczne dowody · v10, v9.2, v9.1, v8.1 i v7
- **v10 (`0670dcf`):** pierwsze lokalne OCR `qwen3-vl:8b` (`pl-01`–`pl-04`), bazowe `run-ollama-isolated.sh` — warunkowo zaakceptowane do prac optymalizacyjnych v10.1.
- **v9.2 (`d39c3d8`):** R10–R13, natywna sonda Tauri WebKitGTK (`PASS P1`).
- **v7 (odebrany na `master`):** [docs/V7_REPORT.md](../docs/V7_REPORT.md#wznowienie-v7--12-grudnia-2026-r).
