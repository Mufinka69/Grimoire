# Wymagania MathNotes

Użytkownik pracuje z odręczną notatką, książką PDF i własnym tekstem LaTeX w jednym lokalnym zbiorze. Może wrócić do materiału bez sieci, sprawdzić pochodzenie odpowiedzi modelu i zdecydować, co zapisać w notatce.

Dokument opisuje docelowe zachowanie. Kolejność dostarczania określa [plan etapów](ROADMAP.md). Główne środowisko deweloperskie to Arch Linux x86_64, a referencyjne Ubuntu 24.04 LTS. Windows i produkcyjny klient WWW mają osobny odbiór. Uzgodnione wybory i otwarte szczegóły zawiera [rejestr decyzji](DECISIONS.md).

## Notatki

| ID | Zachowanie | Próba odbiorowa |
|---|---|---|
| N1 | Użytkownik tworzy notatkę LaTeX, nadaje tytuł, zmienia folder i wyszukuje ją po tytule lub treści. | Utworzyć notatkę z polskimi znakami i wzorem, przenieść do folderu, otworzyć ją z wyników wyszukiwania po ponownym uruchomieniu. Treść źródłowa jest identyczna z zapisaną. |
| N2 | Wpisywanie w edytorze aktualizuje szybki podgląd tekstu i obsługiwanej matematyki. Użytkownik może uruchomić pełny skład dokumentu. Widzi miejsce błędu lub źródło nieobsługiwanej konstrukcji. | Sprawdzić ułamek, macierz, równania wielowierszowe, polski tekst oraz błąd składni. Edycja działa podczas obu rodzajów podglądu, spóźniony wynik wskazuje zapisaną migawkę wejścia. |
| N3 | Automatyczny zapis (750 ms bezczynności, najpóźniej co 5 s ciągłej edycji) i polecenie Plik → Zapisz (Ctrl+S) korzystają ze wspólnej operacji trwałego zapisu z kontrolą generacji. Okresowy punkt historii powstaje po 10 min pracy ze zmianami. Historia pozwala odczytać i przywrócić wersję, zachowując możliwość powrotu do stanu sprzed przywrócenia. | Po potwierdzeniu zapisu zamknąć proces i odczytać treść po restarcie. Zasymulować błąd dysku i zapis ze starej generacji. Seria zapisów nie mnoży punktów historii. Nowsza treść pozostaje dostępna, a użytkownik widzi szkic i możliwość wznowienia pracy. |
| N4 | Zdjęcie pisma odręcznego otwiera transkrypcję do sprawdzenia obok oryginału. OCR zachowuje polszczyznę, kolejność i notację, łącznie z błędem matematycznym autora. Nieczytelne miejsca są oznaczone. | Użyć uzgodnionych próbek z indeksami, granicami, przekreśleniami i celowo błędną równością. Sprawdzić zgodność z ręczną transkrypcją oraz zachowanie błędu autora. Użytkownik poprawia wynik i zatwierdza wstawienie. Adapter wysyła wybrane zdjęcie dopiero po akceptacji zakresu. Decyzja O02 wymaga ręcznej zgody na każde zdjęcie. W P1 ocenić wykonalność według zamrożonego protokołu, w P5 potwierdzić kryteria wydania. |

## Biblioteka

| ID | Zachowanie | Próba odbiorowa |
|---|---|---|
| L1 | Import tworzy trwałą pozycję PDF w folderze biblioteki i informuje o błędzie pliku lub braku miejsca. | Zaimportować książkę, przenieść oryginał poza aplikację, zmienić folder w bibliotece i otworzyć dokument po restarcie. Przerwać kolejny import i sprawdzić spójność listy. |
| L2 | Czytnik pozwala przewijać, powiększać i wrócić na ostatnią stronę osobno dla każdego PDF. | Otworzyć dwa dokumenty, przejść na różne strony i wznowić czytanie po restarcie. Strona fizyczna pozostaje jednoznaczna także przy numeracji drukowanej zaczynającej się za okładką. |
| L3 | Zaznaczenie tekstu można utrwalić i przekazać do czatu. | Zaznaczyć fragment obejmujący dwa wiersze, zmienić skalę, obrócić stronę i otworzyć dokument ponownie. Zaznaczenie nadal wskazuje te same słowa i stronę. |
| L4 | Wyszukiwanie w PDF wskazuje stronę i fragment. Czytnik rozróżnia brak tekstu na skanie, brak wyniku oraz trwające indeksowanie. | Wyszukać polską frazę w książce oraz otworzyć skan bez warstwy tekstowej. Podczas indeksowania nadal można czytać, przejść do znalezionej strony i anulować pracę. |
| L5 | Pojedyncze kliknięcie nazwy lub ikony folderu w drzewie przełącza rozwinięcie i ustawia folder aktywny. Strzałka osobno przełącza rozwinięcie. Menu i przeciąganie zachowują stan folderu. | Kliknąć nazwę i ikonę, sprawdzić ścieżkę, menu, drag and drop i klawiaturę, zamknąć i ponownie uruchomić aplikację z rozwiniętym lub zwiniętym folderem. |

