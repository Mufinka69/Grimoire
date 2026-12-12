# Instrukcje projektu MathNotes dla Gemini CLI i AGY (Antigravity)

@AGENTS.md

## Uruchomienie i przekazanie w sesji Gemini / AGY

- `AGENTS.md` jest nadrzędnym, wspólnym źródłem zasad projektu. Gemini CLI wczytuje go przez powyższy import `@AGENTS.md`, a środowisko AGY (Antigravity) odkrywa `AGENTS.md` i `GEMINI.md` natywnie bez potrzeby dodatkowego niestandardowego pliku konfiguracyjnego.
- Na starcie nowej sesji odtwórz kontekst wyłącznie z repozytorium: sprawdź `git status`, `git log -n 5`, [NEXT_TASK.md](NEXT_TASK.md), [docs/PROGRESS.md](docs/PROGRESS.md), [docs/TASKS.md](docs/TASKS.md) oraz zbiorcze raporty w `reports/`.
- Nie polegaj na historii rozmów z innych narzędzi (Codex, Claude) i nie zakładaj dostępności modeli OpenAI ani definicji ról z `.codex/`.
- Optymalizuj koszt kontekstu: nie analizuj ponownie całego repozytorium, jeśli wystarczą raporty i wskazane moduły. Dobieraj dostępny model do złożoności zadania (proste zadania i rutynowe sprawdzenia — szybszy model; bezpieczeństwo, architektura i recenzja — mocniejszy model) i zapisuj faktycznie użyty model przy przekazaniu recenzji.
- Nie uruchamiaj płatnych zapytań zewnętrznych API w testach. Po każdym większym zadaniu aktualizuj dokumentację oraz [NEXT_TASK.md](NEXT_TASK.md), wykonaj commit i push na bieżącą gałąź roboczą.
