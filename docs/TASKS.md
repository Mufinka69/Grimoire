# Zadania i kryteria odbioru

Stan na 18 grudnia 2026 r. Właściciel zlecił v10.4 na review/v10.4 (baza review/v10.3.2 a3fef58). Odbiór zewnętrzny i decyzja o kolejnych etapach pozostają otwarte. [Wyniki](../reports/TEST_RESULTS.md) · [Przegląd](../reports/REVIEWER.md)

## v10.4 · Cloud OCR and portfolio documentation

| Zadanie | Odpowiedzialność | Próba odbiorowa |
|---|---|---|
| C10.4a | Backend i AI: oficjalne API, registry, obrazy, schemat, walidacja, surowe i znormalizowane wyniki | Lokalne mocki 3 API, porównanie wysyłanego obrazu z SHA manifestu, błędy i odmowy, anulowanie, limity. |
| C10.4b | Backend: współdzielona sesja OCR, keyring, zgoda, cennik i rozliczenia | Zero ruchu bez zgody i rezerwacji, brak duplikacji, błędna autoryzacja, przerwane/częściowe raporty, przekroczenie budżetu. |
| C10.4c | Frontend: selektor modeli, klucze, status i koszt w istniejącym OCR | Zmiana modelu/kadru unieważnia zgodę, błędy nie kasują szkicu, wyczerpany budżet blokuje wysyłkę. |
| C10.4d | AI: infrastruktura benchmarku | Import lokalnej historii z manualnego manifestu, kontrola zbioru dev/val/final, ocena referencji i powtarzalności na danych syntetycznych. |
| C10.4e | Koordynator i reviewer: angielski README, diagramy, AI_DEVELOPMENT, roadmapa v10.6/v10.7, raporty i regresja | Raport bez fałszywych deklaracji, niezależna recenzja wewnętrzna i przekazanie do odbioru zewnętrznego. |

Próby żywych API i płatny benchmark wymagają osobnego zatwierdzenia budżetu i danych. v10.5 pozostaje zablokowane do odbioru właściciela.

## v10.3.2 · uproszczenie biblioteki i poprawka bezpieczeństwa OCR

- L10.3.2a · kompaktowy nagłówek biblioteki: jeden rząd z napisem „Biblioteka” po lewej oraz 4 spójnymi ikonami akcji z czytelnymi podpowiedziami hover/focus (`Szukaj — Ctrl+P`, `Nowa notatka`, `Nowy folder`, `Importuj dokument`), usunięcie dużego przycisku „Nowa notatka” i stale widocznej wyszukiwarki, poprawność układu od minimalnej szerokości `176 px`.
- L10.3.2b · wyszukiwarka: domyślnie ukryta, otwierana lupą lub `Ctrl+P` bezpośrednio pod nagłówkiem, zamykana `Escape` tylko gdy brak nadrzędnego menu/okna, zachowanie pozycji przewijania i brak kolizji z edytorem.
- L10.3.2c · poprawka bezpieczeństwa OCR: potwierdzenie przed zastąpieniem niewyeksportowanego wyniku OCR (niezależnie od ręcznej edycji) przy imporcie zdjęcia i wczytywaniu próbki, zachowanie danych po anulowaniu lub błędzie importu, nienadpisywanie edytora przy ponownym OCR, ochrona przy zamykaniu okna i zachowanie anulowania aktywnej inferencji + testy regresji.
- L10.3.2d · pełne testy (Rust, `local-latex`, Clippy, TS, build, Firefox BiDi, Tauri WebKitGTK), zrzuty przed/po i rozwiniętej wyszukiwarki, aktualizacja dokumentacji oraz zatrzymanie przed v10.4. [Kolejność wersji](ROADMAP.md).

## v10.3.1 · dopracowanie ergonomii i nawigacji

