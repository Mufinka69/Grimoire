# Plan etapów

## Kolejność zatwierdzona przez właściciela 18 grudnia 2026

Ta kolejność ma pierwszeństwo przed historycznym podziałem P0–P10 poniżej. Aplikacja zachowuje pracę lokalną bez internetu i konta.

| Wersja | Zakres |
|---|---|
| v10.2 | Zakończony eksperyment lokalnego OCR. Jakość rzeczywistych notatek matematycznych jest niewystarczająca. Zachowujemy kod, integrację Ollama, benchmark i wyniki. |
| v10.3 | Przebudowa biblioteki (wspólne drzewo, odwracalny kosz, zmiana nazw folderów, statyczny WebP). |
| v10.3.1 | Dopracowanie UX i nawigacji (breadcrumbs folderów, rozdzielenie zaznaczania od rozwijania, przycisk zwijania biblioteki w lewym górnym rogu, ergonomia okna OCR z `X`/`Anuluj`/`Escape`, automatyczne zamykanie menu, usunięcie panelu „Tytuł i folder”). |
| v10.3.2 | Uproszczenie nagłówka biblioteki (jednowierszowy nagłówek z ikonami i podpowiedziami, domyślnie ukryta wyszukiwarka otwierana lupą i `Ctrl+P`) oraz poprawka bezpieczeństwa OCR (ochrona niewyeksportowanej transkrypcji bez ręcznej edycji przed utratą przy imporcie kolejnego zdjęcia, próbce i ponownym OCR). Przekazane do zewnętrznej recenzji. |
| v10.4 | Cloud OCR i dokumentacja portfolio (OpenAI, Anthropic, Gemini, wspólne zgody, koszty, benchmark i uczciwy opis projektu). |
| v10.4.1 | Audyt bezpieczeństwa Cloud OCR, dodatkowa natywna zgoda, regresja oraz nawigacja folderów pojedynczym kliknięciem. |
| v10.5 | Multi-image OCR and document creation. |
| v10.6 | Digital Ink Engine — wektorowe pismo odręczne, narzędzia i OCR zaznaczenia. |
| v10.7 | Document Annotation Engine — nieniszczące warstwy PDF, zdjęć i renderowanego LaTeX. |
| v11 | Asystent matematyczny AI |
| v12 | RAG |
| v12.1 | Pełny redesign graficzny i identyfikacja wizualna (własna nazwa aplikacji, logo, typografia, kolorystyka, motywy jasny i ciemny oraz spójny system komponentów — bez podejmowania jeszcze decyzji dotyczących ostatecznej nazwy i stylistyki). |
| v13 | Stabilizacja i obsługa Windows |
| v14 | Opcjonalne konta, backend i synchronizacja między urządzeniami z rozwiązywaniem konfliktów. |
| v15 | Aplikacja webowa |
| v16 | Android i iOS/iPadOS |

Właściciel zaakceptował interfejs v10.4 z uwagą dotyczącą folderów i zlecił audyt oraz poprawki v10.4.1 na gałęzi `review/v10.4.1`. Po audycie obowiązuje przerwa na niezależną recenzję ChatGPT, odbiór właściciela i osobną zgodę przed v10.5 lub próbami płatnymi. Wersje v10.6–v10.7 pozostają planem.

P0 zakończono po drugiej recenzji. Po odbiorze T01–T05 właściciel dopuścił warunkowo P2 i odroczył część OCR. Po odbiorze v7 (czytnik P3, eksport `.tex`, lokalny skład Arch P2 i prototyp OCR) właściciel zatwierdził fundament P4 (`v8`). Każdy etap implementacji kończy się działającym scenariuszem i dowodem z próby odbiorowej. [Rejestr decyzji](DECISIONS.md)

## Zakres zatwierdzony i bieżący plan desktop (P0–P7)

