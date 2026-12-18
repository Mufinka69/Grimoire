# MathNotes · v10.3.2 · przerwa na zewnętrzną recenzję ChatGPT

**Stan 18 grudnia 2026.** Zakończono etap **v10.3.2 (uproszczenie nagłówka biblioteki i poprawka bezpieczeństwa OCR)** na gałęzi `review/v10.3.2` (utworzonej z `review/v10.3.1` `f7af105`). Oczekuje na niezależną recenzję ChatGPT i akceptację właściciela. **Nie scalać do `master` przed odbiorem. Nie zaczynać `v10.4` (OCR chmurowy) przed odbiorem i osobną zgodą właściciela.** Budżet zewnętrznych API = **0 USD**, bez pobierania modeli i bez prywatnych danych w Git.

## Materiał do recenzji

- [Porównanie z review/v10.3.1](https://github.com/Mufinka69/MathNotes/compare/review/v10.3.1...review/v10.3.2). Baza `f7af105` (`review/v10.3.1`), commit implementacji i testów `e3f0518f4b0551673d8fbdad208ed6494da18650`. Kolejny commit zawiera dokumentację, raporty i zrzuty ekranu. Zdalny stan gałęzi: `git ls-remote origin refs/heads/review/v10.3.2`.
- **Zrzuty ekranu (dane syntetyczne · natywny WebKitGTK):** [biblioteka przed (`v10.3.1`)](reports/v10.3.2/before/biblioteka-edytor.png) · [biblioteka po (`v10.3.2`)](reports/v10.3.2/after/biblioteka-edytor.png) · [rozwinięta wyszukiwarka (`v10.3.2`)](reports/v10.3.2/after/biblioteka-szukaj.png).
- [Uruchomienie](README.md) · [Roadmapa v10.2–v16](docs/ROADMAP.md) · [Wyniki i odtworzenie prób](reports/TEST_RESULTS.md) · [Architektura](reports/ARCHITECT.md) · [Raport przeglądu](reports/REVIEWER.md).

## Zrealizowany zakres v10.3.2

1. **Kompaktowy nagłówek biblioteki:** jednowierszowy nagłówek (`Biblioteka` po lewej + 4 jednorodne ikony z podpowiedziami hover/focus po prawej: `Szukaj — Ctrl+P`, `Nowa notatka`, `Nowy folder`, `Importuj dokument`). Usunięto duży przycisk „Nowa notatka” i stale widoczną wyszukiwarkę; zachowano kolorystykę aplikacji i poprawność układu już przy `176 px`.
2. **Rozwijana wyszukiwarka:** domyślnie ukryta, rozwijana lupą lub `Ctrl+P` bezpośrednio pod nagłówkiem biblioteki, zamykana `Escape` (z poszanowaniem otwartych nadrzędnych menu i okien) oraz przywracająca zapisaną pozycję przewijania bez kolizji z edytorem.
3. **Zachowana nawigacja:** breadcrumbs pod nagłówkiem biblioteki, drzewo folderów z oddzielnym zaznaczaniem i rozwijaniem, menu kontekstowe, drag & drop, ulubione, ostatnie, kosz, przycisk zwijania w lewym górnym rogu, regulowana szerokość i brak formularza „Tytuł i folder”.
4. **Poprawka bezpieczeństwa OCR:** potwierdzono i naprawiono lukę utraty niewyeksportowanej transkrypcji bez ręcznej edycji. Niewyeksportowany wynik OCR jest teraz traktowany jako niezapisane dane we wszystkich ścieżkach (import kolejnego zdjęcia, wczytanie próbki, ponowne uruchomienie OCR, błąd importu, zamykanie okna), przy zachowaniu anulowania aktywnej inferencji i pełnych testach regresji.

## Blokady i warunki kolejnego etapu

- **Zatrzymanie przed `v10.4`:** wymagana niezależna recenzja ChatGPT i akceptacja właściciela dla `review/v10.3.2` przed rozpoczęciem `v10.4` (OCR chmurowy OpenAI, Anthropic, Gemini) oraz przed scaleniem do `master`.
- **Brak zmian schematu i backendu:** profil użytkownika pozostaje na schemacie SQLite `10` bez naruszania danych użytkownika.
- **Pozostałe ograniczenia:** próby z żywym modelem Ollama, prywatnym keyringiem, izolowanym składem Tectonic (brak przypiętego profilu Arch) oraz Ubuntu 24.04 / Windows nie były uruchamiane w tym cyklu.