- L10.3.1a · nawigacja po folderach: usunięcie strzałki „W górę”, kompaktowe klikalne breadcrumbs (`Biblioteka / …`), obsługa długich ścieżek, stabilny układ i pozycja przewijania, rozdzielenie zaznaczania folderu od rozwijania.
- L10.3.1b · panel biblioteki: stały przycisk zwijania/rozwijania w lewym górnym rogu aplikacji (`PanelLeft`) o niezmiennej pozycji bez przesuwania pozostałych elementów, zachowanie `Ctrl+B` bez kolizji z edytorem.
- L10.3.1c · okno transkrypcji OCR: widoczny przycisk `X` w prawym górnym rogu, przycisk `Anuluj`, usunięcie przycisku „Powrót”, obsługa `Escape`, ochrona niezapisanych wyników transkrypcji (nie tylko ręcznych korekt) oraz natychmiastowe anulowanie aktywnych procesów OCR przy zamknięciu i odmontowaniu.
- L10.3.1d · menu i okna kontekstowe: automatyczne zamykanie menu `Plik` i menu kontekstowych biblioteki po kliknięciu poza menu, wyborze akcji, otwarciu innego menu/dialogu, przeniesieniu fokusu do innej części aplikacji, utracie fokusu okna i naciśnięciu `Escape`.
- L10.3.1e · edytor i dokumenty: usunięcie formularza „Tytuł i folder” z edytora notatek i widoku PDF, zmiana nazwy przez bibliotekę, menu kontekstowe i `F2` (w drzewie oraz dla aktywnego dokumentu), przenoszenie przez drag and drop lub menu kontekstowe, maksymalizacja przestrzeni edytora przy zachowaniu wszystkich metadanych.
- L10.3.1f · aktualizacja roadmapy (v10.2–v16 w tym v10.3.1 i v12.1), raportów, zrzutów przed/po oraz zatrzymanie przed v10.4 na zewnętrzną recenzję ChatGPT i odbiór właściciela. [Kolejność wersji](ROADMAP.md).

## v10.3 · zakres zatwierdzony

- L10.3a · backend i frontend importera. Rozpoznać PNG, JPEG i WebP po zawartości. Sprawdzić WebP z nazwą JPG i limity.
- L10.3b · backend i porty biblioteki. Zapewnić odwracalne usuwanie i zmianę nazw folderów. Sprawdzić aktualizację profilu, cykle i zachowanie historii.
- L10.3c · frontend. Wspólne drzewo, menu, przeciąganie, skróty, wyszukiwanie i stan panelu. Sprawdzić Firefox oraz Tauri WebKitGTK na syntetycznym profilu.
- L10.3d · raporty i zewnętrzna recenzja ChatGPT. Wstrzymać v10.4 do osobnej zgody. [Kolejność wersji](ROADMAP.md).

Właściciel odebrał T01–T05 oraz T08–T13, a także T16, T17 i T20 w zakresie prób na Arch. Numery w kolumnie „Po” oznaczają bezpośrednie zależności. Każdy wiersz ma jednego właściciela wykonania, a reviewer sprawdza dowód. Jeśli test ujawni brak wykonalności zatwierdzonego rozwiązania, wynik próby trafia do rejestru decyzji. [Plan etapów](ROADMAP.md) · [Identyfikatory wymagań](REQUIREMENTS.md) · [Bieżące odbiory](PROGRESS.md)

## P1 · Fundament i próby ryzyka

