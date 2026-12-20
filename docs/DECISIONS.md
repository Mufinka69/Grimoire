# Rejestr decyzji

**9 grudnia 2026 r.** Właściciel odebrał T01–T05 i zezwolił na P2 zgodnie z zależnościami. P3 wymaga nowej decyzji.

## Podstawa projektu

Wymagania wejściowe obejmują desktop w Tauri 2 i React, lokalną pracę bez sieci, SQLite, edytor z podglądem, bibliotekę PDF, wierną transkrypcję i czat ze źródłami. Obowiązują izolacja kompilatora, ochrona kluczy, jawność przesyłanych danych i niezależność UI od Tauri. Poniższe rozstrzygnięcia określają sposób realizacji i granice pierwszego wydania. [Wymagania i próby odbiorowe](REQUIREMENTS.md)

| ID | Uzgodniony kierunek | Wariant lub konsekwencja wyboru |
|---|---|---|
| D01 | Arch Linux x86_64 jest głównym środowiskiem deweloperskim. Ubuntu 24.04 LTS pozostaje platformą referencyjną pakietu Linux. Pierwsze wydanie obejmuje notatki, pełny skład, PDF, czat z ręcznym i podstawowym automatycznym kontekstem oraz OCR. | Windows jest planowanym kierunkiem. Natywne magazyny sekretów, plików i uruchamianie kompilatora są za portami. Odbiór Windows obejmie natywny pakiet, izolację i odzyskiwanie danych. |
| D02 | Jeden crate aplikacyjny Rust, jedno okno React i moduły domenowe. Tauri tylko na brzegu, porty po ID, adapter pamięciowy do odbioru UI w przeglądarce. Odroczyć konta, chmurę, synchronizację i produkcyjne WWW. | Późniejszy lokalny magazyn przeglądarkowy wymaga polityki trwałości i kopii. Serwerowy wariant wymaga uwierzytelniania, modelu dostępu do plików i oddzielnej ochrony sekretów. |
| D03 | SQLite przez rusqlite z FTS5, WAL i jednym writerem. Niezmienne oryginały w prywatnym katalogu według SHA-256. Import kopiuje plik. Foldery są logiczne. | Import zajmuje miejsce również wtedy, gdy użytkownik zachowuje oryginał. Biblioteka działa po przeniesieniu pierwotnego pliku. Odwołania do zewnętrznych ścieżek wymagałyby naprawy utraconych powiązań. |
| D04 | Trwały autosave aktualizuje bieżący stan, a historia utrwala odrębne punkty kontrolne. Obowiązuje kontrola wersji zapisu, zachowanie cytowanych rewizji, kopia DB i obiektów przed migracją oraz odtworzenie do nowego profilu. | Proponowane progi i reguły grupowania opisuje O01. SQLite, obrazy i kopie są jawne dla właściciela konta systemowego. Dodatkowe szyfrowanie wymaga osobnego modelu odzyskiwania. |
| D05 | Ciało LaTeX UTF-8 z wersją lokalnego szablonu PL. CodeMirror 6 i KaTeX dla edycji i częściowego podglądu, Tectonic na żądanie z przypiętych zasobów. Skład przyjmuje migawkę treści i wersjonowany profil. | Własne preambuły, makra i szablony są przyszłym rozszerzeniem profilu. Zakres MVP obejmuje profile dostarczone z aplikacją. Przyszłe profile nadal podlegają izolacji i polityce zasobów offline. |
| D06 | Izolacja Linux z bubblewrap, lokalnym bundlem, katalogiem roboczym i twardymi limitami drzewa procesów. P1 sprawdza pakiety i fonty potrzebne do pełnego składu od pierwszego uruchomienia bez sieci. | Wynik zależy od user namespaces, limitów OS, licencji i kompletności bundla. Brak izolacji lub wymaganych plików blokuje skład. Startowe limity prób to 30 s, 512 MiB pamięci, 64 MiB przestrzeni roboczej. |
| D07 | Jeden silnik PDF.js do odczytu i ekstrakcji, lokalne zasoby, odczyt binarnymi zakresami, zaznaczenia w przestrzeni strony PDF. Słaby wynik ekstrakcji pozwala wybrać kadr do AI. | Indeksowanie trwa, gdy działa proces aplikacji z workerem. Przerwanie zapisuje postęp. Kolejny parser natywny rozważamy po wykazaniu braku jakości lub problemu wydajności. |
| D08 | OpenAI i Anthropic z kluczami użytkownika oraz dostawca deterministyczny do testów. Wspólny port przewiduje Gemini i modele lokalne jako kolejne adaptery. W P1 zaplanowano ograniczoną próbę OCR, w P5 integrację produkcyjną po ocenie jakości. | Dobór kandydatów i uprawniony koszt przyszłej próby określa O03. Dostępność modeli zależy od konta. Edycja i ręczna transkrypcja działają lokalnie. |
| D09 | Domyślna ręczna zgoda na zapytanie. Opcjonalna, odwoływalna zgoda dla rozmowy wiąże odbiorcę, model, zbiory wersji źródeł i budżet. Rozszerzenie wymaga nowej zgody. Każda próba ma manifest. Domyślne pułapy czatu to 8 tys. tokenów wejścia i 2 tys. wyjścia, obniżane w razie potrzeby. Koszty wyświetlamy jako szacunki. | Budżet steruje dopuszczeniem lokalnym i nie gwarantuje faktury. Gdy przy limicie brakuje konserwatywnej kalkulacji, wysyłka jest blokowana. Szczegóły domyślnego zakresu i czasu określa O02. |
| D10 | Lokalne historie rozmów obejmują użycie i migawki przekazanego materiału, w tym rzeczywiste kadry. Użytkownik może usunąć rozmowę i jej migawki. Usuwając źródło, wybiera zachowanie dowodu cytowania lub usunięcie powiązanej historii. Kopie mają osobny cykl życia. | Zapis dokładnego zakresu ułatwia weryfikację, ale utrwala wrażliwe fragmenty. Wariant krótkiej retencji pogarsza odtwarzalność cytowań. Dostawca sam określa retencję odebranych danych, którą UI opisze odnośnikiem przy wyborze usługi. |
| D11 | P4 dostarcza ręczny wybór oraz lokalne FTS5/BM25 po wybranych źródłach w ramach wspólnego manifestu. P6 mierzy i optymalizuje zaawansowany RAG, a porównanie uzasadnia ewentualne embeddingi. | Wyszukiwanie słownikowe może gubić parafrazy i równoważne zapisy wzorów. Transfer danych dla zewnętrznych embeddingów wymaga osobnej decyzji oraz zgody użytkownika. |
| D12 | Lokalne testy kontraktów i odbiór pakietu offline. W P1 próba OCR z wersjonowanym korpusem i zerem samowolnych poprawek na próbkach krytycznych. Dla bazowego RAG proponowane minimum to właściwa strona w top 5 dla 80% pytań mających odpowiedź oraz zero źródeł spoza wyboru. | Pozostałe progi OCR i porównania jakości zamrażamy przed próbą. Cele wydajności i zakres pakietu wymagają pomiaru na sprzęcie referencyjnym. |

