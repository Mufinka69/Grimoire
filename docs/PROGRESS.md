# Stan projektu

**9 grudnia 2026 r. · P1 w toku.** Właściciel odebrał dokumentację po drugiej recenzji i zatwierdził rozpoczęcie P1. [Rejestr decyzji](DECISIONS.md)

| Obszar | Stan | Wynik |
|---|---|---|
| Inwentaryzacja | Zakończona | Starter Tauri/React w commicie `bb9e593`. Przejrzano manifesty, lockfile, punkty wejścia, konfigurację okna, CSP, capabilities, ustawienia Vite i dotychczasowe instrukcje. |
| Analizy specjalistyczne | Zakończone | Porównano desktop/UI/WWW, pracę z matematyką i AI oraz bezpieczeństwo/dane/wydajność. Uzgodniono granice portów, pochodzenie cytatu i model izolacji. [Synteza](ARCHITECTURE.md) |
| Wymagania i plan | Przygotowane | 22 wymagania z próbami odbiorowymi, etapy P0–P7 oraz 42 zadania z właścicielami, zależnościami i dowodami odbioru. [Wymagania](REQUIREMENTS.md) · [Etapy](ROADMAP.md) · [Zadania](TASKS.md) |
| Zespół | Skonfigurowany w repozytorium | Instrukcje współpracy i definicje frontend, backend, ai-engineer, reviewer. [Instrukcje](../AGENTS.md) · [Definicje ról](../.codex/agents/) |
| P2–P7 | Planowane | Wejście w P2 wymaga zatwierdzenia właściciela. |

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
| T06 | Arch sprawdzony · odbiór częściowy | Z pustym cache i zasobami wypakowanej paczki próbnej powstały oba PDF. Próby braku zasobu i nieznanego makra dały diagnostykę bez PDF. Kontrole pliku, sieci, czasu, pamięci i tmpfs przeszły. Ubuntu 24.04 LTS i audyt dystrybucji pozostają otwarte. [Raport](LATEX_P1.md) |
| T07 | Częściowo | Kontrole v0.1.0 obejmują 24 PNG, odpowiadające strony PDF, podział 8/16 i pięć pytań z kluczem. Reviewer odtworzył walidację i sprawdził przykłady. Odbiór wymaga zdjęć pisma co najmniej trzech osób, dwóch niezależnych adnotacji i zatwierdzenia progów. [Korpus i protokół](OCR_EVALUATION.md#t07--zestaw-kontrolny-v010) |
| T42 | Część lokalna wykonana | Fikcyjna próba na 16 kontrolach odtworzyła 0/903 błędów znaków dla wzorca i 117/903 dla wariantu z awariami. Zmierzono punktację i obsługę błędów. Zero wywołań, transferu i wydatków. Jakość modeli, ręczna korekta i czas odpowiedzi wymagają właściwego zbioru i decyzji O03. [Wyniki i propozycja budżetu](OCR_EVALUATION.md#t42--próba-lokalna-i-stan-porównania) |

Reviewer (GPT-6.2 Astra) powtórzył testy Rust, Firefoksa i składu na Arch oraz sprawdził wyniki z wydaniowego webview. [Raport niezależny](P1_REVIEW.md) · [Propozycje O01–O04](DECISIONS.md#propozycje-po-próbach-p1)

## Aktualizacja po odbiorze

Wpis zadania powinien zawierać datę, ID, stan, odnośnik do zmiany i wynik próby wraz ze środowiskiem. Przy błędzie podaj kryterium, które pozostaje niespełnione. Decyzję zmieniającą zakres zapisz równolegle w rejestrze decyzji. Przed rozpoczęciem właściwych prób odnotuj rozstrzygnięcia O01–O04 w terminach przypisanych w rejestrze decyzji.