| ID | Po | Właściciel | Zadanie | Dowód odbioru |
|---|---|---|---|---|
| T01 | P0 | frontend | Wydzielić punkt kompozycji i port przykładowego widoku biblioteki. | W przeglądarce z adapterem pamięciowym pojawia się przykładowa pozycja. W modułach widoku brak importów Tauri. U2 |
| T02 | T01 | backend | Podłączyć pierwszą komendę przez adapter desktopowy, ograniczyć CSP/opener i uprawnienia własnych komend. | Okno główne pobiera listę przez IPC. Niedozwolone wywołanie i zdalne aktywo są zablokowane w pakiecie. Q4 |
| T03 | T01 | frontend | Zbudować trzy panele z separatorami, szufladą i zachowaniem fokusu. | Przejść klawiaturą przez zmianę rozmiaru, ukrycie i ponowne otwarcie czatu przy 800 × 600 oraz w szerokim oknie. U1 |
| T04 | P0 | backend | Utworzyć profil danych, pierwszą migrację i dostęp Rust do SQLite. | Utworzenie pustej bazy, kontrola FK, FTS5, WAL i odmowa otwarcia nowszego schematu na tymczasowym profilu. Q2 |
| T05 | T02,T04 | backend | Dodać rejestr zadań, kanał postępu, numerację zdarzeń i anulowanie. | Przerwać sztuczne zadanie i odtworzyć stan po rozłączeniu UI. Podwójne zakończenie pozostawia jeden status końcowy. Q3 |
| T06 | P0 | backend | Zweryfikować sandbox, przypięty bundle, fonty i komplet wymaganych pakietów na Arch i referencyjnym Ubuntu. | Od czystej instalacji i pustego cache w trybie offline cały korpus LaTeX składa się z zasobów instalatora. Lista zależności, brak prób pobrania i test brakującego zasobu są udokumentowane. Próby kontrolne dostępu poza zadanie, do sieci oraz przekroczenia czasu/pamięci kończą się bezpiecznie. Brak profilu blokuje pełny skład. Q1,Q4 |
| T07 | P0 | ai-engineer | Przygotować wersjonowany zestaw syntetycznych zdjęć, stron, transkrypcji i pytań z kluczem odpowiedzi. | Druga osoba sprawdza oznaczenia, zamraża zbiory i zapisuje uzgodnione progi D12 zgodnie z protokołem OCR. N4,A3,A6 |
| T42 | T07 | ai-engineer | Wykonać ograniczoną próbę wykonalności OCR według zamrożonego protokołu, zewnętrzna część po O03. | Raport z porównaniem modeli, niepewności, błędów krytycznych, czasu i szacunków kosztu. Status niezweryfikowany przy braku możliwości wykonania. N4,D12 |

W T06 wariant lokalny Arch wymaga udowodnionej izolacji i prób technicznych z przypiętym profilem dostarczonym lokalnie przez dewelopera. Warunki odbioru wydaniowego z tabeli, w tym prawa redystrybucji i źródła, sprawdza się osobno dla każdej platformy. Nadzorca dla Ubuntu został zatwierdzony do rozwoju. Kod uprzywilejowany i instalacja czekają na osobny dowód i recenzję. [Wyniki v6](V6_REPORT.md) · [Projekt Ubuntu](LATEX_SUPERVISOR_PROPOSAL.md)

T07 i T42 mają status częściowo wykonanych i odroczonych do dostarczenia odręcznych zdjęć, adnotacji i osobnej zgody na koszt porównania. W etapie `v10.2` (17 grudnia 2026 r.) zbudowano prywatny, wykluczony z Git benchmark na 10 rzeczywistych notatkach matematycznych (podział 6 `dev` / 2 `val` / 2 `final`, pomiar bazowy `qwen3-vl:8b-instruct`, wersjonowany prompt `ocr-math-transcribe-v3`, 8 wariantów przygotowania zdjęć, eksperymentalne strategie A/B/C, sweep parametrów oraz silnik metryk i importer referencji z `private_ocr_dataset/reference/`). Pełny odbiór jakości OCR pozostaje wstrzymany do czasu dostarczenia niezależnych, zweryfikowanych przez właściciela transkrypcji referencyjnych (`reference_pending`). Warunki odbioru T32 i T35 obowiązują w całości.

## P2 · Notatki