## Asystent AI

| ID | Zachowanie | Próba odbiorowa |
|---|---|---|
| A1 | Użytkownik wybiera dostawcę i model na potrzeby rozmowy. Widzi dostępność wejścia obrazowego, wymagania sieciowe i szacowany koszt albo informację o braku wyceny. | Obsłużyć to samo pytanie przez dwa adaptery. Model tekstowy otrzymuje komunikat o nieobsługiwanym obrazie przed wysyłką. Zmiana odbiorcy wymaga akceptacji nowego zakresu wysyłki. |
| A2 | Do pytania można przypiąć jedną lub wiele notatek i dokumentów oraz aktywne zaznaczenie. Użytkownik widzi wybrane fragmenty, obrazy, dołączaną historię, pominięcia i odbiorcę. | Wybrać dwa PDF i notatkę, usunąć jeden PDF, obejrzeć podgląd, sprawdzić przechwycone żądanie testowego dostawcy. Cofnięcie na tym ekranie kończy się zerową liczbą zewnętrznych żądań. |
| A3 | Model wyjaśnia definicje, twierdzenia, dowody i wzory w Markdown z LaTeX. Interfejs oznacza treść opartą na materiale oraz objaśnienia własne modelu. Odsyłacz prowadzi do konkretnej strony lub wersji notatki. | Poprosić o wyjaśnienie kroku dowodu z dwóch źródeł. Kliknąć oba odwołania. Nieznany identyfikator cytowania i brak pokrycia w źródłach otrzymują widoczne oznaczenie. |
| A4 | Historia rozmów jest lokalna. Można przerwać odpowiedź i przenieść jej wybraną treść wraz z pochodzeniem do notatki po obejrzeniu podglądu. | Anulować odpowiedź w trakcie, wrócić do rozmowy po restarcie, sprawdzić oznaczenie przerwania. Wstawić do notatki tekst z matematyką i odsyłaczem, następnie przywrócić poprzednią wersję. |
| A5 | Gdy wzór źle się wyodrębnia, użytkownik może wysłać wybraną stronę lub jej wycinek do modelu z obsługą obrazu. | Na skanie wskazać wzór, obejrzeć rzeczywisty obraz przed wysyłką i zawęzić obszar. W żądaniu testowym są wyłącznie zaakceptowane dane, odpowiedź prowadzi do właściwej strony. |
| A6 | Docelowe wyszukiwanie na potrzeby odpowiedzi (RAG) wybiera fragmenty ze wskazanych źródeł w budżecie modelu. P4 dostarcza podstawowe FTS5/BM25, P6 rozwija ranking. Ten sam port przewiduje Gemini i modele lokalne. | Dla pytania o twierdzenie z obszernej książki sprawdzić trafność strony, rozmiar wysyłki i zachowanie po wyczerpaniu budżetu. Uruchomić ten sam scenariusz na podstawionym lokalnym adapterze bez połączenia z usługą zewnętrzną. |
| A7 | Ręczne zatwierdzenie każdej próby jest trybem domyślnym. Opcjonalna zgoda dla rozmowy obejmuje konkretnego odbiorcę, model, wersje i zakresy źródeł oraz budżet. Każdy manifest jest dostępny do wglądu. Cena przed i po wysyłce jest szacunkiem, a raportowane użycie widnieje osobno. | Wysłać turę w zakresie, następnie rozszerzyć źródło, zmienić model, wyczerpać budżet równoległymi próbami i cofnąć zgodę dla oczekującej wysyłki. Przechwycone żądania obejmują tylko dozwolone próby i treść. Zmiana trybu na ręczny wymaga potwierdzenia kolejnej próby. |