## Wnioski przedstawione właścicielowi (P1)

| ID | Propozycja | Moment rozstrzygnięcia |
|---|---|---|
| O01 | Autosave po 750 ms bezczynności i najpóźniej co 5 s ciągłej edycji. Punkt historii co 10 min pracy ze zmianami oraz na zdarzenia opisane w architekturze. Bez automatycznego usuwania historii w MVP. | Przed T08. |
| O02 | Zgoda rozmowy trwa w bieżącym uruchomieniu aplikacji, z ustalonym przez użytkownika limitem na turę i łącznym dla zgody. Pojedyncze obrazy i użycie OCR wymagają ręcznej zgody. | Przed T40. |
| O03 | Przed próbą OCR zatwierdzić kandydatów, uprawnienie do wysyłki syntetycznych zdjęć i maksymalny koszt. Przed próbą uzgodnić także mierzalne progi OCR zamrażane w T07. Do czasu zgody można przygotować korpus, procedurę i zestawić istniejące wyniki dostępne bez transferu oraz wydatku. | Zakres i budżet przed zewnętrzną częścią T42. T32 po udokumentowanym wyborze produkcyjnym. Gdy próba jest niezweryfikowana albo kandydat nie spełnia progów, właściciel rozstrzyga o dodatkowej próbie lub zmianie zakresu przed rozpoczęciem T32. |
| O04 | Potwierdzić listę dystrybuowanych pakietów/fontów i format pakietu Linux na podstawie T06. Przyszłe wydania na Windows i WWW oraz wdrożenie Gemini, lokalnego modelu, własnych profili LaTeX lub embeddingów otrzymają własny zakres i kryteria. | Pakiet Linux po T06. Pozostałe rozszerzenia przed włączeniem ich do realizacji. |