| ID | Po | Właściciel | Zadanie | Dowód odbioru |
|---|---|---|---|---|
| T08 | T04 | backend | Dodać foldery, notatki i trwały zapis roboczy z kontrolą generacji i punkty historii O01. | Stara generacja powoduje konflikt. Restart po potwierdzeniu odzyskuje ostatnią treść bez mnożenia rewizji. Ponowienie ostatniej operacji jest idempotentne. Próba cyklu folderów jest odrzucana. N1,N3 |
| T09 | T01,T08 | frontend | Podłączyć CodeMirror, autosave, Plik → Zapisz, Ctrl+S i sygnalizację stanu szkicu do wspólnego zapisu. | Przy szybkim przejściu między notatkami i po błędzie zapisu użytkownik zachowuje ostatni wpisany tekst i widzi stan. N3 |
| T10 | T09, [lokalny korpus PL i wzorów](../tests/fixtures/ocr/t10-preview.json) | frontend | Dodać aktualizację podglądu zmienionych bloków w KaTeX. | Zestaw PL/matematyka działa bez sieci, błąd makra wskazuje konkretny blok, długi wzór podlega limitowi. N2,Q1 |
| T11 | T08,T09 | frontend | Udostępnić listę wersji, porównanie przy konflikcie i przywracanie. | Przywrócenie atomowo utrwala stan sprzed zmiany i przywróconą treść. Oba warianty konfliktu można odczytać przed wyborem. N3 |
| T12 | T08 | backend | Wprowadzić lokalny indeks tytułów i treści oraz wyszukiwanie notatek przez port biblioteki. | Po zmianie tytułu, treści i folderu wyszukiwany jest aktualna kopia robocza z poprawnym tekstem źródłowym. N1 |
| T13 | T03,T09,T12 | frontend | Podłączyć tworzenie, przenoszenie i otwieranie wyniku w bibliotece. | Po restarcie użytkownik odnajduje notatkę po polskiej frazie i otwiera ją z nowego folderu. N1 |
| T14 | T05,T06 dla wariantu platformy,T08 | backend | Podłączyć izolowany skład migawki wskazanej generacji z profilem składu i zwrócić ograniczony artefakt oraz diagnostykę. | Wynik spóźnionej kompilacji zachowuje ID wejścia, anulowanie kończy drzewo, zasoby robocze są zwalniane. N2,Q3,Q4 |
| T15 | T10,T14 | frontend | Udostępnić polecenie składu, błąd, anulowanie i minimalny lokalny widok PDF.js dla ograniczonego rozmiarem wyniku. | Edytować podczas kompilacji, przejść do błędu źródła i rozpoznać wynik starszej generacji. N2 |

T08–T13 są odebrane. Lokalny wariant Arch T06/T14/T15 oraz natywny eksport `.tex` odebrano na podstawie prób v7. Dla wydania pozostają warunki redystrybucji profilu oraz odbiór Ubuntu, zgodnie z osobnymi kryteriami platformowymi. [Raport v7](V7_REPORT.md) · [Wyniki](../reports/TEST_RESULTS.md)

## P3 · Biblioteka PDF

T16, T17 i T20 odebrano na Arch. T18, T19 i T21 odebrano na Arch. T18 korzysta ze wspólnej warstwy PDF.js, a T19 i T21 z czytnika T18. [Dowody T16/T17/T20](PDF_P3_TESTS.md) · [Próby v7](V7_REPORT.md) · [Recenzja v7](V7_REVIEW.md)

| ID | Po | Właściciel | Zadanie | Dowód odbioru |
|---|---|---|---|---|
| T16 | T04,T05 | backend | Skopiować PDF do magazynu ze skrótem i atomowo opublikować pozycję biblioteki. | Przerwać import przed i po publikacji, ponowić i sprawdzić liczbę pozycji, sumy plików oraz sprzątanie. L1,Q2 |
| T17 | T02,T16 | backend | Udostępnić odczyt binarnych zakresów po ID i zweryfikować go z PDF.js w webview. | Pierwsza strona dużego pliku bez transferu całej książki przez IPC w jednym komunikacie. Błędne zakresy i nieznany ID zwracają kontrolowany błąd. L2,Q3 |
| T18 | T03,T17 | frontend | Podłączyć import i zmianę folderu PDF. Wspólna warstwa PDF.js obsługuje wirtualizację i zapis pozycji czytnika. | Przenieść książkę do innego folderu, zmienić skalę i wrócić do właściwej strony każdej z dwóch książek po restarcie. Liczba canvas jest ograniczona przy przewijaniu. L1,L2 |
| T19 | T18 | frontend | Zapisywać i odtwarzać kotwice zaznaczeń przez port biblioteki. | Obrócić stronę, zmienić skalę i ponownie otworzyć PDF. Wielowierszowe zaznaczenie prowadzi do tych samych słów. L3 |
| T20 | T05,T12,T17 | backend | Przyjmować partie ekstrakcji z workera, wznawiać indeks od checkpointu. | Powtórzyć partię, przerwać indeksację, wznowić. Nie ma podwójnych trafień, skan dostaje stan bez warstwy tekstowej. L4 |
| T21 | T18,T20 | frontend | Podłączyć ekstrakcję PDF.js i wyniki wyszukiwania z nawigacją do strony. | Szukać w trakcie indeksacji i po jej ukończeniu, odróżnić brak tekstu od braku trafień. L4 |

