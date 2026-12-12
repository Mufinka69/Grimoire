# Plan etapów

P0 zakończono po drugiej recenzji. Po odbiorze T01–T05 właściciel dopuścił warunkowo P2 i odroczył część OCR. Każdy etap implementacji kończy się działającym scenariuszem i dowodem z próby odbiorowej. [Rejestr decyzji](DECISIONS.md)

| Etap | Wynik dla użytkownika | Warunek wejścia | Bramka odbioru |
|---|---|---|---|
| P0 · Projekt | Właściciel może ocenić zakres, koszty, model danych, ryzyko i podział pracy. | Audyt startera oraz trzy analizy. | Spójny projekt po recenzji, rozstrzygnięte D01–D12 i polecenie rozpoczęcia P1. |
| P1 · Lokalny fundament | Okno z biblioteką, obszarem roboczym i asystentem, trwały profil i bezpieczne granice platformy. | Zgoda po P0. | Ten sam scenariusz widoku działa w przeglądarce i webview. Sprawdzić izolowany skład z pełnym zestawem zasobów offline na czystym profilu. Próba OCR raportuje jakość i wykonalność albo jawny brak podstaw do wyboru modelu. |
| P2 · Notatka matematyczna | Użytkownik edytuje, wyszukuje i przywraca notatkę, widzi szybki podgląd, eksportuje `.tex` i może otworzyć wynik pełnego składu. | Kontrakty i profil danych dla edytora. Skład wymaga T06 właściwego dla wariantu i platformy. | Restart po zapisie, konflikt i błąd kompilatora pozostawiają dostęp do źródła. Skład odbywa się offline w izolacji. |
| P3 · Biblioteka PDF | Użytkownik importuje książkę, wraca do strony, zaznacza fragment i szuka terminu. | Profil danych, obsługa zadań i IPC P1. T18 wykorzystuje wspólną warstwę PDF.js po T17. | Przewijanie podczas ekstrakcji, odtworzenie kotwicy po obrocie i wznowienie indeksu po przerwaniu. |
| P4 · Asystent ze źródłami | Użytkownik łączy zaznaczenie, notatkę i kadr strony, wybiera dostawcę, widzi cytaty, szacunek kosztu i może dopisać wyjaśnienie do notatki. | Punkty historii P2, kotwice i ekstrakcja P3. Testy adaptera można przygotować wcześniej. | Ta sama rozmowa na adapterze kontrolowanym i dwa kontrakty zewnętrzne, kontekst ręczny i FTS5/BM25, obie formy zgody, cofnięcie i przejście od cytatu do strony. |
| P5 · Cyfryzacja pisma i wydanie desktop | Użytkownik porównuje zdjęcie z transkrypcją, poprawia szkic, zapisuje go i odzyskuje bibliotekę z kopii. | Lokalny prototyp z fikcyjnym adapterem może powstać wcześniej. Wydanie OCR wymaga wyniku P1, decyzji o modelu i mechanizmu transferu z P4. | Odbiór wierności OCR, test odtworzenia danych i pakiet release na czystym systemie. To granica pierwszego wydania. |
| P6 · Rozwój RAG | Lepszy dobór fragmentów parafraz i wielostronicowych dowodów w budżecie. | Korpus pytań, mierzalna baza P4 i indeks P3. | Test izolacji zbioru, raport trafności, poprawności cytowań, kosztów i wydajności. Na podstawie błędów decyzja o eksperymencie semantycznym. |
| P7 · Rozszerzenia warunkowe | Produkcyjne WWW, Windows, Gemini, model lokalny lub własne profile LaTeX w uzgodnionym zakresie. | Osobne rozstrzygnięcie produktu dla każdego rozszerzenia. | Każdy wariant przechodzi swój test danych, bezpieczeństwa i parytetu scenariusza użytkownika. |

## Ryzyka zmieniające kolejność

Przy przekazaniu v7 obowiązuje przerwa w rozpoczynaniu nowych zadań. Czytnik P3, eksport i deweloperski skład P2 na Arch mają dowody z prób i czekają na odbiór. Próby Ubuntu 24.04 oraz licencje i odpowiadające źródła składu należą do odbioru wydaniowego. Windows ma przegląd przenośności, a OCR ma lokalny prototyp z syntetycznymi danymi. [Stan przekazania](../NEXT_TASK.md) · [Raport architektoniczny](../reports/ARCHITECT.md)

- **Dostarczenie Tectonic.** W P1 sprawdzić ograniczenia systemowe, wszystkie wymagane pakiety i fonty, licencje oraz rozmiar bundla w czystym profilu bez sieci. Jeśli pakiet nie może bezpiecznie skompilować przykładowego dokumentu offline, wrócić do D01/D06 przed dalszymi pracami nad pełnym składem.
- **Strumieniowanie PDF.** Na początku P3 potwierdzić, że systemowy webview i PDF.js czytają zakresy bez dodatkowej pełnej kopii książki w IPC. Nieudana próba oznacza korektę transportu przed dodaniem interakcji czytnika.
- **Jakość matematyki.** Przygotować polskie próbki i wykonać ograniczoną ocenę OCR w P1. Ekstrakcję PDF ocenić w P3, a zgodność adapterów w P4. Zbyt częste błędy zmieniają wybór modelu lub zakres OCR przed wydaniem.
- **Koszt usług.** CI korzysta z adaptera deterministycznego i nagrań syntetycznych. Odbiór na żywym dostawcy odbywa się na syntetycznej próbce, na koncie testowym z kluczem w systemowym magazynie i limitem zatwierdzonym przez właściciela.

Podział na samodzielne zadania, zależności i testy zawiera [backlog](TASKS.md). Wyniki rzeczywiście wykonanych prac trafiają do [dziennika postępu](PROGRESS.md).