| Etap | Wynik dla użytkownika | Warunek wejścia | Bramka odbioru |
|---|---|---|---|
| P0 · Projekt | Właściciel może ocenić zakres, koszty, model danych, ryzyko i podział pracy. | Audyt startera oraz trzy analizy. | Spójny projekt po recenzji, rozstrzygnięte D01–D12 i polecenie rozpoczęcia P1. *(Zakończony)* |
| P1 · Lokalny fundament | Okno z biblioteką, obszarem roboczym i asystentem, trwały profil i bezpieczne granice platformy. | Zgoda po P0. | Ten sam scenariusz widoku działa w przeglądarce i webview. Izolowany skład na czystym profilu offline. Próba OCR raportuje jakość albo jawny brak podstaw do wyboru modelu. *(T01–T05 odebrane; T06 wydanie/Ubuntu oraz T07/T42 jakościowe otwarte)* |
| P2 · Notatka matematyczna | Użytkownik edytuje, wyszukuje i przywraca notatkę, widzi szybki podgląd, eksportuje `.tex` i może otworzyć wynik pełnego składu. | Kontrakty i profil danych dla edytora. Skład wymaga T06 właściwego dla wariantu i platformy. | Restart po zapisie, konflikt i błąd kompilatora pozostawiają dostęp do źródła. Skład odbywa się offline w izolacji. *(T08–T13, eksport i lokalny wariant Arch T14/T15 odebrane)* |
| P3 · Biblioteka PDF | Użytkownik importuje książkę, wraca do strony, zaznacza fragment i szuka terminu. | Profil danych, obsługa zadań i IPC P1. T18 wykorzystuje wspólną warstwę PDF.js po T17. | Przewijanie podczas ekstrakcji, odtworzenie kotwicy po obrocie i wznowienie indeksu po przerwaniu. *(T16–T21 odebrane na Arch)* |
| P4 · Asystent ze źródłami | Użytkownik łączy zaznaczenie, notatkę i kadr strony, wybiera dostawcę, widzi cytaty, szacunek kosztu i może dopisać wyjaśnienie do notatki. | Punkty historii P2, kotwice i ekstrakcja P3. Fundament (T22–T25, T40) zatwierdzony w v8. | Ta sama rozmowa na adapterze kontrolowanym i dwa kontrakty zewnętrzne, kontekst ręczny i FTS5/BM25, obie formy zgody, cofnięcie i przejście od cytatu do strony. |
| P5 · Cyfryzacja pisma i wydanie desktop | Użytkownik porównuje zdjęcie z transkrypcją, poprawia szkic, zapisuje go i odzyskuje bibliotekę z kopii. | Lokalny prototyp z fikcyjnym adapterem gotowy. Wydanie OCR wymaga wyniku P1 (T07/T42 + O03), decyzji o modelu i mechanizmu transferu/sekretów z fundamentu P4. | Odbiór wierności OCR, test odtworzenia danych i pakiet release na czystym systemie. To granica pierwszego wydania desktop. |
| P6 · Rozwój RAG | Lepszy dobór fragmentów parafraz i wielostronicowych dowodów w budżecie. | Korpus pytań, mierzalna baza P4 i indeks P3. | Test izolacji zbioru, raport trafności, poprawności cytowań, kosztów i wydajności. Na podstawie błędów decyzja o eksperymencie semantycznym. |
| P7 · Rozszerzenia desktopowe, dodatkowi dostawcy i prototyp WWW | Wydanie Windows desktop, adapter Gemini, model lokalny, własne profile LaTeX oraz weryfikacja pionowego przepływu WWW (T39) jako punkt odniesienia przed pełnym WWW. | Osobne rozstrzygnięcie produktu dla każdego rozszerzenia. | Każdy wariant przechodzi swój test danych, bezpieczeństwa i parytetu scenariusza użytkownika. |

## Przyszłe etapy wieloplatformowe (P8–P10 · niezatwierdzone do bieżącej implementacji)

> [!IMPORTANT]
> Etapy P8–P10 określają docelowy kierunek wieloplatformowy MathNotes. Wymagają osobnych decyzji architektonicznych (O06) i zgody właściciela przed rozpoczęciem implementacji. Lokalny tryb pracy bez konta i sieci pozostaje pełnoprawny na każdym etapie. Szczegółowa analiza techniczna: [Analiza wieloplatformowa](CROSS_PLATFORM_ANALYSIS.md).