## P4 · Czat i kontrola przesyłanych danych

Właściciel warunkowo zatwierdził fundament P4 (T22, T23, T25, T40), poprawki R01–R03 z v8.1 oraz poprawki R05–R09 i wyniki Secret Service (`T24`) z v9.1, zezwalając na realizację **v9.2 (`R10–R13`, końcowy audyt 4 dostawców i przygotowanie pierwszego lokalnego OCR Ollama)**. W `v9.2` wdrożono trwałą księgę rzeczywistych wydatków (`0007_ai_actual_spend.sql`, `R10`/`R11`), live weryfikację digestu i lokalności Ollama bezpośrednio przed inferencją z limitowanymi `/api/tags` i `/api/show` (`R12`), bezwarunkowe natywne przygotowanie PNG i JPEG z usuwaniem metadanych (`R13`), jawne `reqwest::retry::never()` oraz pełny lokalny przepływ OCR Ollama (zdjęcie → przygotowanie → wybór zweryfikowanego modelu → manifest → ręczna zgoda → inferencja → `OcrDraft` → korekta → eksport `.tex`), zweryfikowany na kontrolowanym serwerze testowym, w natywnym WebKitGTK i w Firefoksie BiDi przy zerowym budżecie wywołań API (0 USD). T26, T29, T31, T36 i T37 pozostają na dalszy etap. [Stan przekazania](../NEXT_TASK.md) · [Fundament i adaptery P4](P4_FOUNDATION.md) · [Prototyp OCR](OCR_LOCAL_PROTOTYPE.md)