## Przestrzeń robocza

| ID | Zachowanie | Próba odbiorowa |
|---|---|---|
| U1 | Biblioteka znajduje się po lewej, edytor, podgląd lub czytnik pośrodku, a wysuwany czat po prawej. Panele można ukrywać i rozsuwać także klawiaturą. | W oknie 800 × 600 oraz w szerokim oknie otworzyć i zamknąć oba panele boczne. Sprawdzić widoczność aktywnego dokumentu, kolejność fokusu, odtworzenie rozmiarów i zachowanie szkicu czatu. |
| U2 | Widoki działają na kontraktach niezależnych od Tauri. Funkcje wymagające uprawnień platformy sygnalizują dostępność. | W przeglądarce z adapterem testowym wykonać przepływ biblioteka → edycja → zapis. Sprawdzić brak importów Tauri w modułach funkcjonalnych i czytelny stan niedostępności usług natywnych. |

## Dane, bezpieczeństwo i jakość

| ID | Warunek odbioru |
|---|---|
| Q1 | W zainstalowanej aplikacji z dostarczonymi lokalnie zasobami wyłączyć sieć i wykonać edycję, autosave, historię, wyszukiwanie, import, czytanie PDF oraz dostępny na danej platformie pełny skład. Czysty profil i pusty cache korzystają z kompletu wymaganych pakietów i fontów w instalatorze. Monitor sieci odnotowuje zero prób połączenia. Usługi zewnętrzne pokazują dostępność i pozwalają wrócić do pracy. |
| Q2 | Sprawdzić utratę procesu w trakcie zapisu, ponowienie importu, aktualizację starszej bazy i odtworzenie biblioteki z kopii. Porównać tekst, dokumenty, rewizje, zaznaczenia i źródła rozmów sprzed operacji. |
| Q3 | Uruchomić kompilację i indeksowanie dużego PDF, rozpocząć odpowiedź AI, pisać i przewijać. Zmierzyć opóźnienie wejścia, pamięć całego drzewa procesów i czas anulowania na referencyjnym urządzeniu. Udokumentować rozmiary danych, limity i wyniki dla kompilacji wydaniowej. |
| Q4 | Importowany tekst, PDF, zdjęcie i odpowiedź modelu są niezaufane. Próbki z instrukcją ujawnienia innego dokumentu oraz elementami aktywnymi pozostają danymi. Próba odczytu pliku spoza katalogu zadania, połączenia sieciowego lub przekroczenia limitu w kompilatorze musi zakończyć się w izolacji. Przy niedostępnej izolacji pełna kompilacja jest zablokowana. |
| Q5 | Klucze API są przechowywane w systemowym magazynie sekretów, przekazywane do dostawcy przez warstwę natywną. Sprawdzić brak sekretu w repozytorium, SQLite, logach i odpowiedziach IPC. Przy niedostępnym magazynie interfejs pokazuje błąd konfiguracji. Sprawdzić brak niejawnej zmiany dostawcy oraz transmisji po anulowaniu przed wysyłką. |
| Q6 | W Cloud OCR zgoda obejmuje rzeczywisty niezmienny kadr, odbiorcę, model i koszt, potwierdzone w natywnym oknie. Niezastosowany kadr wstrzymuje wysyłkę. Syntetyczne żądanie z samym `confirmedByUser: true`, bez potwierdzenia natywnego, pozostawia zero prób i zero wydatków. W razie niespójnego raportu tokenów, przerwania lub błędu rozliczenia nie zwalniać niepewnej rezerwy i uwzględnić znane przekroczenie. |

## Przyszłe wymagania wieloplatformowe i wielostronicowego OCR (P8–P10 · niezatwierdzone do bieżącej implementacji)

Poniższe wymagania opisują docelowe rozszerzenie produktu na systemy Linux, Windows, Android, iOS oraz przeglądarkę internetową. Nie są częścią bieżącego zakresu v8 i wymagają osobnych decyzji (O06) przed implementacją. Lokalny tryb pracy bez konta i sieci pozostaje zawsze dostępny. [Analiza wieloplatformowa](CROSS_PLATFORM_ANALYSIS.md) · [Plan etapów](ROADMAP.md)

