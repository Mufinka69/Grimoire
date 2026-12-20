# Stan projektu

## v10.4.1 · Audyt bezpieczeństwa Cloud OCR i foldery · 19–20 grudnia 2026

Gałąź `review/v10.4.1` z `93d04673` zawiera korekty po niezależnym przeglądzie wybranego recenzenta GPT-6.3 Astra (`xhigh`) oraz po akceptacji interfejsu v10.4 przez właściciela z uwagą o folderach. Natywne potwierdzenie zgody, kontrola rozliczeń i błędów zapisu, kadrowanie przed wysyłką, ochrona transkrypcji i bramki benchmarku zostały wzmocnione. Kliknięcie nazwy lub ikony w drzewie przełącza rozwinięcie i ustawia folder aktywny. Zachowano klawiaturę, menu, drag and drop i trwałość rozwinięcia. Próby na syntetycznych danych i lokalnym izolowanym Ollama wykonano przy budżecie 0 USD. Oczekuje na niezależną recenzję ChatGPT i odbiór właściciela przed dalszymi etapami. [Wyniki](../reports/TEST_RESULTS.md) · [Przegląd](../reports/REVIEWER.md) · [Architektura](../reports/ARCHITECT.md) · [Przekazanie](../NEXT_TASK.md)

## v10.4 · Cloud OCR i dokumentacja portfolio · 18–19 grudnia 2026

Na review/v10.4 zintegrowano chmurową ścieżkę OCR z istniejącymi adapterami, SystemCredentialStore i wspólnym Chat/ProviderRegistry. Ręczna zgoda obejmuje kanoniczny kadr, koszt, model i odbiorcę, limity są zerowe domyślnie. Surowe wyniki i rozliczenia pozostają w lokalnej historii. Rozszerzono benchmark o import prób z ledgeru i ocenę powtarzalności, z zachowaniem zamrożonych zbiorów i niezależnych referencji. Zaktualizowano angielskie README, ewidencję modeli i przyszłe wymagania ink/annotation. Budżet rzeczywistych API wyniósł 0 USD. Nie mierzono jakości cloud OCR na żywym modelu. Dowody i ograniczenia prób w [raporcie](../reports/TEST_RESULTS.md), ustalenia recenzji w [REVIEWER](../reports/REVIEWER.md). Oczekuje na zewnętrzną recenzję ChatGPT i odbiór właściciela.

## v10.3.2 · uproszczenie nagłówka biblioteki i poprawka bezpieczeństwa OCR · gotowe do zewnętrznej recenzji, 18 grudnia 2026

Na gałęzi `review/v10.3.2` (utworzonej z `review/v10.3.1` `f7af105`, commit implementacji i testów `e3f0518`, bez zmian w backendzie Rust ani schemacie SQLite 10, bez nowych zależności) wdrożono kompaktowy jednowierszowy nagłówek biblioteki (`Biblioteka` po lewej + 4 spójne ikony z podpowiedziami hover/focus po prawej: `Szukaj — Ctrl+P`, `Nowa notatka`, `Nowy folder`, `Importuj dokument`), domyślnie ukrytą wyszukiwarkę rozwijaną lupą lub `Ctrl+P` i zamykaną `Escape` z poszanowaniem nadrzędnych menu i zachowaniem pozycji przewijania, oraz potwierdzono i naprawiono lukę utraty niewyeksportowanej transkrypcji OCR bez ręcznej edycji (przy imporcie kolejnego zdjęcia, wczytywaniu próbki, błędzie importu, ponownym OCR i zamykaniu okna). Przeszły testy Rust, `local-latex`, `fmt`, Clippy, TypeScript, Vite/Tauri build, Node, Python, Firefox BiDi (5 zestawów) i natywne WebKitGTK (4 zestawy). Zgoda właściciela i niezależna recenzja ChatGPT przed `v10.4` oraz scaleniem do `master` pozostają otwarte. [Wyniki](../reports/TEST_RESULTS.md) · [Architektura](../reports/ARCHITECT.md) · [Przegląd](../reports/REVIEWER.md) · [Przekazanie](../NEXT_TASK.md)

## v10.3.1 · dopracowanie ergonomii i nawigacji · 18 grudnia 2026

Na gałęzi `review/v10.3.1` (utworzonej z `review/v10.3`, bez zmian w backendzie Rust ani schemacie SQLite 10, bez nowych zależności i bez wywołań sieciowych) wdrożono poprawki UX po ręcznych testach właściciela: klikalne breadcrumbs ścieżki folderu zamiast strzałki „W górę”, rozdzielenie zaznaczania folderów od ich rozwijania ze stabilną pozycją przewijania i układu, stały przycisk zwijania biblioteki w lewym górnym rogu aplikacji (`PanelLeft`, zachowane `Ctrl+B`), widoczny przycisk `X`, `Anuluj`, `Escape`, ochronę niezapisanych wyników transkrypcji i czyste przerywanie aktywnego OCR w oknie transkrypcji (bez ukrytego przycisku „Powrót”), niezawodne automatyczne zamykanie menu `Plik` i menu kontekstowych oraz usunięcie zbędnego formularza „Tytuł i folder” z obszaru edytora i PDF (zmiana nazwy przez bibliotekę, menu kontekstowe i `F2`, przenoszenie przez przeciąganie lub menu kontekstowe). Przeszły testy Rust, Clippy, TypeScript, Vite/Tauri build, Node, Python, Firefox BiDi (5 zestawów) i natywne WebKitGTK (4 zestawy). Zgoda właściciela i niezależna recenzja ChatGPT przed rozpoczęciem v10.4 oraz scaleniem do `master` pozostają otwarte. [Wyniki](../reports/TEST_RESULTS.md) · [Architektura](../reports/ARCHITECT.md) · [Przegląd](../reports/REVIEWER.md) · [Przekazanie](../NEXT_TASK.md)

## v10.3 · przekazane do recenzji, 17 grudnia 2026

Właściciel zamknął eksperyment v10.2 z uwagi na niewystarczającą dokładność. Na `review/v10.3` zrealizowano import statycznego WebP, odwracalny kosz z migracją 0010, wspólne drzewo, skróty, ustawienia i nawigację. Testy lokalne oraz niezależny przegląd wewnętrzny zakończone. Zgoda na v10.4 i scalenie pozostają otwarte. [Wyniki](../reports/TEST_RESULTS.md) · [Drzewo](../reports/v10.3/biblioteka.png) · [Menu](../reports/v10.3/menu.png) · [Przekazanie](../NEXT_TASK.md)

## Historia wcześniejszych etapów

**Aktualizacja v7.** Właściciel odebrał T01–T05 i T08–T13 oraz T16, T17 i T20 na Arch. Właściciel odebrał także T18, T19, T21, eksport `.tex`, lokalny wariant T06/T14/T15 na Arch i lokalny prototyp OCR. Zatwierdził rozpoczęcie P4 w ramach v8. [Stan przekazania](../NEXT_TASK.md) · [Zbiorcze wyniki](../reports/TEST_RESULTS.md) · [Rejestr decyzji](DECISIONS.md)