| ID | Po | Właściciel | Zadanie | Dowód odbioru |
|---|---|---|---|---|
| T22 | T05,T07 | ai-engineer | Zaimplementować kontrakt możliwości modeli, estymacji, zdarzeń i deterministycznego dostawcy. | Testy strumienia obejmują anulowanie, brak możliwości wizyjnych, limit, odmowę i awarię po pierwszej delcie. A1,A4 |
| T23 | T08,T19,T22 | ai-engineer | Zbudować selektor wersji źródeł, budżet i niezmienny manifest z prześledzonym pochodzeniem historii. | Dwie notatki i PDF zawierają podobny tekst. Do manifestu trafiają tylko wskazane wersje, test odpięcia usuwa też zależne tury z kolejnej wysyłki. A2,D09 |
| T24 | T02,T22 | backend | Dodać zapis, wymianę i usuwanie klucza przez systemowy magazyn. | Znacznik testowy nie pojawia się w SQLite, logach, odpowiedzi IPC ani kopii. Zablokowany magazyn blokuje wywołanie. Q5 |
| T25 | T22,T23 | backend | Zapisać próbę, zużycie, historię z cytowaniami i jednorazową autoryzację wysyłki. | Powtórzone kliknięcie nie inicjuje drugiego wywołania. Po utracie procesu odpowiedź częściowa jest oznaczona, bez automatycznego naliczenia kolejnej opłaty. A2,A4 |
| T26 | T03,T40,T37 | frontend | Zbudować panel wyboru kontekstu i modelu, podgląd manifestu, oba tryby zgody, akcję cofnięcia i strumień rozmowy. Odróżnić szacunek kosztu od raportowanego użycia. | Zmienić odbiorcę, zobaczyć nową wycenę, anulować przed wysyłką. Przy cofnięciu zgody przed wysyłką licznik żądań pozostaje zerowy. Powrót do ręcznego trybu wymaga zatwierdzenia. A1,A2,A7 |
| T27 | T22,T24,T25 | ai-engineer | Dodać adapter OpenAI i mapowanie błędów, zużycia oraz możliwości wejścia obrazowego. | Syntetyczne odpowiedzi i kontrolowany test integracji potwierdzają ten sam kontrakt co T22. Brak ukrytego ponowienia po błędzie. A1,Q5 |
| T28 | T22,T24,T25 | ai-engineer | Dodać adapter Anthropic oraz sprawdzić zmianę modelu w tej samej rozmowie. | Ten sam zestaw prób co T27. Historia jest lokalna, a podgląd pokazuje nowego odbiorcę i dokładną historię wysyłki. A1,A2 |
| T29 | T19,T25,T26 | frontend | Renderować Markdown z matematyką i rozróżnić cytowane tezy oraz objaśnienia. | Prawidłowy odsyłacz otwiera stronę lub rewizję. Zmyślone źródło otrzymuje oznaczenie, surowy HTML i zdalny obraz są zablokowane. A3,Q4 |
| T30 | T18,T26 | frontend | Dodać wybór kadru lub strony PDF i podgląd rzeczywistych pikseli po przygotowaniu. | Na skanie bez tekstu porównać bajty obrazu w adapterze testowym ze skrótem zaakceptowanego załącznika. Model tekstowy zatrzymuje próbę przed wysyłką. A5 |
| T31 | T11,T25,T29 | frontend | Wstawić odpowiedź do notatki po podglądzie konwersji Markdown/LaTeX. | Użyć notatki ze zmianami od ostatniego punktu historii. Po wstawieniu zachować stan sprzed zmiany oraz jeden punkt wyniku z odsyłaczem i wzorem. Ponowienie tej samej operacji nie dodaje punktu. A4 |
| T40 | T25 | backend | Walidować zgodę rozmowy i budżet przed wysyłką, obsłużyć cofnięcie, tryb ręczny i zapis dowodu autoryzacji. | Zmiana modelu lub wersji źródła, historia spoza zakresu, zamknięta zgoda, wyścig cofnięcia i równoległa rezerwacja są testowane na deterministycznym adapterze. A2,A7 |
| T36 | T07,T20 | ai-engineer | Zbudować podstawowy wersjonowany podział i dobór FTS5/BM25 po wersjach wybranych źródeł. | Deduplikacja i kotwice działają na PDF i wersji notatki. Aktualizacja indeksu respektuje wersję ekstraktora. A6 |
| T37 | T23,T36 | ai-engineer | Podłączyć pobieranie fragmentów przed budową manifestu, zmierzyć bazę P4. | Na stałym zbiorze podać trafność stron w top 5, poprawność cytowań, jednostki użycia i limity. Przy niepełnym indeksie jest dostępny ręczny wybór. Warunek wydania stanowią progi z T07 i zero trafień spoza wybranego zbioru. A2,A3,A6 |

## P5 · OCR i odbiór pierwszego wydania

Zatwierdzono wcześniejszy lokalny prototyp oraz **decyzję `O05`** (wcześniejsza realizacja ścieżki OCR niezależnie od ukończenia całego RAG `T36`/`T37` i pełnego czatu `T26`/`T29`/`T31`). W `v9.2` wszystkie cztery rodziny dostawców (`T27` OpenAI, `T28` Anthropic, `T38a` Gemini, `T38b` lokalny Ollama) przeszły końcowy audyt, zamknięto poprawki `R10–R13`, powtórzono z sukcesem oba etapy testu Secret Service (`T24`), podłączono kompletną ścieżkę lokalnego OCR Ollama (zdjęcie → natywne przygotowanie PNG/JPEG → wykrycie zweryfikowanego modelu → manifest → ręczna zgoda → inferencja → `OcrDraft` → korekta → eksport `.tex`) oraz przygotowano instrukcję uruchomienia i propozycję izolacji sieciowej procesu Ollama ([OCR_EVALUATION.md](OCR_EVALUATION.md)) dla AMD Radeon 16 GB VRAM / 32 GB RAM (sprawdzono read-only: 0 zainstalowanych modeli lokalnych, brak pobranych wag). Odbiór rzeczywistej jakości OCR, pobranie wag lokalnych, wdrożenie produkcyjnego `T32`/`T33` i wybór domyślnego modelu nadal wymagają zewnętrznej recenzji `v9.2`, zamrożenia 24 odręcznych próbek `T07` i osobnej zgody właściciela na `O03` / pobranie wag Ollama. [Rejestr decyzji](DECISIONS.md)

