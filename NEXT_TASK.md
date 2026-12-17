# MathNotes · v10.3.1 · przerwa na zewnętrzną recenzję ChatGPT

**Stan 18 grudnia 2026.** Zakończono etap **v10.3.1 (dopracowanie ergonomii i nawigacji)** na gałęzi `review/v10.3.1` (utworzonej z `review/v10.3` `70ec516`). Oczekuje na niezależną recenzję ChatGPT i akceptację właściciela. **Nie scalać do `master` przed odbiorem. Nie zaczynać `v10.4` (OCR chmurowy) przed odbiorem i osobną zgodą właściciela.** Budżet zewnętrznych API = **0 USD**, bez pobierania modeli i bez prywatnych danych w Git.

## Materiał do recenzji

- [Porównanie z review/v10.3](https://github.com/Mufinka69/MathNotes/compare/review/v10.3...review/v10.3.1). Baza `70ec516` (`review/v10.3`), commit implementacji i testów `43cc9af055273afab04e0a285364e8b26ac2ee68`. Kolejny commit zawiera zaktualizowaną dokumentację, raporty i zrzuty przed/po. Zdalny stan gałęzi: `git ls-remote origin refs/heads/review/v10.3.1`.
- **Zrzuty przed zmianami (`v10.3`):** [biblioteka i edytor przed](reports/v10.3.1/before/biblioteka-edytor.png) · [okno OCR przed](reports/v10.3.1/before/ocr-modal.png).
- **Zrzuty po zmianach (`v10.3.1`):** [biblioteka i edytor po](reports/v10.3.1/after/biblioteka-edytor.png) · [biblioteka zwinięta](reports/v10.3.1/after/biblioteka-zwinieta.png) · [menu kontekstowe po](reports/v10.3.1/after/menu.png) · [okno OCR po](reports/v10.3.1/after/ocr-modal.png).
- [Uruchomienie](README.md) · [Roadmapa v10.2–v16](docs/ROADMAP.md) · [Wyniki i odtworzenie prób](reports/TEST_RESULTS.md) · [Architektura](reports/ARCHITECT.md) · [Raport przeglądu](reports/REVIEWER.md).

## Zrealizowany zakres v10.3.1

1. **Nawigacja po folderach:** usunięto przycisk strzałki `↑` („W górę”); wprowadzono stały jednowierszowy pasek klikalnych breadcrumbs (`Biblioteka / Analiza matematyczna / Szeregi`) z obsługą długich ścieżek (`…`), stabilnym układem i zachowaniem pozycji przewijania; rozdzielono zaznaczanie folderów (kliknięcie etykiety) od rozwijania/zwijania (osobny przycisk szewronu, dwuklik, strzałki lewo/prawo).
2. **Zwijanie panelu biblioteki:** przeniesiono przycisk zwijania/rozwijania do lewego górnego rogu aplikacji (ikona `PanelLeft`, niezmienna pozycja w obu stanach, brak przesunięć toolbaru, zachowane `Ctrl+B` bez kolizji z edytorem).
3. **Okno transkrypcji i importu zdjęć:** dodano przyklejony nagłówek z widocznym przyciskiem `×` w prawym górnym rogu oraz dolny przycisk `Anuluj`, usunięto przycisk `← Powrót`, zapewniono obsługę `Escape`, ochronę niezapisanych wyników transkrypcji (także bez ręcznych poprawek) oraz natychmiastowe przerywanie aktywnych procesów OCR przy zamknięciu/odmontowaniu.
4. **Menu i okna kontekstowe:** menu `Plik` i menu kontekstowe biblioteki zamykają się automatycznie po kliknięciu poza menu, wyborze operacji, otwarciu innego menu/dialogu, przeniesieniu fokusu do innej części aplikacji, utracie fokusu okna i naciśnięciu `Escape`.
5. **Usunięcie panelu „Tytuł i folder”:** usunięto zbędny formularz z edytora notatek i czytnika PDF (`PdfMetadata.tsx`); zachowano tytuł i ścieżkę w nagłówku oraz wszystkie metadane; zmiana nazwy dostępna z biblioteki, menu kontekstowego i `F2` (w drzewie i na aktywnym dokumencie), przenoszenie przez drag and drop lub menu kontekstowe; powiększono przestrzeń roboczą edytora.
6. **Roadmapa:** zapisano zatwierdzoną kolejność `v10.2 → v10.3 → v10.3.1 → v10.4 → v10.5 → v11 → v12 → v12.1 → v13 → v14 → v15 → v16` (w tym opis `v12.1` bez podejmowania decyzji o nazwie i stylistyce).

## Blokady i warunki kolejnego etapu

- **Zatrzymanie przed `v10.4`:** wymagana niezależna recenzja ChatGPT i akceptacja właściciela dla `review/v10.3.1` przed rozpoczęciem `v10.4` (OCR chmurowy OpenAI, Anthropic, Gemini) oraz przed ewentualnym scaleniem do `master`.
- **Brak zmian schematu i backendu:** profil użytkownika pozostaje na schemacie SQLite `10` (pełna zgodność z `review/v10.3`, brak naruszenia danych użytkownika).
- **Pozostałe ograniczenia:** próby z żywym lokalnym modelem Ollama, prywatnym keyringiem, izolowanym składem Tectonic (brak przypiętego profilu Arch w środowisku) oraz platformami Ubuntu 24.04 / Windows nie były uruchamiane w tym cyklu.