| Obszar | Stan | Wynik |
|---|---|---|
| Inwentaryzacja | Zakończona | Starter Tauri/React w commicie `bb9e593`. Przejrzano manifesty, lockfile, punkty wejścia, konfigurację okna, CSP, capabilities, ustawienia Vite i dotychczasowe instrukcje. |
| Analizy specjalistyczne | Zakończone | Porównano desktop/UI/WWW, pracę z matematyką i AI oraz bezpieczeństwo/dane/wydajność. Uzgodniono granice portów, pochodzenie cytatu i model izolacji. [Synteza](ARCHITECTURE.md) |
| Wymagania i plan | Przygotowane | 22 wymagania z próbami odbiorowymi, etapy P0–P7 oraz 42 zadania z właścicielami, zależnościami i dowodami odbioru. [Wymagania](REQUIREMENTS.md) · [Etapy](ROADMAP.md) · [Zadania](TASKS.md) |
| Zespół | Skonfigurowany w repozytorium | Instrukcje współpracy i definicje frontend, backend, ai-engineer, reviewer. [Instrukcje](../AGENTS.md) · [Definicje ról](../.codex/agents/) |
| P2 | Edytor odebrany, lokalny skład Arch w v7 | Foldery, edycja, zapis, podgląd i historia. Odbiory składu obejmują osobne warianty lokalne i wydaniowe. |
| P3 | Czytnik v7 po próbach na Arch | Import, wirtualizacja, pozycja per książka, kotwice i wznawialne wyszukiwanie. T18, T19 i T21 odebrano na Arch. |

## Wpływ zatwierdzonych korekt

| Zmiana | Moduły i zależności |
|---|---|
| 1–2 · Arch, Ubuntu, Windows i WWW | Profil deweloperski Arch, odbiór Ubuntu. Porty plików, kluczy i kompilatora izolują zależności desktop. Przeglądarkowy adapter testuje wspólne widoki. |
| 3 · Gemini i modele lokalne | Dostawcy implementują wspólny port. Selektor kontekstu, czat i cytowania zachowują jeden kontrakt. |
| 4–5 · Zgoda i szacunki | Rust waliduje zakres i budżet, SQLite przechowuje dowody wysyłki, UI pokazuje manifest i dwa tryby. Historia wymaga śledzenia pochodzenia. |
| 6 i 10 · Pełny skład offline i profile | P1 sprawdza pakiety i fonty. Rewizja przypina profil składu. Rozszerzenie o własne profile zachowuje granicę izolacji. |
| 7 · Zapis roboczy i historia | Edytor i SQLite używają generacji zapisu. Kompilacja działa na migawce, indeks biblioteki widzi bieżącą treść, cytowanie używa trwałej rewizji. |
| 8 · Próba OCR | P1 dostarcza dowód wykonalności i materiał do doboru modelu. Produkcyjny OCR używa w P5 zgody i zapisu opracowanych wcześniej. |
| 9 · Automatyczny kontekst | P4 zależy od ekstrakcji P3. FTS5 tworzy bazę porównawczą dla P6 i podlega tej samej kontroli zakresu co wybór ręczny. |
| 11 · Limity Codex | Polityka Sol i Astra jest w instrukcjach zespołu. Pliki TOML nie wymuszają modelu ani nakładu rozumowania. |

## Niezależna recenzja P0

Reviewer (GPT-6.2 Astra) wskazał cztery rozbieżności. Backlog wymaga teraz decyzji o modelu przed T32, również przy niezweryfikowanym wyniku próby. T31 i T33 sprawdzają zachowanie niezarchiwizowanego stanu sprzed wstawienia oraz jeden punkt wyniku mimo ponowienia operacji. Uruchomienie adaptera przeglądarkowego jest w P1. Ręczna autoryzacja każdego obrazu i OCR ma status propozycji O02.

## Odbiory P1 · 9 grudnia 2026 r.