| ID | Po | Właściciel | Zadanie | Dowód odbioru |
|---|---|---|---|---|
| T32 | T42,T27,T28,T30 + decyzja O03 | ai-engineer | Dodać transkrypcję zdjęcia do szkicu z polami niepewności. | Ocenić litery PL, piętrowe wzory, błędy autora i miejsca nieczytelne na oznaczonym korpusie. Porównać wyniki z progami T07 i zapisać wersję modelu. N4 |
| T33 | T09,T32 | frontend | Zestawić zdjęcie ze szkicem, umożliwić korektę, odrzucenie i zatwierdzenie. | Odrzucenie pozostawia notatkę bez zmian. Po zatwierdzeniu do notatki z niezarchiwizowanymi zmianami są dostępne stan sprzed wstawienia i jeden punkt wyniku. Powtórzenie nie dodaje punktu. N4 |
| T34 | T16,T25,T32 | backend | Domknąć retencję, usuwanie źródeł, kopię i odtworzenie profilu. | Odtworzyć poprzedni schemat i bibliotekę po migracji, sprawdzić skróty, FK, zaznaczenia i historyczne cytaty. Uszkodzona kopia nie zastępuje aktywnego profilu. Q2 |
| T35 | T13,T15,T21,T28,T29,T30,T31,T33,T34,T37 | reviewer | Odebrać pakiet desktopowy, korpus i budżety wydania na referencyjnym systemie. | Protokół obejmuje instalację offline, izolację OS, odzyskanie po awarii, klawiaturę, test dostawców i pomiary responsywności. Wyniki OCR muszą przejść próg T07. Odchylenia wymagają decyzji właściciela. Q1–Q5 |

## P6 i P7 · Rozwój RAG i rozszerzenia

| ID | Po | Właściciel | Zadanie | Dowód odbioru |
|---|---|---|---|---|
| T41 | T37 | ai-engineer | Porównać zmiany podziału, rankingu i trafności parafraz z bazą P4. | Wyniki na tym samym zbiorze, czas, pamięć, koszt i zero źródeł spoza wyboru. Po wykazaniu potrzeby przedstawić warunki próby z embeddingami. A6 |
| T38 | T35 + decyzja P7 | ai-engineer | Sprawdzić wybranego kolejnego dostawcę, Gemini lub model lokalny, za istniejącym portem. | Wspólny test kontraktu dla wybranego adaptera i raport obsługiwanych modalności. Dla lokalnego modelu pomiar pamięci i brak egressu. Osobna decyzja o dystrybucji. A1,A6 |
| T39 | T35 + decyzja P7 | frontend | Zweryfikować pionowy przepływ na wybranym trwałym adapterze WWW. | Edycja, zapis, ponowne otwarcie w przeglądarce i czytelna dostępność funkcji platformowych. Wybór miejsca przechowywania kluczy podlega odrębnemu odbiorowi. U2,Q2,Q5 |

Po T41 można zaproponować jeden ograniczony eksperyment z embeddingami. Warunkiem jest wskazanie błędnych odpowiedzi bazowego FTS, oczekiwanego przyrostu trafności i budżetu. Wydanie Windows w P7 wymaga natywnej weryfikacji T06, T24 i T35 oraz atomowego zapisu plików. Własne profile LaTeX w P7 wymagają osobnego zakresu, kontraktu izolacji i prób składania offline. W P7 zadanie T39 stanowi pionową weryfikację przeglądarkową (prototyp); pełna produkcyjna aplikacja WWW (P9), opcjonalny backend z kontami i synchronizacją (P8) oraz natywne aplikacje mobilne Android/iOS z aparatem i wielostronicowym OCR (P10) stanowią osobne przyszłe etapy wymagające decyzji `O06`. [Plan etapów](ROADMAP.md) · [Analiza wieloplatformowa](CROSS_PLATFORM_ANALYSIS.md)
