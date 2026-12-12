# Instrukcje projektu MathNotes dla Claude Code

@AGENTS.md

## Uruchomienie i przekazanie w sesji Claude

- `AGENTS.md` jest nadrzędnym, wspólnym źródłem zasad projektu. Nie duplikuj jego treści w tym pliku.
- Na starcie nowej sesji odtwórz kontekst wyłącznie z repozytorium: sprawdź `git status`, `git log -n 5`, [NEXT_TASK.md](NEXT_TASK.md), [docs/PROGRESS.md](docs/PROGRESS.md), [docs/TASKS.md](docs/TASKS.md) oraz zbiorcze raporty w `reports/`.
- Nie polegaj na historii rozmów z innych środowisk (Codex, Gemini, AGY) i nie zakładaj dostępności mechanizmów ani modeli z `.codex/`.
- Używaj dostępnych w sesji modeli Claude adekwatnie do trudności zadania (prostsze zadania — lżejszy model; bezpieczeństwo, architektura i recenzja — najmocniejszy dostępny). Odnotowuj rzeczywiście użyty model w raportach recenzji.
- Nie uruchamiaj płatnych zapytań zewnętrznych API w testach i nie wypychaj sekretów ani artefaktów kompilacji. Po każdym większym zadaniu aktualizuj dokumentację oraz [NEXT_TASK.md](NEXT_TASK.md), wykonaj commit i push na bieżącą gałąź roboczą.