| ID | Stan | Próby i dowody |
|---|---|---|
| T01 | Odebrane | Firefox w Arch Linux wczytał „Granice ciągów” z adaptera pamięciowego, przeszedł do pozycji klawiaturą i odzyskał listę po błędzie adaptera. Tauri jest importowane w adapterze platformowym. [Scenariusz](../tests/browser/workspace.mjs) |
| T02 | Odebrane | Natywne okno z wypakowanego `.deb` wczytało bibliotekę. Drugi pakiet użył lokalnej strony odbiorowej przy tych samych ACL i CSP. Dopuścił `library_list`, odmówił `ipc_probe_denied` i zablokował obraz HTTP. Komunikaty o zajętym profilu i nowszym schemacie przeszły scenariusz w Firefoksie. [Próba wydaniowa](../tests/desktop/) |
| T03 | Odebrane | W Firefoksie przy 800 × 600 oraz 1280 × 800 sprawdzono dwa separatory, otwieranie, zamykanie, powrót fokusu oraz zachowanie wymiarów i szkicu. Aktywny tytuł pozostaje widoczny po otwarciu szuflady. [Scenariusz](../tests/browser/workspace.mjs) |
| T04 | Odebrane | Pięć testów na tymczasowych profilach SQLite, w tym inicjalizacja z FK, FTS5 i WAL, odmowa nowszego schematu, blokada drugiego writera, kopia oraz zachowanie danych po błędzie migracji. Reviewer odtworzył zestaw na Arch. [Magazyn](../src-tauri/src/storage/) |
| T05 | Odebrane | Trzy testy Rust objęły równoczesne zakończenie i anulowanie. W wydaniowym webview potwierdzono ponowne podłączenie z aktualną migawką, kolejne zdarzenia i jeden stan końcowy mimo ponowienia anulowania. [Rejestr](../src-tauri/src/jobs/) · [Próba wydaniowa](../tests/desktop/) |
| T06 | Arch sprawdzony · odbiór częściowy | Z pustym cache i zasobami wypakowanej paczki próbnej powstały oba PDF. Próby braku zasobu i nieznanego makra dały diagnostykę bez PDF. Kontrole pliku, sieci, czasu, pamięci i tmpfs przeszły. Na Ubuntu 24.04.5 AppArmor zatrzymał bubblewrap przed próbą składu. Audyt 280 plików i silnika wykazał braki do uzupełnienia przed redystrybucją. [Arch](LATEX_P1.md) · [Ubuntu](UBUNTU_2404.md) · [Audyt](LATEX_LICENSES.md) |
| T07 | Częściowo, reszta odroczona | Kontrole v0.1.0 obejmują 24 PNG, odpowiadające strony PDF, podział 8/16 i pięć pytań z kluczem. Reviewer odtworzył walidację i sprawdził przykłady. Odbiór wymaga zdjęć pisma co najmniej trzech osób, dwóch niezależnych adnotacji i zamrożenia zbioru według zatwierdzonych progów wyjściowych. [Instrukcja zdjęć](OCR_CAPTURE.md) · [Karty do przepisania](OCR_KARTY.html) [Korpus i protokół](OCR_EVALUATION.md#t07--zestaw-kontrolny-v010) |
| T42 | Część lokalna wykonana, reszta odroczona | Fikcyjna próba na 16 kontrolach odtworzyła 0/903 błędów znaków dla wzorca i 117/903 dla wariantu z awariami. Zmierzono punktację i obsługę błędów. Zero wywołań, transferu i wydatków. Jakość modeli, ręczna korekta i czas odpowiedzi wymagają właściwego zbioru i decyzji O03. [Wyniki i propozycja budżetu](OCR_EVALUATION.md#t42--próba-lokalna-i-stan-porównania) |

Reviewer (GPT-6.2 Astra) powtórzył testy Rust, Firefoksa i składu na Arch oraz sprawdził wyniki z wydaniowego webview. [Raport niezależny](P1_REVIEW.md) · [Propozycje O01–O04](DECISIONS.md#propozycje-po-próbach-p1)


## Odbiór T08–T13 · 10 grudnia 2026 r.

| ID | Stan | Wynik |
|---|---|---|
| T08 | Odebrane przez właściciela | Trwała kopia robocza, migracja z kopią, kontrola generacji, ponowienie zapisu oraz odmowa cyklu folderów. Po wymuszonym restarcie odczytano potwierdzony tekst. |
| T09 | Odebrane przez właściciela | CodeMirror, autosave 750 ms i limit 5 s, wspólny zapis z Plik → Zapisz i Ctrl+S, zapis przed przełączeniem i zamknięciem. Po błędzie szkic pozostaje dostępny. |
| T10 | Odebrane przez właściciela | Korpus PL oraz wzory wyrenderowane offline w KaTeX. Limit i błąd makra sprawdzono na konkretnych blokach. |
| T11 | Odebrane przez właściciela | Porównanie konfliktu, punkt historii po 10 min pracy ze zmianami i atomowe przywrócenie ze stanem sprzed zmiany. |
| T12 | Odebrane przez właściciela | Indeks FTS5 zwraca bieżącą zapisaną notatkę po tytule i treści. |
| T13 | Odebrane przez właściciela | Notatka przeniesiona do folderu została znaleziona przez polską frazę i otwarta po restarcie. |
| T14 | Blokada T06 | Ubuntu potwierdziło działanie złożonej etykiety workera i wykazało problem z wyłącznością etykiety przygotowawczej. Otwarty pozostaje również odbiór licencji Tectonic i zasobów. |
| T15 | Blokada T14 | Aplikacja informuje o niedostępności pełnego składu PDF. |

[Raport testów](P2_TESTS.md) · [Niezależna recenzja](P2_REVIEW.md) · [Wydaniowe okno edytora](screenshots/edytor.png)

[Regresja i stan odbioru P2](P2_ACCEPTANCE.md) · [Recenzja T06](T06_REVIEW.md)

## Przekazanie v6

| ID | Stan | Wynik |
|---|---|---|
| T06a | W toku | Pełna próba izolacji z kandydatem PL+EN przeszła na Arch. Projekt nadzorcy dla Ubuntu przeszedł recenzję i czeka na decyzję o zmianie granicy zaufania. Domyślne zabezpieczenia systemu obowiązują. [Projekt](LATEX_SUPERVISOR_PROPOSAL.md) |
| T06b | W toku | Profil PL+EN ograniczono do 104 plików. Dwie czyste budowy Tectonic na Arch dały identyczny ELF. Otwarty pozostaje komplet odpowiadających źródeł i not oraz kandydat wydaniowy i próba instalacyjna Ubuntu. [Profil](LATEX_PL_EN.md) · [Budowa](TECTONIC_ARCH_BUILD.md) |
| T16 | Implementacja i próby gotowe do odbioru | Natywny wybór PDF, publikacja atomowa i odzyskanie po przerwanym zapisie oraz zatwierdzeniu bazy. |
| T17 | Implementacja i próby gotowe do odbioru | Pierwsza strona z ok. 105 MB w siedmiu odczytach obejmujących 410 754 B. Wydaniowy webview potwierdził render i typowane błędy. |
| T20 | Implementacja i próby gotowe do odbioru | Wydaniowy webview potwierdził anulowanie i wznowienie. Testy Rust objęły restart, własność próby i atomowość partii. |
| T14, T15, T18, T19, T21 | Zablokowane zależnościami | T06 → T14 → T15 → T18 → T19 i T21. |

[Próby PDF](PDF_P3_TESTS.md) · [Recenzja v6](V6_REVIEW.md) · [Wyniki i blokady](V6_REPORT.md)

## Prace v7

| Zakres | Stan prac |
|---|---|
| T18, T19, T21 | Implementacja i próby gotowe do odbioru na Arch. Zwykłe wydanie w WebKit potwierdziło import, foldery, osobną pozycję dwóch książek po restarcie, kotwicę, wyszukiwanie i stan skanu. [Raport](V7_REPORT.md) |
| T06/T14/T15 · lokalny Arch | Implementacja i próby gotowe do odbioru deweloperskiego. Profil PL+EN, izolowany skład z migawki, anulowanie, diagnostyka i PDF.js. Próby izolacji i rzeczywistego okna przeszły. [Lokalna konfiguracja](LATEX_ARCH_LOCAL.md) |
| T06 · wydanie | Warunki redystrybucji i odbiór Ubuntu pozostają otwarte. Rozwój nadzorcy Ubuntu jest zatwierdzony, a dopuszczenie wymaga pełnych prób i recenzji. [Projekt Ubuntu](LATEX_SUPERVISOR_PROPOSAL.md) · [Audyt PL+EN](LATEX_PL_EN.md) |
| Eksport i OCR | Natywny eksport `.tex` przeszedł nowy zapis i obie odpowiedzi na potwierdzenie nadpisania. Prototyp transkrypcji z deterministycznym adapterem przeszedł próby lokalne. Rzeczywista ocena OCR pozostaje odroczona. [Prototyp](OCR_LOCAL_PROTOTYPE.md) |
| Windows | Przegląd platformy zakończony. Brak środowiska do zaliczenia próby. [Przenośność](WINDOWS_PORTABILITY.md) |

## Wznowienie v7 · 12 grudnia 2026 r.

Początkowy `HEAD` `5d90f37` zawierał implementację, poprawki z pierwszej recenzji i raporty. Śledzone pliki i indeks Git były czyste. Lokalne archiwa pozostały obok drzewa źródłowego. Przy wznowieniu sprawdzono istniejące funkcje i naprawiono przypadki brzegowe. [Raport](V7_REPORT.md#wznowienie-v7--12-grudnia-2026-r) · [Ponowna recenzja](V7_REVIEW.md#ponowna-recenzja-v7)

| Zakres | Dowód ze wznowienia |
|---|---|
| T18, T19, T21 | Firefox potwierdził nawigację podczas odczytu stanu anulowanego indeksu, wznowienie po tym odczycie, brak trafień i osobny stan skanu. W WebKitGTK ponownie przeszedł scenariusz z 500-stronicową książką, restartem, kotwicą i wyszukiwaniem. |
| T06/T14/T15 · lokalny Arch | Odtworzono przypięty Tectonic i powtórzono próby izolacji, korpusu oraz integracji z profilem. W WebKitGTK przeszły skład, PDF.js, błąd z przejściem do źródła, oznaczenie starszej generacji i anulowanie. Firefox sprawdził późne anulowanie po publikacji PDF. |
| Eksport `.tex` | Próby Rust objęły zmianę katalogu przed publikacją i po niej, w tym zachowanie obu wersji. GTK potwierdził odmowę i potwierdzoną podmianę oraz dokładne UTF‑8. |
| OCR | Firefox potwierdził odrzucenie błędnego obrazu z zachowaniem korekty, skuteczne anulowanie, edycję i przekazanie do portu eksportu. Zero wywołań `fetch`. W WebKitGTK zapisano ręczną korektę syntetycznego OCR przez selektor GTK. |
| Windows | Uzupełniono analizę API plików i próby wymagane przed użyciem natywnych dialogów oraz podmiany plików. [Przenośność](WINDOWS_PORTABILITY.md) |

## Prace v8 · 12 grudnia 2026 r.

Realizacja fundamentu P4 na gałęzi `review/v8` z zerowym budżetem rzeczywistych wywołań API (oczekuje na niezależną recenzję zewnętrzną i odbiór właściciela). [Fundament P4](P4_FOUNDATION.md) · [Wyniki prób](../reports/TEST_RESULTS.md) · [Przegląd](../reports/REVIEWER.md)

| Zakres | Stan na `review/v8` | Dowód |
|---|---|---|
| Skład lokalny Arch (skrypt) | Gotowe do odbioru | Skrypt uruchamiania istniejącego profilu LaTeX przeszedł `--check` na przypiętym profilu v7 i odrzucił starsze binarium o innym SHA-256. [Procedura](LATEX_ARCH_LOCAL.md#przygotowanie-deweloperskie) |
| T22 · Kontrakt dostawców | Gotowe do odbioru | Wspólny port `Provider`, `ModelSpec` (z `model_version`, `image_limits`, `requires_credential`), estymacja, strumień zdarzeń, anulowanie i deterministyczny adapter z pełnym zestawem przypadków awarii. [Port](../src-tauri/src/ai/provider.rs) |
| T23 · Kontekst i manifest | Gotowe do odbioru | Przypinanie rewizji notatek, stron PDF i zaznaczeń `PdfAnchor`, zakresy UTF-8, skróty SHA-256, publiczny wgląd w historię i usuwanie zależnych tur po odpięciu źródła. [Selektor](../src-tauri/src/ai/context.rs) |
| T24 · Magazyn kluczy API | Gotowe do odbioru (z otwartym testem żywego demona keyring) | Port `CredentialStore`/`CredentialReader`, adapter Linux Secret Service (Unix socket + UID + `,guid=`), komendy IPC z białą listą katalogu i zerowaniem pamięci, zero wycieków do SQLite/IPC/logów. Przeszedł test prywatnego D-Bus bez demona; test z żywym jednorazowym demonem Secret Service pozostaje do wykonania na środowisku z `gnome-keyring-daemon`. [Port](../src-tauri/src/ai/secrets.rs) · [Komendy](../src-tauri/src/ai/secrets_commands.rs) |
| T25 i T40 · Historia, zgoda i budżet | Gotowe do odbioru | Migracje v5 i v6 (`ai_conversations`, `ai_attempts`, `ai_sessions`, `ai_consents`), atomowa rezerwacja w transakcji, wiązanie zgody rozmowy z `credential_revision`, serializacja `revoke`/`allow_conversation`, obsługa paniki (`ActiveGuard`), idempotencja i odzyskiwanie po restarcie (`processLost`/`sessionEnd`). [Bramka](../src-tauri/src/ai/chat.rs) |
| Kontrakt przyszłego OCR | Gotowe do odbioru | Walidacja PNG/JPEG bez metadanych, `Block::Illegible`, obsługa nieczytelnych kadrów, sanitacja komentarzy, `OcrReview` z rozróżnieniem rozpoznania i korekty, wymuszone zatwierdzenie przed eksportem `.tex`, bramka `prepare_ocr`/`send_ocr` (wyłącznie ręczna zgoda O02) i test niezależnego adaptera dla dowolnego obrazu PNG. [OCR](../src-tauri/src/ai/ocr.rs) |
| Praca wieloagentowa | Gotowe do odbioru | `AGENTS.md` jako nadrzędne źródło zasad, zachowane `.codex/`, dodane `CLAUDE.md` i `GEMINI.md` (z oficjalnym `@AGENTS.md`; AGY odkrywa natywnie). [AGENTS.md](../AGENTS.md) |

### Poprawki po zewnętrznej recenzji i rozszerzenie dokumentacji · v8.1

| Zakres | Stan | Dowód |
|---|---|---|
| R01 · Walidacja i sanitacja JPEG | Naprawione | Pełny skan `SOI..EOI` przez wszystkie skany progresywne, odrzucenie danych po `EOI` i metadanych w całym strumieniu, bezpieczne dekodowanie `zune-jpeg 0.5.15` (`DecoderOptions::new_safe()`) i przekodowanie na czysty PNG w `Image::prepare_from_untrusted`. [ocr.rs](../src-tauri/src/ai/ocr.rs) · [provider/tests.rs](../src-tauri/src/ai/provider/tests.rs) |
| R02 · Walidacja i sanitacja PNG | Naprawione | Pełna weryfikacja struktury i kolejności chunków (`IHDR`/`IDAT`/`IEND`, brak APNG i trailing bytes), weryfikacja CRC-32 i dekompresji IDAT przez `png 0.18.1` (już w `Cargo.lock`) z limitem 64 MiB oraz przekodowanie bez metadanych. [ocr.rs](../src-tauri/src/ai/ocr.rs) · [provider/tests.rs](../src-tauri/src/ai/provider/tests.rs) |
| R03 · Błędy zapisu SQLite i `ActiveGuard` | Naprawione | `ActiveGuard` rozbrajany dopiero po sukcesie finalizacji transakcji i zwolnieniu slotu `gate.active`; obsługa błędów zapisu i cofniętego `release()` w `Sink::finish()`/`OcrSink::finish()` z best-effort `interrupted (storage)` i zachowaniem rezerwacji budżetu oraz testem restartu. [chat.rs](../src-tauri/src/ai/chat.rs) · [chat/tests.rs](../src-tauri/src/ai/chat/tests.rs) |
| R04 · Izolowany test Secret Service | Częściowo (blokada środowiskowa Etapu 2) | Utworzono odtwarzalny skrypt [run-private-keyring-test.sh](../tools/secrets/run-private-keyring-test.sh). Etap 1 (`linux_absent_service_is_unavailable`) **PASS**; Etap 2 (`linux_private_keyring_lifecycle_and_lock`) uczciwie raportuje kodem `2` brak `gnome-keyring-daemon` na hoście Arch (`ksecretd` wymaga interaktywnego promptu GUI; nie modyfikowano KWallet użytkownika). |
| Wizja wieloplatformowa P8–P10 i priorytet OCR (O05/O06) | Udokumentowane (do decyzji właściciela) | Utworzono [CROSS_PLATFORM_ANALYSIS.md](CROSS_PLATFORM_ANALYSIS.md), zaktualizowano [ROADMAP.md](ROADMAP.md), [REQUIREMENTS.md](REQUIREMENTS.md), [ARCHITECTURE.md](ARCHITECTURE.md), [DECISIONS.md](DECISIONS.md) i [TASKS.md](TASKS.md). Brak przedwczesnej implementacji P5–P10. |

## Prace v9 (Wariant A) · 12 grudnia 2026 r.

Po warunkowym zatwierdzeniu fundamentu P4 oraz R01–R03, zatwierdzeniu `O05` (priorytet OCR) i `O06` (kierunek P8–P10) oraz zgody na v9 (Wariant A), na gałęzi `review/v9` (utworzonej z `review/v8` `e82b4f3`) zrealizowano adaptery rzeczywistych dostawców AI, przygotowanie OCR T30/O05 oraz przygotowanie ewaluacji T07/T42 (budżet rzeczywistych wywołań API = **0 USD**). [Fundament i adaptery](P4_FOUNDATION.md) · [Wyniki prób](../reports/TEST_RESULTS.md) · [Przegląd](../reports/REVIEWER.md)

| Zakres | Stan na `review/v9` | Dowód |
|---|---|---|
| Domknięcie v8.1 (PNG CRC + izolacja D-Bus R04) | PNG CRC zamknięte; **R04 Etap 2 nadal otwarte (blokada środowiskowa)** | Jawna weryfikacja `crc32fast` na każdym chunku PNG (w tym końcowy `IDAT` i `IEND`) z testami regresji. Skrypt [run-private-keyring-test.sh](../tools/secrets/run-private-keyring-test.sh) utwardzony minimalnym `dbus.conf` bez `<standard_session_servicedirs/>` (brak auto-aktywacji `ksecretd`/`kwalletd6`). Etap 1 **PASS**; Etap 2 zwraca `rc=2` — wymaga `sudo pacman -S gnome-keyring` po zgodzie właściciela. **T24 nie jest deklarowane jako w pełni odebrane przed zaliczeniem R04.** |
| T27 · Adapter OpenAI | Gotowe do recenzji (testy loopback) | [openai.rs](../src-tauri/src/ai/openai.rs) + [http_stream.rs](../src-tauri/src/ai/http_stream.rs): Responses API (`/v1/responses`), `store: false`, brak `tools`, modele tekstowe i wizyjne (`gpt-6.2-sol`, `gpt-6.1-terra`, `gpt-6-luna`, `gpt-6.3-astra`, cennik `2026-12-12`), obrazy base64, SSE (limit 1 MiB), anulowanie przed startem i w locie, brak przekierowań i ponowień, wymuszony HTTPS, raportowanie `Usage` i rozliczenie nadwyżki. |
| T28 · Adapter Anthropic | Gotowe do recenzji (testy loopback) | [anthropic.rs](../src-tauri/src/ai/anthropic.rs) + [adapter_tests.rs](../src-tauri/src/ai/adapter_tests.rs): Messages API (`/v1/messages`), `claude-sonnet-5-5`, `claude-opus-5-5`, `claude-haiku-5-5`, ten sam port `Provider`, brak `tools`, wspólne testy kontraktu, przełączanie OpenAI ↔ Anthropic w tej samej rozmowie oraz brak wycieku sekretów do SQLite. |
| Kontrola kosztów i bezpieczeństwo adapterów | Gotowe do recenzji | `ProviderRegistry` kierujący po pełnym `(provider_id, recipient_id, model_id)`, cennik `Pricing` i konserwatywne `settle_usage` (zwrot nadwyżki tylko dla `Complete`/`Limited` z `final_report == true`), wiązanie ręcznej zgody i zgody rozmowy z `credential_revision` (rotacja klucza unieważnia zgodę), sprawdzenie cofnięcia/anulowania tuż przed HTTP. [provider.rs](../src-tauri/src/ai/provider.rs) · [chat.rs](../src-tauri/src/ai/chat.rs) |
| T30 / O05 · Przygotowanie OCR (backend + UI trybu testowego) | Gotowe do recenzji (tryb testowy, 0 wywołań sieciowych) | `Image::prepare_with_options` (EXIF Orientation 1..=8 przed usunięciem metadanych, wstępne usuwanie `APP1..APP15`/`COM` przed dekoderem `zune-jpeg`, obrót `0/90/180/270°`, kadrowanie, czysty PNG + SHA-256), `OcrPageRef` + `merge_page_latex`, lokalne komendy IPC (`ai_ocr_catalog`, `ai_ocr_prepare`, `ai_ocr_estimate` — zdalne modele zablokowane `live_enabled: false`) oraz rozszerzony widok [OcrWorkspace.tsx](../src/features/ocr/OcrWorkspace.tsx) przetestowany w headless Firefox BiDi ([check.mjs](../tests/ocr/check.mjs), `fetchAttempts = 0`). |
| Kolejni dostawcy (Gemini, Ollama) i ewaluacja T07/T42 (O03) | Przygotowane projektowo i budżetowo (bez wywołań API) | Zweryfikowano mapowanie Google Gemini i lokalnych modeli wizyjnych (Ollama) na wspólny port `Provider` jako osobne zadanie `T38` ([P4_FOUNDATION.md](P4_FOUNDATION.md)). Zaktualizowano [OCR_EVALUATION.md](OCR_EVALUATION.md) o aktualne modele, cenniki 12.12.2026, progi i warianty budżetu `O03` (2,00–3,50 USD). |

### Poprawki bezpieczeństwa (R05–R09), Secret Service i rozszerzenie dostawców · v9.1 (12 grudnia 2026 r.)

Po zewnętrznej recenzji v9 (`38ceb95`) oraz instalacji `gnome-keyring` na hoście Arch, na `review/v9` zamknięto wszystkie pięć ustaleń bezpieczeństwa `R05–R09`, zaimplementowano adaptery `T38a` (Google Gemini) i `T38b` (lokalny Ollama) oraz podłączono wspólny katalog i natywne IPC OCR do widoku desktopowego (budżet rzeczywistych wywołań API = **0 USD**). [Fundament i adaptery](P4_FOUNDATION.md) · [Wyniki prób](../reports/TEST_RESULTS.md) · [Przegląd](../reports/REVIEWER.md)

| Zakres | Stan na `review/v9` | Dowód |
|---|---|---|
| **R05 · Secret Service (`T24` / `R04`)** | **Naprawione i zaliczone** | Potwierdzona przyczyna `InvalidEntry`: GNOME Keyring automatycznie dodaje standardowy atrybut `xdg:schema = org.freedesktop.Secret.Generic`. `exact_attributes` w [linux.rs](../src-tauri/src/ai/secrets/linux.rs) weryfikuje dokładnie `application`, `provider-id`, `recipient-id` i dopuszcza wyłącznie ten jeden opcjonalny atrybut systemowy (odrzucając obce schematy i dodatkowe klucze). `bash tools/secrets/run-private-keyring-test.sh` przechodzi **oba etapy z kodem wyjścia `0`** (zapis, odczyt, rotacja, izolacja zakresów, usuwanie i blokada na jednorazowym `gnome-keyring-daemon`). |
| **R06 · Anulowanie po rozpoczęciu HTTP** | **Naprawione** | `Event::Started` emitowane tuż przed `.send()` we wszystkich adapterach HTTP; anulowanie podczas oczekiwania na nagłówki zachowuje 100% rezerwacji, a potwierdzone anulowanie przed rozpoczęciem I/O nadal zwraca pełną rezerwację. Test `r06_cancel_while_waiting_for_http_headers_preserves_reservation_on_openai_and_anthropic`. |
| **R07 · Rozliczanie obrazów i przekroczeń budżetu** | **Naprawione** | Usunięto podwójne naliczanie tokenów obrazowych przez jawne `ImageBilling::IncludedInInputTokens` i osobne modele tokenizacji per dostawca (`OpenAiHighDetail`, `AnthropicPatches28`, `GeminiTiles768`, `LocalPatches28`), uwzględniono pełną instrukcję OCR JSON, zablokowano niewycenialne modele zdalne w limicie budżetu oraz dodano `BudgetSettlement` + `charge_overrun` (przekroczenie rezerwacji obciąża księgę i blokuje kolejne żądania). Test `r07_pricing_reference_values_no_double_counting_overrun_and_unpriceable_blocking`. |
| **R08 · Limity HTTP, `no_proxy()` i `Url::parse`** | **Naprawione** | Łączny deadline żądania (`DEFAULT_TOTAL_TIMEOUT = 90 s`) obejmujący połączenie, wysyłkę, nagłówki, strumień i odczyt błędu; bezwarunkowe `.no_proxy()`, `redirect::Policy::none()`, brak ponowień oraz ścisła walidacja przez standardowy parser `reqwest::Url::parse` (schemat, host, port, brak userinfo/fragmentu, ścisły literalny loopback). Test `r08_total_request_timeout_and_r09_bounded_ocr_response_and_sse_events`. |
| **R09 · Ograniczenie odpowiedzi OCR i zdarzeń SSE** | **Naprawione** | Limit `MAX_OCR_RESPONSE_BYTES` (256 KiB), `MAX_TEXT_RESPONSE_BYTES` (512 KiB), `MAX_STREAM_BYTES` (4 MiB), `MAX_SSE_EVENTS` (8 192) oraz pre-alokacyjna walidacja `MAX_BLOCKS`/`MAX_UNCERTAINTIES` (256) w [http_stream.rs](../src-tauri/src/ai/http_stream.rs). Test wieloczęściowego strumienia przekraczającego 256 KiB potwierdza przerwanie bez publikacji szkicu i bez zwrotu rezerwacji. |
| **T38a · Google Gemini** | **Gotowe do recenzji (testy loopback)** | [gemini.rs](../src-tauri/src/ai/gemini.rs): `streamGenerateContent?alt=sse`, klucz wyłącznie w nagłówku `x-goog-api-key`, `systemInstruction`, brak `tools`, publiczne modele (`gemini-4-neon`, `gemini-4-hydrogen`, `gemini-3.8-flash`, `gemini-3.5-flash-lite`), pomijanie części `thought: true` w wyjściu przy rozliczaniu `thoughtsTokenCount`, pełny OCR i kontrola błędów/odmów `SAFETY`. |
| **T38b · Lokalne modele wizyjne (Ollama)** | **Gotowe do recenzji (testy loopback)** | [ollama.rs](../src-tauri/src/ai/ollama.rs): wyłącznie literalny loopback (`127.0.0.1` / `[::1]`), `no_proxy()`, `discover_loopback` (`/api/tags` + `/api/show`) rozróżniające tekst vs wizję i **filtrujące modele chmurowe/zdalne** (`:cloud`, `remote_host`, `remote_model`, `size == 0`), NDJSON streaming, 0 USD, obsługa 404/niedostępnego serwera oraz lokalna komenda IPC `ai_ollama_discover`. |
| **Natywne podłączenie UI OCR i próba WebKitGTK** | **Gotowe do recenzji** | Wspólny katalog 4 dostawców i R07 wycena w [ocr.ts](../src/platform/memory/ocr.ts) oraz [tauri/ocr.ts](../src/platform/tauri/ocr.ts) podłączone w [main.tsx](../src/main.tsx) → [App.tsx](../src/app/App.tsx) → [OcrWorkspace.tsx](../src/features/ocr/OcrWorkspace.tsx) (0 importów `@tauri-apps` w widokach). Natywna próba WebKitGTK w Xvfb ([probe.js](../tests/desktop/probe.js)) zaliczyła `ai_ocr_catalog`, `ai_ocr_prepare`, `ai_ocr_estimate`, odrzucenie modelu tekstowego, ACL i CSP (`PASS P1`). |

### Stabilizacja AI (R10–R13) i lokalny przepływ OCR Ollama · v9.2 (12 grudnia 2026 r.)

Po warunkowej akceptacji R05–R09 i testów Secret Service z v9.1 (`fd4937f`), na `review/v9` wdrożono poprawki `R10–R13`, jawne wyłączenie ponowień HTTP (`reqwest::retry::never()`), kompletną ścieżkę lokalnego OCR Ollama (UI → IPC → R12 live digest → `OcrDraft` → korekta → `.tex`) oraz instrukcję uruchomienia i propozycję izolacji sieciowej procesu Ollama (budżet rzeczywistych wywołań API = **0 USD**, pobranych modeli Ollama = **0**). [Wyniki prób](../reports/TEST_RESULTS.md) · [Przegląd](../reports/REVIEWER.md) · [Instrukcja OCR](OCR_EVALUATION.md)

| Zakres | Stan na `review/v9` | Dowód |
|---|---|---|
| **R10 · Przekroczenie budżetu rozmowy** | **Naprawione** | Usunięto niekontrolowane odejmowanie `u64` w [chat.rs](../src-tauri/src/ai/chat.rs); `Grant::can_admit` i `Gate::can_admit` używają saturacji i `checked_add`, a przekroczenie limitu rozmowy bezwarunkowo odrzuca kolejne płatne próby mimo dostępnego budżetu sesji. Test `r10_conversation_overrun_no_panic_and_r11_concurrent_refund_never_resurrects_budget`. |
| **R11 · Trwała księga rzeczywistych wydatków** | **Naprawione** | Migracja v7 [0007_ai_actual_spend.sql](../src-tauri/migrations/0007_ai_actual_spend.sql) rozdziela limit autoryzacji od nieograniczonego `actual_spent` i bieżących `open_reserved` (w `ai_sessions` i `ai_consents`) oraz `actual_cost` w `ai_attempts`; `recover_after_restart` przenosi otwarte rezerwacje do `actual_spent`; równoległy zwrot z innej próby nigdy nie przywraca budżetu, gdy rzeczywiste wydatki przekraczają limit. Testy migracji v6→v7 (`actual_spend_migration_upgrades_v6_and_preserves_open_and_settled_ledger`) i współbieżnego zwrotu po nadwyżce. |
| **R12 · Faktycznie lokalne wykonanie Ollama** | **Naprawione** | Statyczne wpisy katalogu Ollama nie mają digestu (`model_version: None`, `live_enabled: false`) i nie mogą uruchomić inferencji. `Manifest` i `OcrManifest` wpinają `model_version` (pełny digest) przed zapieczętowaniem SHA-256. Bezpośrednio przed `POST /api/chat` adapter [ollama.rs](../src-tauri/src/ai/ollama.rs) ponownie wywołuje limitowane `/api/tags` (≤ 1 MiB) i `/api/show` (≤ 512 KiB), sprawdza digest, `remote_host`/`remote_model`/zdalne `FROM` w `modelfile` i zamyka się fail-closed na podmianę na model zdalny lub błąd odczytu. Test `r12_ollama_pre_inference_verification_blocks_remote_swap_digest_change_and_oversized_metadata`. Propozycja izolacji sieciowej OS (systemd `IPAddressDeny=any` / `unshare --net`) w [OCR_EVALUATION.md](OCR_EVALUATION.md). |
| **R13 · Natywne przygotowanie wszystkich PNG i JPEG** | **Naprawione** | Usunięto ścieżkę pomijającą natywne przygotowanie nieprzekształconego PNG w [OcrWorkspace.tsx](../src/features/ocr/OcrWorkspace.tsx); każdy importowany PNG i JPEG przechodzi bezwarunkowo przez natywny Rust `ai_ocr_prepare` (i re-enkodowanie usuwające metadane w trybie lokalnym [localImage.ts](../src/features/ocr/localImage.ts)), z rozróżnieniem oryginału od przygotowanego obrazu i powiązaniem zgody z przygotowanymi bajtami. Test Rust `r13_untransformed_png_with_text_metadata_is_stripped_and_reencoded` + natywna sonda WebKitGTK ([probe.js](../tests/desktop/probe.js)) dla PNG z chunkiem `tEXt` przy `rotation: 0`. |
| **Końcowy audyt 4 dostawców i lokalny przepływ OCR Ollama** | **Gotowe do recenzji** | Dodano jawne `.retry(reqwest::retry::never())` w [http_stream.rs](../src-tauri/src/ai/http_stream.rs) dla wszystkich 4 dostawców. Zaimplementowano i podłączono natywne komendy `ai_ocr_ollama_prepare_manifest`, `ai_ocr_ollama_run`, `ai_ocr_ollama_cancel` ([ocr_commands.rs](../src-tauri/src/ai/ocr_commands.rs) → [tauri/ocr.ts](../src/platform/tauri/ocr.ts) → [OcrWorkspace.tsx](../src/features/ocr/OcrWorkspace.tsx)). Test end-to-end `local_ollama_ocr_end_to_end_pipeline_manifest_approval_draft_edit_and_tex_export` weryfikuje cały przepływ od PNG z `tEXt` po eksport `.tex` i blokadę podmiany modelu na zdalny. |

### Pierwsze rzeczywiste lokalne OCR (`qwen3-vl:8b`) i poprawki bezpieczeństwa · v10 (13 grudnia 2026 r.)

Po warunkowym zatwierdzeniu v9.2 (`d39c3d8`) do kontrolowanych lokalnych prób OCR na nieprywatnych danych oraz zgodzie właściciela na pobranie jednego modelu (`ollama pull qwen3-vl:8b`), na gałęzi `review/v10` wdrożono pozostałe poprawki bezpieczeństwa, zweryfikowano nieuprzywilejowaną izolację sieciową procesu Ollama (`bwrap --unshare-net`) oraz przeprowadzono rzeczywiste próby pełnego przepływu MathNotes OCR na syntetycznych obrazach `pl-01`–`pl-04` (budżet zewnętrznych API = **0 USD**, zero prywatnych notatek). [Wyniki OCR](OCR_EVALUATION.md) · [Wyniki prób](../reports/TEST_RESULTS.md) · [Przegląd](../reports/REVIEWER.md)

| Zakres | Stan na `review/v10` | Dowód |
|---|---|---|
| **Poprawki v10 (UTF-8, SHA-256 64-hex, `CostKind`)** | **Naprawione** | Usunięto indeksowanie bajtowe `trimmed[..5]` w `is_remote_or_cloud_model` ([ollama.rs](../src-tauri/src/ai/ollama.rs)), wymuszono dokładny 64-znakowy digest SHA-256 w `valid_digest` oraz wprowadzono migrację v8 ([0008_ai_cost_kind.sql](../src-tauri/migrations/0008_ai_cost_kind.sql)) i `CostKind::{Confirmed, Conservative}` (`confirmed_spent` / `conservative_spent` w SQLite). Testy `r12_ollama_pre_inference_verification...` i `v10_distinguishes_confirmed_costs_from_conservatively_retained_reservations`. |
| **Izolacja sieciowa Ollama (`bwrap --unshare-net`)** | **Zweryfikowana na poziomie jądra** | Skrypt [run-ollama-isolated.sh](../tools/ocr/run-ollama-isolated.sh) uruchamia `ollama serve` bez uprawnień roota w `bwrap --unshare-net` z wagami `--ro-bind`, `OLLAMA_NO_CLOUD=1` i mostkiem `socat` wyłącznie na `127.0.0.1`. `--verify-only` potwierdził `ENETUNREACH` dla IPv4/IPv6 i `EROFS` dla katalogu wag. |
| **Rzeczywiste lokalne OCR na `qwen3-vl:8b` (`pl-01`–`pl-04`)** | **Przeprowadzone na próbkach syntetycznych (nie stanowi pełnego odbioru T07/T42)** | Pełny przepływ kroków 1–10 (`prepare_image_dto` → `discover_ollama_into_state` → manifest → ręczna zgoda → inferencja → `OcrDraft` → korekta → eksport `.tex`) na AMD Radeon RX 9060 XT (Vulkan, `100% GPU`, szczyt `8,53 GiB` VRAM / `66,7 MiB` RAM). Zdiagnozowano domyślny limit `num_ctx=4096` + tryb `thinking` w `qwen3-vl:8b` i dodano `num_ctx=8192`, `format="json"`, `temperature=0.2` oraz `output_cap=6144` dla lokalnego Ollama. Wynik: `pl-01`, `pl-02`, `pl-04` **PASS** (100% wierność wzorów w tym zachowany celowy błąd autora `\frac{1}{\frac{1}{2}}=3` w `pl-04`, 3 drobne błędy końcówek/diakrytyków PL); `pl-03` bezpiecznie zatrzymany przy `status=limited` (wyczerpane `6144` tok. na `thinking` przy estymacji nieczytelnego obszaru). |

### Optymalizacja rzeczywistego OCR i użyteczności · v10.1 (13 grudnia 2026 r.)

Po warunkowym odbiorze prototypu v10 (`0670dcf`) zrealizowano na `review/v10` zadania v10.1 (budżet zewnętrznych API = **0 USD**, zero prywatnych notatek, pobrany za jawną zgodą właściciela jeden model `qwen3-vl:8b-instruct` bez usuwania `qwen3-vl:8b`). [Wyniki porównania OCR](OCR_EVALUATION.md) · [Wyniki prób](../reports/TEST_RESULTS.md) · [Przegląd](../reports/REVIEWER.md) · [Architektura](../reports/ARCHITECT.md)

| Zakres | Stan na `review/v10` | Dowód |
|---|---|---|
| **Weryfikacja rzeczywistego OCR w natywnym GUI Tauri** | **Naprawiono błąd runtime i zaliczono** | Test GUI ujawnił kolizję `http_stream::run_async` z kontekstem Tokio w `tauri::async_runtime::spawn_blocking` (błąd niewidoczny w testach Rust) oraz brak `ai_ollama_status` w ACL Tauri. Przeniesiono blokujące komendy Ollama na dedykowany wątek OS (`spawn_os_blocking`) i zaktualizowano ACL. [live_ocr_flow.py](../tests/desktop/live_ocr_flow.py) **PASS** w WebKitGTK (wykrycie HMAC → manifest → zgoda → rzeczywista inferencja `qwen3-vl:8b-instruct` → podgląd KaTeX → ręczna korekta → eksport `.tex` → anulowanie). [Zrzut ekranu](screenshots/v10_1-live-ocr-gui.png) |
| **Porównanie Thinking vs Instruct i JSON Schema** | **Zakończone (`pl-01`–`pl-06`) i wdrożone** | `qwen3-vl:8b-instruct` (`6,19 GB`, SHA-256 `70e58e37beb1...`) z pełnym **JSON Schema** i `repeat_penalty=1.15` (włączanym w [ollama.rs](../src-tauri/src/ai/ollama.rs) wyłącznie dla modeli non-thinking): **6/6** poprawnych JSON w `0,94–1,77 s`, **0** błędów polskich znaków, błąd autora `pl-04` zachowany, `illegible` oznaczony na `pl-03` (vs Thinking `3/6` w `51,6–121,7 s`). Zmierzono pełny RAM procesu `/usr/lib/ollama/llama-server` (`4,92–6,08 GiB` ładowanie, `2,19 GiB` warm). |
| **Bezpieczeństwo mostka, launcher i migracja `0008`** | **Utwardzone i zweryfikowane** | Dodano uwierzytelniony mostek HMAC [isolated-ollama-bridge.py](../tools/ocr/isolated-ollama-bridge.py) (token `0600` poza `bwrap`, blokada `Origin`/`Host`, biała lista 3 ścieżek), jednopoleceniowy [run-mathnotes-isolated.sh](../tools/ocr/run-mathnotes-isolated.sh), fail-closed walidację `MATHNOTES_OLLAMA_*` w [ocr_commands.rs](../src-tauri/src/ai/ocr_commands.rs), usprawnienia UX w [OcrWorkspace.tsx](../src/features/ocr/OcrWorkspace.tsx) (spinner, zegar, podgląd KaTeX, komunikaty błędów, przywracanie ręcznych poprawek) oraz ścisłą walidację JSON1 w [0008_ai_cost_kind.sql](../src-tauri/migrations/0008_ai_cost_kind.sql). |
| **Naprawa regresji v10.1-fix (istniejące bazy v8, wybór binarium, błędy profilu i `probe.js`)** | **Naprawione i zweryfikowane w natywnym GUI** | Przywrócono niezmienną migrację `0008_ai_cost_kind.sql` (`4d6a1abad...`) i przeniesiono reklasyfikację JSON1 do [0009_ai_cost_kind_reclassify.sql](../src-tauri/migrations/0009_ai_cost_kind_reclassify.sql) (schema v9 z kompatybilnością dla baz `0670dcf` i `4dc9697`), dodano znacznik budowy `MATHNOTES_BUILD_MARKER` + weryfikację świeżości/nie-sondy w [run-mathnotes-isolated.sh](../tools/ocr/run-mathnotes-isolated.sh), przebudowano czyste binarium release z `dist/`, dodano typowane błędy profilu (`invalidSchema`/`unsafePath`/`profileUnavailable`) i naprawiono `formatError` w [probe.js](../tests/desktop/probe.js). [v10_1_regression_flow.py](../tests/desktop/v10_1_regression_flow.py) i próba na kopii rzeczywistego profilu użytkownika **PASS**. |

### Walidacja LaTeX, zgodność OCR z KaTeX i ergonomia · v10.2 (13 grudnia 2026 r.)

Po warunkowym odbiorze `v10.1-fix` (`39ca075`) wdrożono na `review/v10` etap v10.2 (budżet API = **0 USD**, bez nowych modeli, bez prywatnych notatek, bez zmian istniejących migracji). [Wyniki OCR przed/po](OCR_EVALUATION.md) · [Wyniki prób](../reports/TEST_RESULTS.md) · [Przegląd](../reports/REVIEWER.md) · [Architektura](../reports/ARCHITECT.md)

| Zakres | Stan na `review/v10` | Dowód |
|---|---|---|
| **Walidacja LaTeX i zgodność z KaTeX** | **Wdrożone i zweryfikowane** | [latexPreview.ts](../src/features/editor/latexPreview.ts), [latexValidation.ts](../src/features/editor/latexValidation.ts) i [NotePreview.tsx](../src/features/editor/NotePreview.tsx) rozróżniają błędy składni LaTeX od poprawnego LaTeX nieobsługiwanego przez KaTeX (wiersz, kolumna, skok do błędu, podpowiedzi). `tests/editor/preview.mjs` i `tests/editor/validation.mjs` **PASS**. |
| **Prompt `ocr-pl-math-v2`, normalizacja i korpus `v0.2.0-complex`** | **Wdrożone i zmierzone przed/po** | Prompt dla tabel (`\begin{array}`), macierzy, `cases`, całek, ułamków, indeksów i PL + deterministyczna normalizacja składniowa [ocr_normalize.rs](../src-tauri/src/ai/ocr_normalize.rs) z pełnym zachowaniem surowej odpowiedzi (`rawLatex`). Na 12 złożonych próbkach (`qwen3-vl:8b-instruct`): renderowanie KaTeX **`10/12 → 12/12`** (`14/14` bloków), zachowanie błędów autora `3/3`, nieczytelność `1/1`, wierność PL `96,1% → 97,4%`. |
| **UX OCR: kadrowanie myszą, zoom/pan, „Zaawansowane”, automanifest** | **Wdrożone i zweryfikowane w GUI** | [ImageViewport.tsx](../src/features/ocr/ImageViewport.tsx) i [OcrWorkspace.tsx](../src/features/ocr/OcrWorkspace.tsx): graficzne kadrowanie myszą, zoom `50%–400%` / pan, zwijane „Zaawansowane”, automatyczne przygotowanie manifestu z natychmiastowym unieważnieniem (UI + Rust) i wyzerowaniem zgody po każdej zmianie zdjęcia/modelu/parametrów. [v10_2_gui_flow.py](../tests/desktop/v10_2_gui_flow.py) **PASS** · [zrzut ekranu](screenshots/v10_2-table-ocr-gui.png). |
| **Ustalenia recenzenta (launcher ELF + realny test `4dc9697`)** | **Zamknięte** | [run-mathnotes-isolated.sh](../tools/ocr/run-mathnotes-isolated.sh) odrzuca wszystkie pliki nie-ELF; [storage/tests.rs](../src-tauri/src/storage/tests.rs) wykonuje rzeczywisty historyczny SQL `0008` z commitu `4dc9697` przed upgrade'em `8 → 9`. Pełna regresja Rust, Firefox BiDi, desktop GUI, HMAC i Secret Service **PASS**. |
| **Benchmark rzeczywistych notatek matematycznych (17 grudnia 2026 r.)** | **Gotowe do zewnętrznej recenzji (oczekuje na niezależne transkrypcje referencyjne)** | Dodano `private_ocr_dataset/` do `.gitignore` (0 plików w Git, oryginały nietknięte), deterministyczny podział 6 `dev` / 2 `val` / 2 `final` (`final` nieużyty), bazowy pomiar `qwen3-vl:8b-instruct` (`4/6` JSON, `48,5 s`), prompt `ocr-math-transcribe-v3`, badanie 8 wariantów przygotowania zdjęć (najstabilniejszy `v6_orient_illum_denoise`: `6/6` JSON, `5/6` składnia, `10,5 s`), porównanie strategii A/B/C na `dev` i `val`, sweep `num_ctx`/`num_predict`, silnik metryk + importer referencji (`reference_pending`) oraz rozszerzenie UI (strategie A/B/C, historia i porównanie transkrypcji, oznaczanie niepewnych fragmentów, ochrona ręcznych poprawek). [Wyniki](OCR_EVALUATION.md) |

## Aktualizacja po odbiorze

Wpis zadania powinien zawierać datę, ID, stan, odnośnik do zmiany i wynik próby wraz ze środowiskiem. Przy błędzie podaj kryterium, które pozostaje niespełnione. Decyzję zmieniającą zakres zapisz równolegle w rejestrze decyzji. Decyzje O01–O04 zapisano po odbiorze P1.
