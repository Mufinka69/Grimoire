# MathNotes · v10.3 · przerwa na zewnętrzną recenzję ChatGPT

**Stan 17 grudnia 2026.** Zakończono L10.3a–c na `review/v10.3`. L10.3d oczekuje na zewnętrzną recenzję ChatGPT i odbiór właściciela. Nie scalać do `master` przed odbiorem. Nie zaczynać v10.4 bez osobnej zgody. Zero wydatków na API, bez pobierania modeli i bez danych prywatnych w Git.

## Materiał do recenzji

- [Porównanie z review/v10](https://github.com/Mufinka69/MathNotes/compare/review/v10...review/v10.3). Zachowana baza `d01bf7716005b8c25db53fba56b31d1c0745fa33`, ostatni commit implementacji `0893714566c4b44507112637e493cdda4e7170bc`. Późniejsze przekazanie obejmuje dokumentację i zrzuty. Stan końcowy można zweryfikować przez `git ls-remote origin refs/heads/review/v10.3`.
- [Zrzut biblioteki](reports/v10.3/biblioteka.png) i [menu PDF](reports/v10.3/menu.png) z tymczasowego profilu WebKitGTK. [Uruchomienie](README.md) · [Wyniki i odtworzenie prób](reports/TEST_RESULTS.md) · [Architektura](reports/ARCHITECT.md) · [Ustalenia recenzenta](reports/REVIEWER.md).
- Właściciel zamknął v10.2 z powodu niewystarczającej dokładności rozpoznawania prawdziwych notatek matematycznych. Zachowano Ollama, lokalny OCR, benchmark, wyniki i historyczne przekazanie na gałęzi bazowej. [Kolejność v10.2–v16](docs/ROADMAP.md) wymaga pracy lokalnej bez internetu i konta.

## Zakres i ograniczenia

Pierwsze otwarcie starszego profilu wykonuje kopię bazy i obiektów oraz migrację 0010 w istniejącej procedurze. Starsza aplikacja odmówi otwarcia schematu 10. W razie potrzeby powrotu zachować aktualny profil i użyć kopii sprzed migracji w osobnym katalogu. Nie zastępować bieżących danych. Testy korzystały tylko z tymczasowych profili.

Kosz nie usuwa fizycznie plików. Folder musi być pusty, a przywrócenie wymaga dostępnego rodzica. Ulubione, ostatnie i preferencje widoku zależą od lokalnej pamięci webview. Drzewo obejmuje notatki LaTeX i PDF. Zdjęcia pozostają w sesji OCR. Brak HEIC/HEIF, synchronizacji, aplikacji mobilnej, RAG i nowych wywołań chmurowych. Pełny skład w izolacji wymaga przypiętego profilu Arch, którego nie było w tej próbie. Wcześniejsze warunki wydaniowe Ubuntu i redystrybucji bundla pozostają otwarte.