| Etap | Wynik dla użytkownika | Warunek wejścia | Bramka odbioru |
|---|---|---|---|
| P8 · Opcjonalny backend, konta i synchronizacja | Użytkownik może (opcjonalnie) utworzyć konto i zsynchronizować notatki, zdjęcia, PDF, zaznaczenia i historię zmian między urządzeniami, pracując offline z bezpiecznym rozwiązywaniem konfliktów. | Zakończony model danych i retencji P5, rozstrzygnięcie O06 (model synchronizacji, uwierzytelnianie, polityka prywatności). | Test pracy offline + konflikt edycji bez utraty danych, weryfikacja braku synchronizacji kluczy API, izolacja kont, pełny eksport i usunięcie danych konta, zachowanie 100% działania trybu czysto lokalnego. |
| P9 · Produkcyjna aplikacja internetowa (WWW) | Pełny klient przeglądarkowy współdzielący interfejs React/TS z opcjonalną synchronizacją P8, jawnym oznaczeniem funkcji chmurowych oraz uzgodnionym trybem kompilacji LaTeX i przechowywania poświadczeń. | Pionowa weryfikacja T39 (P7) oraz backend/konta P8 (dla trybu zsynchronizowanego) i rozstrzygnięcie O06. | Testy bezpieczeństwa przeglądarkowego (CSP, brak kluczy API w `localStorage`), parytet edycji/podglądu/czytnika/OCR, jawne stany offline/online. |
| P10 · Aplikacje mobilne Android i iOS | Użytkownik fotografuje aparatem telefonu wiele stron zeszytu podczas wykładu, automatycznie kadruje/obraca kadry, wybiera model OCR (chmurowy lub lokalny) i otrzymuje uporządkowany dokument LaTeX dostępny na komputerze i WWW. | Współdzielony rdzeń domenowy Rust (`mathnotes-core`), wielostronicowy kontrakt OCR oraz opcjonalna synchronizacja P8. | Test natywny na Android i iOS: wielostronicowy skan aparatem z zachowaniem kolejności, odróżnienie oryginału/OCR/korekty, ręczna zgoda i kontrola kosztów na urządzeniu, bezpieczny Keystore/Keychain (`ThisDeviceOnly`), tryb offline z późniejszą synchronizacją. |

## Propozycja wcześniejszego uruchomienia rzeczywistego OCR (O05 · do decyzji właściciela)

Rozpoznawanie odręcznych notatek matematycznych stanowi kluczową wartość MathNotes. Po odbiorze fundamentu P4 (`T22–T25, T40` w `v8`) istnieją już kontrakt dostawcy, magazyn sekretów, bramka budżetu i ręcznej zgody O02 oraz produkcyjny kontrakt OCR (niezależny od SHA-256 próbek, z pełną sanitacją PNG/JPEG). Pozwala to rozważyć **równoległe uruchomienie ścieżki rzeczywistego OCR przed ukończeniem całego RAG (`T36/T37`) i pełnego czatu (`T26/T29/T31`)**:
- Ścieżka OCR zależy wyłącznie od: fundamentu P4 (`T22–T25, T40`) + adapterów wizyjnych wybranych dostawców (`T27` OpenAI, `T28` Anthropic, opcjonalnie `T38` Gemini / model lokalny) + przygotowania kadru/podglądu pikseli (`T30`) + korpusu i porównania jakości (`T07`/`T42` + decyzja budżetowa `O03`).
- Propozycję zmiany kolejności bez obniżania progów jakościowych (`D12`, `O03`) zapisano jako [propozycję O05 w rejestrze decyzji](DECISIONS.md#propozycje-po-v81--priorytet-ocr-i-przyszła-wieloplatformowość).

## Ryzyka zmieniające kolejność

Czytnik P3, eksport i deweloperski skład P2 na Arch odebrano. Fundament P4 (`v8`/`v8.1`) oczekuje na niezależną recenzję i odbiór. Próby Ubuntu 24.04 oraz licencje i odpowiadające źródła składu należą do odbioru wydaniowego. Windows ma przegląd przenośności, a OCR ma lokalny prototyp i produkcyjny kontrakt z syntetycznymi danymi. [Stan przekazania](../NEXT_TASK.md) · [Raport architektoniczny](../reports/ARCHITECT.md)

- **Dostarczenie Tectonic.** W P1/T06 sprawdzić ograniczenia systemowe, wszystkie wymagane pakiety i fonty, licencje oraz rozmiar bundla w czystym profilu bez sieci.
- **Strumieniowanie PDF.** Potwierdzone na Arch w P3; do powtórzenia w odbiorze wydaniowym Ubuntu i Windows.
- **Jakość matematyki i OCR.** Wybór produkcyjnego modelu OCR wymaga porównania kandydatów (OpenAI, Anthropic, Gemini, model lokalny) na oznaczonym korpusie pisma odręcznego (T07/T42/O03).
- **Koszt usług.** CI korzysta wyłącznie z adaptera deterministycznego i nagrań syntetycznych. Odbiór na żywym dostawcy odbywa się wyłącznie po osobnej zgodzie właściciela, z limitem i kluczem w systemowym magazynie.

Podział na samodzielne zadania, zależności i testy zawiera [backlog](TASKS.md). Wyniki rzeczywiście wykonanych prac trafiają do [dziennika postępu](PROGRESS.md).