| Data | ID | Rozstrzygnięcie | Zakres dopuszczonych prac |
|---|---|---|---|
| 2026-12-08 | D01–D12 | Zatwierdzone z korektami opisanymi w rejestrze | P0 · dokumentacja i weryfikacja konfiguracji ról |
| 2026-12-09 | P0 → P1 | Zatwierdzenie dokumentacji po drugiej recenzji i rozpoczęcie P1 | T01–T07 oraz lokalna część T42. Budżet wywołań AI i transferu zdjęć wynosi zero. Zmiana zatwierdzonej architektury oraz wejście w P2 wymagają osobnej zgody. |

## Propozycje po próbach P1

| ID | Propozycja do zatwierdzenia | Podstawa i brakujący dowód |
|---|---|---|
| O01 | Przyjąć podane wyżej 750 ms, 5 s i 10 min jako wartości początkowe. Zachować generacje zapisu i brak automatycznego usuwania historii w MVP. | T04 potwierdza transakcje, trwałość profilu i odmowę nowszego schematu. Pomiar płynności autosave i zachowanie ostatniego bufora przy błędzie zapisu należą do T08–T09. |
| O02 | Przyjąć zgodę wyłącznie w bieżącym uruchomieniu, limity na turę i łącznie oraz ręczne potwierdzenie każdego kadru i OCR. Zmiana modelu lub wybranego zbioru wymaga ponownego potwierdzenia zgodnie z D09. | T02 i T05 sprawdzają wąskie IPC oraz przerwanie pracy lokalnej. Wyścig cofnięcia zgody z rezerwacją kosztu pozostaje próbą T40. |
| O03 | Po zatwierdzeniu progów i zamrożeniu odręcznego zbioru porównać GPT-6.1 Terra i Claude Sonnet 5.5. Proponowane maksimum to 56 wywołań i 2 USD. Szacunek dla przyjętych pul tokenów wynosi 1,176 USD. Progi obejmują ≥15/16 poprawnych odpowiedzi, CER ≤5%, ≥90% wiernych wzorów, zero samowolnych poprawek i ≥80% precyzji i czułości nieczytelnych obszarów. | Lokalna próba punktacji przeszła na stylizowanych kontrolach. Dostępność modeli na koncie, jakość na odręcznych zdjęciach, czas i koszty rzeczywistych żądań pozostają do sprawdzenia. [Pełna propozycja i cenniki](OCR_EVALUATION.md#o03--propozycja-zakresu-dostawców-i-budżetu) |
| O04 | Przyjąć 280 plików bundla v33 z Tectonic 0.17.0 jako kandydata do próby odbiorowej. Sprawdzić `.deb` zbudowany na Ubuntu 24.04 LTS jako pierwszy format wydania. | Wypakowany pakiet próbny zadziałał offline na Arch. Do rozstrzygnięcia pozostają próba instalacyjna Ubuntu, audyt licencji i instrukcja dostarczenia profilu izolacji. [Wyniki T06](LATEX_P1.md) |


## Decyzje właściciela po odbiorze P1

| ID | Decyzja | Skutek |
|---|---|---|
| O01 | Zapis po 750 ms bezczynności i najpóźniej co 5 s ciągłej edycji. Punkt historii co 10 min pracy ze zmianami. Plik → Zapisz i Ctrl+S wymuszają trwały zapis. | Jeden mechanizm trwałości dla obu trybów, kontrola generacji i pomijanie duplikatów historii. |
| O02 | Zatwierdzono D09, zgodę na rozmowę w bieżącym uruchomieniu, limity, cofnięcie i ręczną zgodę na każdy obraz i OCR. | Obowiązuje w zadaniach AI po P2. |
| O03 | Zatwierdzono proponowane progi wyjściowe. Rzeczywista ocena odroczona do zebrania pisma i osobnej zgody budżetowej. | Budżet bieżącej pracy wynosi zero. T07 i T42 pozostają otwarte. Produkcyjny OCR wymaga pełnego odbioru D12 i decyzji o modelu. |
| O04 | Tectonic 0.17.0, 280 zasobów i format .deb przyjęto jako kandydatów. | Dopuszczenie profilu wymaga sprawdzenia instalacji i izolacji na Ubuntu 24.04 oraz warunków redystrybucji. T14 wymaga T06, a T15 wymaga T14. |
| P2 | Zatwierdzono T08–T15 w zakresie spełnionych zależności technicznych i bezpieczeństwa. | Do T10 wystarcza wersjonowany lokalny korpus matematyczny. Rozpoczęcie P3 wymaga polecenia właściciela. |


## Odbiór edytora i dalsza kolejność P2

**10 grudnia 2026 r.** Właściciel odebrał T08–T13 na podstawie raportów testów i niezależnej recenzji. Zlecił domknięcie T06 na Arch oraz Ubuntu 24.04 LTS. Profil izolacji ma zachować domyślne zabezpieczenia systemu, a aplikacja i skład działają z uprawnieniami zwykłego użytkownika. Odbiór obejmuje również odpowiadające źródła, licencje i noty dystrybucyjne silnika oraz 280 zasobów. Dopiero po odbiorze T06 można wykonać T14, a po T14 można wykonać T15. Zmiana zakresu O04 wymaga osobnego zatwierdzenia. [Testy edytora](P2_TESTS.md) · [Niezależna recenzja](P2_REVIEW.md)

## Decyzje właściciela po raporcie v5

| ID | Decyzja | Skutek |
|---|---|---|
| O04 | Domyślny profil obejmuje polski i angielski oraz wymagane pakiety matematyczne, z możliwością rozszerzenia w przyszłości. Własna odtwarzalna budowa Tectonic 0.17.0 z przypiętych źródeł jest dopuszczona, gdy pochodzenie składników oficjalnego binarium pozostaje niewystarczająco udokumentowane. | Kryteria izolacji i redystrybucji obowiązują na obu systemach. Kandydat PL+EN ma 104 pliki. Dwie zgodne budowy na Arch są dowodem technicznym. [Profil](LATEX_PL_EN.md) · [Budowa](TECTONIC_ARCH_BUILD.md) |
| T06a | Zmianę granicy zaufania należy przedstawić wraz z niezależną recenzją przed wdrożeniem. | Projekt nadzorcy z gniazdem systemowym przedstawiono do decyzji właściciela. Próby referencyjne na Ubuntu zależą od zatwierdzenia i wykonania bezpiecznego rozwiązania. [Projekt](LATEX_SUPERVISOR_PROPOSAL.md) · [Recenzja](V6_REVIEW.md) |
| P2/P3 | Właściciel potwierdził wyniki regresji T01–T05 i T08–T13. T06 i P2 pozostają otwarte. Dopuszczono T16, T17 i T20 oraz T18, T19 i T21 po spełnieniu zależności. | Wyniki T16/T17/T20 przekazano do odbioru. T14 wymaga T06, T15 wymaga T14, a T18 wymaga T15. Budżet AI i zewnętrznego OCR pozostaje zerowy. P4 wymaga osobnej zgody. [Raport v6](V6_REPORT.md) |

## Decyzje właściciela po raporcie v6

| Zakres | Decyzja | Skutek |
|---|---|---|
| O04 i T06 | Arch jest platformą główną, a Ubuntu 24.04 referencyjną. Odbiory składu są rozdzielone według platformy i wariantu. | Po próbach bezpieczeństwa i technicznych wariant lokalny Arch może przejść do T14/T15. Wydanie dla każdej platformy wymaga własnego dowodu izolacji, instalacji, offline, licencji i źródeł. |
| T06a · Ubuntu | Rozwój projektowanego nadzorcy został zatwierdzony. | Dopuszczenie kodu uprzywilejowanego, nowej granicy zaufania i instalacji wymaga niezależnej recenzji i pełnych prób. [Projekt](LATEX_SUPERVISOR_PROPOSAL.md) |
| P3 | Właściciel odebrał T16, T17 i T20 w zakresie przedstawionych wyników na Arch. T18 korzysta ze wspólnej warstwy PDF.js rozwijanej niezależnie od T15. | T18 odblokowuje T19 i T21. Próby produkcyjnego czytnika pozostają oddzielne od próby technicznej v6. |
| Eksport i OCR | Wcześniejszy ręczny eksport samodzielnych plików `.tex` oraz lokalny prototyp pracy na zdjęciu z deterministycznym adapterem. | Ręczny i zapisany tekst użytkownika pozostają niezależne od dostawców. Budżet wynosi zero. Wymagania wierności OCR, zgody na zdjęcia i odbioru wydania obowiązują przed wdrożeniem produkcyjnym. |
| Windows i P4 | Operacje specyficzne dla systemu są wydzielone i objęte przeglądem przenośności. | Wydanie Windows ma osobne próby. Pełna integracja P4 wymaga osobnej zgody. |

## Przekazanie v7 do recenzji na GitHubie

Właściciel wstrzymał rozpoczynanie nowych zadań. Repozytorium GitHub jest głównym źródłem dla recenzenta, a główną gałęzią pozostaje `master`. Zmiany oczekujące na odbiór są publikowane na gałęzi roboczej `review/v7`. Po większym zadaniu przekazanie obejmuje dokumentację, aktualny `NEXT_TASK.md`, commit, push i kontrolę zdalnego SHA. Dotychczasowe raporty szczegółowe pozostają w repozytorium. Obowiązuje zakaz tworzenia kolejnych archiwów recenzyjnych i force push. [Zasady repozytorium](../AGENTS.md) · [Stan przekazania](../NEXT_TASK.md)

## Odbiór v7 i rozpoczęcie P4

Właściciel zatwierdził commit `492a869f1e338705c9324a9a3214ed8856cb1c71` w zakresie T18, T19, T21 i eksportu `.tex` na Arch oraz T06, T14 i T15 wyłącznie w zweryfikowanym lokalnym wariancie deweloperskim Arch. Odbiór OCR obejmuje lokalny prototyp. Jakość rzeczywistego rozpoznawania, publiczna dystrybucja kompilatora, Ubuntu i Windows pozostają otwarte. Właściciel zatwierdził rozpoczęcie P4 w ramach v8 z zerowym budżetem rzeczywistych wywołań API. [Dowody v7](V7_REPORT.md) · [Zakres v8](../NEXT_TASK.md)

## Propozycje po v8.1 · priorytet OCR i przyszła wieloplatformowość

Poniższe punkty stanowią propozycje i rejestrację zależności wprowadzonych w v8.1; **wymagają decyzji właściciela** i nie rozszerzają bieżącego zakresu implementacji v8.

| ID | Propozycja lub uzasadnienie | Konsekwencje i warunek zatwierdzenia |
|---|---|---|
| Zależności v8.1 (R01–R02) | Użycie `png = "0.18"` (już obecna w `Cargo.lock` jako `0.18.1`, MIT/Apache-2.0, 0 nowych zależności przechodnich) oraz dodanie `zune-jpeg = "0.5"` (`0.5.15` + `zune-core 0.5.4`, MIT/Apache-2.0/Zlib, tryb `DecoderOptions::new_safe()` bez `unsafe` SIMD, w pełni przenośny Rust). | Zastępuje powierzchowną kontrolę nagłówków pełnym, ograniczonym pamięciowo (64 MiB, 8192 px, 16 Mpx, 64 skany) dekodowaniem PNG (CRC-32 + IDAT) i JPEG (baseline + progressive) oraz przekodowaniem do czystego PNG bez metadanych (`Image::prepare_from_untrusted`). |
| O05 (Propozycja · Priorytet OCR) | Umożliwić wcześniejsze uruchomienie rzeczywistego OCR na równoległej ścieżce po odbiorze fundamentu P4 (`T22–T25, T40`), bez uzależniania startu prac nad OCR od ukończenia całego RAG (`T36`, `T37`) i pełnego asystenta czatowego (`T26`, `T29`, `T31`). | Po odbiorze v8 ścieżka OCR wymaga: (1) adapterów wizyjnych wybranych dostawców (`T27` OpenAI, `T28` Anthropic oraz opcjonalnie wcześniejszego wariantu `T38` dla Gemini i lokalnego modelu wizyjnego za wspólnym portem `Provider`), (2) przygotowania kadru i podglądu pikseli (`T30`) z `Image::prepare_from_untrusted`, (3) dostarczenia korpusu odręcznego i wykonania oceny jakości `T07`/`T42` po osobnej zgodzie budżetowej `O03`, (4) wdrożenia `T32`/`T33` dopiero po potwierdzeniu progów `D12` i wyborze modelu przez właściciela. Zachowuje w 100% ręczną zgodę `O02`, zachowanie błędów autora i brak wydatków bez zgody. |
| O06 (Przyszłe decyzje · Wieloplatformowość P8–P10) | Zarejestrować warianty architektoniczne przyszłych etapów P8 (opcjonalny backend, konta, synchronizacja offline-first bez kopiowania pliku SQLite), P9 (produkcyjne WWW) oraz P10 (Android i iOS z aparatem i wielostronicowym OCR) bez przedwczesnego wyboru technologii. | Lokalne działanie offline bez konta pozostaje domyślne; synchronizacja opcjonalna; klucze API nigdy nie są synchronizowane jako zwykłe dane. Warianty synchronizacji (DAG rewizji vs CRDT), prywatności backendu (standardowe szyfrowanie vs E2EE), sekretów (Keystore/Keychain `ThisDeviceOnly`/WWW) i kompilacji LaTeX (serwerowa izolowana vs WASM) opisuje [analiza wieloplatformowa](CROSS_PLATFORM_ANALYSIS.md). Realizacja P8–P10 wymaga osobnych zgód po pierwszym wydaniu desktop. |

## Warunkowy odbiór v8.1 i zgoda na v9 (wariant A)

**12 grudnia 2026 r.** Na podstawie zewnętrznej recenzji commitu `e82b4f36996bfc79d13c122c67eb08b62715fb54` (`review/v8`) właściciel zatwierdził:

| Zakres | Decyzja | Skutek |
|---|---|---|
| Fundament P4 i poprawki R01–R03 | Zatwierdzono warunkowo w zakresie przedstawionych dowodów (bez łączenia `review/v8` z `master`). | Prace nad v9 toczą się na nowej gałęzi `review/v9` utworzonej z `review/v8`, z zachowaniem wszystkich gałęzi zabezpieczających. |
| R04 i T24 | R04 pozostaje otwarte do wykonania pełnego testu na jednorazowym demonie Secret Service. | Nie wolno deklarować pełnego odbioru T24 ani uruchamiać rzeczywistych płatnych wywołań API przed zaliczeniem R04 i osobną zgodą właściciela. |
| O05 · Priorytet OCR | Zatwierdzono wcześniejszą realizację ścieżki OCR niezależnie od ukończenia całego RAG i asystenta AI. | W v9 (wariant A) powstają adaptery OpenAI (`T27`) i Anthropic (`T28`) za portem `Provider`, przygotowanie OCR (`T30` z orientacją EXIF, obrotem, kadrowaniem i podglądem) oraz przygotowanie ewaluacji `T07`/`T42` z propozycją budżetu `O03` — przy zerowym budżecie rzeczywistych zapytań API. |
| O06 · Kierunek P8–P10 | Zatwierdzono P8–P10 jako przyszły kierunek rozwoju produktu. | Bez rozpoczynania implementacji P8–P10. Zachować lokalny tryb pracy bez konta i sieci oraz otwartość kontraktu OCR na przyszłe wielostronicowe skany. |

## 2026-12-17 · v10.3

Właściciel zamknął eksperyment v10.2 ze względu na niewystarczającą dokładność lokalnego OCR i zatwierdził przebudowę biblioteki oraz import WebP. Zachowujemy eksperyment i wyniki, wstrzymujemy strojenie. Obowiązuje [kolejność wersji](ROADMAP.md), zero wydatków na API i brak pobierania modeli. Po v10.3 wymagana zewnętrzna recenzja ChatGPT. Przejście do v10.4 wymaga osobnej zgody.


## Zlecenie v10.4 · 18 grudnia 2026

Właściciel zlecił implementację chmurowego OCR na bazie review/v10.3.2 oraz dokumentację portfolio i rozszerzenie roadmapy o v10.6/v10.7. Budżet rzeczywistych żądań tej sesji to 0 USD, bez wysyłania prywatnych notatek. Dopuszczone są mocki lokalne i odczyt publicznej dokumentacji. Wysyłka w aplikacji pozostaje ręcznie zatwierdzana, z kluczem API i dodatnimi limitami uruchomienia. Niezależna recenzja ChatGPT i odbiór właściciela pozostają warunkami scalania i dalszych prac. [Warunki prób](CLOUD_OCR.md) · [Roadmapa](ROADMAP.md).

## Zlecenie v10.4.1 · 19 grudnia 2026

Właściciel zaakceptował wygląd i działanie interfejsu v10.4 z uwagą dotyczącą rozwijania folderów. Zlecił gałąź `review/v10.4.1` z `93d04673c5e7a7e9c3e881c3bbaf6510970d7009`, niezależny audyt bezpieczeństwa Cloud OCR, poprawki potwierdzonych ustaleń, pełną lokalną regresję oraz pojedyncze kliknięcie nazwy/ikony folderu jako zaznaczenie i przełączenie rozwinięcia. Potwierdził model implementacji v10.4 w Codex jako GPT-6.2 Sol z nakładem `xhigh`. Budżet API tej pracy wynosi 0 USD. Wysyłka prywatnych notatek i przejście do v10.5 wymagają osobnej decyzji. Zmiany oczekują na recenzję ChatGPT na gałęzi roboczej. [Ewidencja modeli](AI_DEVELOPMENT.md) · [Przegląd](../reports/REVIEWER.md).