| ID | Zachowanie docelowe | Warunek odbioru w przyszłym etapie |
|---|---|---|
| M1 | Użytkownik wykonuje aparatem telefonu lub importuje serię zdjęć kolejnych stron zeszytu, z automatycznym kadrowaniem i obrotem, zachowaniem kolejności stron oraz łączeniem transkrypcji wielu stron w jeden dokument LaTeX. Oryginały zdjęć, wyniki OCR i ręczne poprawki pozostają odróżnialne. | Sfotografować co najmniej trzy kolejne strony, zweryfikować podgląd przygotowanych kadrów i ich kolejność przed ręczną zgodą O02, scalić wynik do jednej notatki, wprowadzić korektę i potwierdzić zachowanie odwołań do każdej oryginalnej strony oraz błędów autora. (P10) |
| M2 | Opcjonalne konto użytkownika umożliwia synchronizację notatek, zdjęć, PDF, zaznaczeń i historii zmian między desktopem, WWW i telefonem przy pełnym wsparciu pracy offline i bezpiecznym rozwiązywaniu konfliktów edycji. Lokalne dane nie są wysyłane bez włączenia synchronizacji, a klucze API nie są synchronizowane jako zwykłe dane. | Edytować tę samą notatkę offline na dwóch urządzeniach, połączyć z siecią i potwierdzić brak utraty treści oraz jawny widok konfliktu; potwierdzić pełne działanie aplikacji bez konta i bez sieci oraz brak obecności kluczy API w danych synchronizowanych. (P8–P10) |
| M3 | Kontrola kosztów AI, jawność przesyłanych danych oraz możliwość wyboru chmurowego (OpenAI, Anthropic, Gemini) lub lokalnego modelu OCR/AI działają spójnie niezależnie od urządzenia, z jawnym oznaczeniem funkcji wymagających chmury. | Zweryfikować na telefonie, desktopie i WWW ten sam podgląd manifestu i szacunku kosztu przed wysyłką, blokadę nieautoryzowanej wysyłki oraz czytelne oznaczenie funkcji chmurowych względem lokalnych. (P8–P10) |


## Pismo cyfrowe i adnotacje (plan v10.6–v10.7)

| ID | Zachowanie | Próba odbiorowa |
|---|---|---|
| I1 | Tworzenie odręcznych notatek myszą, rysikiem, dotykiem i tabletem graficznym. Nacisk i pochylenie gdy sprzęt je udostępnia. Palm rejection i niskie opóźnienie. | Na urządzeniach z Apple Pencil, S Pen i tabletami graficznymi sprawdzić próbki wejścia, zmianę narzędzia, przypadkowe dotknięcia i p95 opóźnienia na sprzęcie referencyjnym. Na pozostałych urządzeniach zapewnić przewidywalny fallback. |
| I2 | Wektorowe kreski, pióro, ołówek, gumka, zakreślacz, lasso, undo/redo, kartka w linie, kratkę, kropki lub gładka. | Po ponownym otwarciu zachować kolejność, geometrię, atrybuty i historię. Przenosić i skalować lasso, rysować wykresy i figury bez utraty oryginału. |
| I3 | Zaznaczenie pisma odręcznego można przekonwertować do edytowalnego LaTeX przez OCR. | Przygotować dokładny raster wybranego obszaru, zachować wektorowy oryginał oraz ręczną zgodę na konkretny kadr dla chmury. |
| A-I1 | Nieniszczące warstwy odręczne na PDF, zdjęciach i wyrenderowanym LaTeX. | Zmienić powiększenie, obrót i rozmiar okna. Adnotacja pozostaje przy tej samej treści, a oryginał ma ten sam digest. |
| A-I2 | Eksport dokumentu wraz z adnotacjami i stabilne kotwice przy zmianie dokumentu. | Sprawdzić eksport, edycję LaTeX i zmianę układu. Użytkownik może rozpoznać osieroconą kotwicę i świadomie dostosować pozycję. |
| A-I3 | Wersjonowany format danych przygotowany do przyszłej synchronizacji. | Praca offline, późniejsza synchronizacja i konflikt edycji zachowują oba warianty bez utraty danych. |

Docelowe platformy to Linux, Windows, Android, iOS/iPadOS i przeglądarki internetowe. Odbiory sprzętu i platform będą osobne. Cyfrowe pismo oraz adnotacje wymagają analizy modelu dokumentu, zdarzeń wskaźnika i trwałości, opisanej w ARCHITECTURE.md. Implementacja tych silników rozpocznie się w osobno zatwierdzonych etapach.
