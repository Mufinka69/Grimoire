# Praca w repozytorium MathNotes

Właściciel odebrał T01–T05 i T08–T13 oraz T16–T21 na Arch, eksport `.tex`, lokalny wariant T06/T14/T15 na Arch i prototyp OCR. Właściciel zatwierdził fundament P4 w ramach v8. T14 wymaga zakończenia prób T06 dla konkretnej platformy i wariantu. Arch jest platformą główną, a Ubuntu 24.04 środowiskiem referencyjnym wydania. Kod uprzywilejowany wymaga niezależnej recenzji i pełnych prób przed dopuszczeniem. Dalsze etapy wykraczające poza zatwierdzony fundament v8 (m.in. P5, P7, v9) wymagają osobnej zgody. [Rejestr decyzji](docs/DECISIONS.md)

## GitHub i przekazanie pracy

- Głównym źródłem kodu, dokumentacji, raportów i dowodów jest repozytorium GitHub. Główna gałąź to `master`. Prace nieukończone lub oczekujące na odbiór publikuj na gałęzi roboczej. Wprowadzaj je do `master` po odbiorze. Nie wykonuj force push. [MathNotes](https://github.com/Mufinka69/MathNotes)
- Repozytorium jest rozwijane naprzemiennie w środowiskach Codex, Claude, Gemini i AGY. `AGENTS.md` jest nadrzędnym, wspólnym źródłem zasad, a pliki zależne od narzędzia (`.codex/`, [CLAUDE.md](CLAUDE.md), [GEMINI.md](GEMINI.md)) jedynie do niego odsyłają. Przekazanie kontekstu nie może zależeć od historii rozmów pojedynczego dostawcy.
- Po każdym większym zadaniu uaktualnij dokumentację, wyniki prób i [NEXT_TASK.md](NEXT_TASK.md), wykonaj commit i push odpowiedniej gałęzi oraz sprawdź zdalny SHA. W `NEXT_TASK.md` zapisuj stan, blokady, dowody i warunek podjęcia kolejnej pracy.
- Nie twórz kolejnych archiwów recenzyjnych `tar.gz`. Przed commitem sprawdź pliki w indeksie. Nie przesyłaj sekretów, kluczy API, prywatnych notatek, lokalnych baz danych, cache ani artefaktów kompilacji.

## Od wyboru zadania do odbioru

1. Sprawdź stan Git, najbliższe instrukcje i istniejącą konfigurację. Szanuj cudze zmiany. Przeczytaj [wymagania](docs/REQUIREMENTS.md), [architekturę](docs/ARCHITECTURE.md) i decyzje dotyczące zadania.
2. Koordynator wybiera odblokowane zadanie z [listy zadań](docs/TASKS.md), podaje oczekiwany rezultat, właściciela plików i próbę odbiorową. Równoległe prace dziel według odpowiedzialności. Zmiany wspólnych DTO uzgadniaj przed edycją obu stron.
3. Pracuj w zakresie zadania. Nową zależność uzasadnij konkretną potrzebą, uwzględniając wpływ na rozmiar, bezpieczeństwo i tryb offline. Manifest i właściwy lockfile aktualizuj razem.
4. Sprawdź normalny przepływ użytkownika i opisany przypadek awarii. Przekaż recenzentowi identyfikator zadania, zmiany, wyniki i ograniczenia prób. Po odbiorze odnotuj dowód w [postępie](docs/PROGRESS.md). Zmianę zaakceptowanego założenia przedstaw właścicielowi w rejestrze decyzji.

## Odpowiedzialność ról

| Rola | Zakres | Przekazanie do odbioru |
|---|---|---|
| frontend | React, dostępność, porty TS, edycja, PDF.js i stany operacji | Scenariusz UI na adapterze pamięciowym, wynik w oknie desktopowym |
| backend | Rust, komendy, kolejki, pliki, migracje, kompilator i magazyn sekretów | Test przypadku użycia, trwałości lub izolacji wraz z kontraktem IPC |
| ai-engineer | Transkrypcja, możliwości dostawców, budowa kontekstu, budżety, cytowania i RAG | Manifest przykładowego żądania na fikcyjnych danych i wynik ewaluacji |
| reviewer | Niezależny przegląd wymagań, zmian i testów | Ustalenia według wagi, lokalizacja, skutek i sposób sprawdzenia |

Każda rola ma własny plik w [.codex/agents](.codex/agents/). Pliki ról pozostawiają wybór modelu i nakładu rozumowania sesji lub wywołaniu. Uprawnienia pochodzą z sesji. Reviewer przekazuje uwagi bez edytowania ocenianej zmiany. Konfiguracje stosują projektowy format samodzielnych plików TOML. [Dokumentacja subagentów Codex](https://developers.openai.com/codex/subagents/)

### Wybór modeli Codex

| Zadanie | Model i rozumowanie |
|---|---|
| Proste | Najtańszy dostępny odpowiedni model. W sesjach z GPT-6 Luna (`gpt-6-luna`) użyj go do krótkiego, jednoznacznego zakresu, jeśli jest właściwy dla zadania. |
| Standardowa implementacja | GPT-6.2 Sol (`gpt-6.2-sol`), `medium`. |
| Złożona implementacja | GPT-6.2 Sol, `high`. |
| Architektura i recenzja | GPT-6.3 Astra (`gpt-6.3-astra`), `high`, gdy dostępna. |
| Szczególnie trudne bezpieczeństwo | GPT-6.3 Astra, `xhigh`, gdy dostępna. |

Przy każdym wyborze sprawdź katalog modeli i nakłady rozumowania dostępne w bieżącym kliencie. Jeśli wybrany model jest niedostępny albo wcześniejsza próba utknęła, wybierz dostępny odpowiednik lub eskaluj do mocniejszego modelu i przekaż wyniki wcześniejszych prób. Odnotuj użyty model przy przekazaniu recenzji. [Dobór subagentów](https://learn.chatgpt.com/docs/agent-configuration/subagents)

Uzasadnij każde użycie subagenta. Równolegle prowadź najwyżej dwa niezależne zadania i przekazuj tylko potrzebne pliki, ograniczenia i wyniki. Domyślne ustawienia są w [.codex/config.toml](.codex/config.toml). Role dziedziczą je i pozwalają wybrać nakład oraz model przy wywołaniu.

## Granice w kodzie i danych

- Widoki zależą od portów aplikacji. Importy API Tauri skupiaj w adapterze desktopowym. Rust odpowiada za uprawnienia, zapis i komunikację z usługami AI.
- Przekazuj przez IPC identyfikatory, ograniczone zakresy i błędy typowane. Pracę długotrwałą wykonuj poza wątkiem interfejsu. Obsługuj anulowanie, ponowienie i wyniki spóźnione względem rewizji.
- Używaj syntetycznych zdjęć, PDF i kluczy w testach. Dane importowane, tekst modelu i log kompilatora traktuj jako treść niezaufaną. Testy domyślnie działają bez wysyłania danych i bez opłat.
- Klucze należą do systemowego magazynu sekretów. Kompilację niezaufanego LaTeX uruchamiaj wyłącznie w zweryfikowanej izolacji systemowej. Stosuj te same zasady do LaTeX utworzonego przez model.
- Zachowuj oryginalną notację, błędy autora i polskie znaki. Odróżniaj tekst źródłowy, wynik rozpoznania i zatwierdzoną redakcję.

## Polecenia repozytorium

Frontend używa pnpm i pliku `pnpm-lock.yaml`. `pnpm dev` uruchamia Vite, `pnpm build` sprawdza TypeScript i tworzy pakiet, a `pnpm tauri dev` uruchamia okno desktopowe po przygotowaniu środowiska Tauri. Rust ma manifest i lockfile w `src-tauri/`. Po wprowadzeniu kodu Rust stosuj `cargo test --locked --manifest-path src-tauri/Cargo.toml`. Próby przeglądarkowe i wydaniowe P1 opisano w [raporcie odbioru](docs/P1_REVIEW.md#powtórzenie-scenariuszy-ui).
