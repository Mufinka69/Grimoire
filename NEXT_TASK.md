# MathNotes · stan przekazania (v10.2 · walidacja LaTeX, zgodność OCR z KaTeX, UX kadrowania/automanifestu i ustalenia recenzenta)

## Gałąź, punkty przywracania i stan Git

- **Gałąź robocza:** `review/v10` (kontynuacja od warunkowo zaakceptowanego `v10.1-fix` `39ca075`; gotowa do **zewnętrznej recenzji v10.2**; **nie scalać do `master` przed odbiorem właściciela**).
- **Główna gałąź produkcyjna:** `master` (odebrany v7, `e1aac572e60467281ad528b0700d42530f0c5584`).
- **Zachowane wcześniejsze gałęzie (niemodyfikowane):**
  - `review/v9` → `d39c3d8432617870f4668c47fe2bb497d49f2d7d` (warunkowo zaakceptowane v9.2)
  - `review/v8` → `e82b4f36996bfc79d13c122c67eb08b62715fb54` (v8.1)
  - `backup/v8-before-claude` → `65ecef86ede788890a119cf5640721e792f1ff22`
  - `backup/v8-before-gemini` → `78e7e1ac90e3261aa378cbeb48de66616231f265`
- **Zatrzymanie implementacji:** Zgodnie z poleceniem po domknięciu `v10.2` dalsza implementacja jest zatrzymana i projekt zostaje przekazany do niezależnej recenzji.

## Zadania zakończone w v10.2 (budżet zewnętrznych API = 0 USD, bez pobierania nowych modeli, zero prywatnych notatek)

1. **Walidacja LaTeX i rozróżnienie błędów składni vs ograniczeń KaTeX:**
   - [latexPreview.ts](src/features/editor/latexPreview.ts), [latexValidation.ts](src/features/editor/latexValidation.ts), [NotePreview.tsx](src/features/editor/NotePreview.tsx), [App.css](src/App.css): walidacja składni w całym dokumencie z dokładnymi wierszami/kolumnami, obsługą samodzielnych środowisk KaTeX (`array`, `cases`, `pmatrix`, `bmatrix` itp.), jawnym rozróżnieniem `syntax` (błędy składni, np. zagnieżdżone `$`/`$$`, niedomknięte `{`/znaczniki, niezgodne `\begin`/`\end`, goły polski tekst w trybie matematycznym) od `unsupported` (poprawny LaTeX nieobsługiwany przez KaTeX, np. `\begin{tabular}`, `\mbox`, `\multicolumn`, z podpowiedzią i zachowaniem eksportu `.tex`) oraz klikalnym skokiem kursora w edytorze korekty.
2. **Poprawa generowania OCR, deterministyczna normalizacja i zachowanie surowej odpowiedzi:**
   - Prompt `ocr-pl-math-v2` ([ocr.rs](src-tauri/src/ai/ocr.rs), [http_stream.rs](src-tauri/src/ai/http_stream.rs)) dostosowany do obsługiwanej składni KaTeX (tabele `\begin{array}`, macierze, funkcje przedziałowe `cases`, całki, ułamki, indeksy, polski tekst w `\text{...}` bez `\mbox`, zakaz poprawiania błędów autora i zgadywania nieczytelnych symboli).
   - Bezpieczny deterministyczny normalizator składniowy [ocr_normalize.rs](src-tauri/src/ai/ocr_normalize.rs) (`tabular`→`array`, `\mbox`→`\text`, usunięcie nadmiarowych/zagnieżdżonych `$`/`$$`, operatory Unicode→LaTeX, otaczanie gołych polskich słów `\text{...}`), który nigdy nie modyfikuje matematyki autora ani bloków `illegible`. Niemutowana surowa odpowiedź modelu jest zachowywana w `OcrDraft::render_latex()` i `rawLatex` (dostępna do wglądu i wstawienia w sekcji „Zaawansowane” wraz z listą reguł `normalizationNotes`).
3. **Użyteczność widoku OCR:**
   - [ImageViewport.tsx](src/features/ocr/ImageViewport.tsx) + [OcrWorkspace.tsx](src/features/ocr/OcrWorkspace.tsx) + [ocr.css](src/features/ocr/ocr.css): graficzne kadrowanie myszą (ze składaniem zagnieżdżonych kadrów), powiększanie `50%–400%` i przesuwanie podglądu, ukrycie detali technicznych pod zwijaną sekcją „Zaawansowane” oraz automatyczne przygotowywanie niezmiennego manifestu OCR w Rust z natychmiastowym unieważnianiem poprzedniego manifestu (UI + backend `ai_ocr_ollama_cancel`) i zerowaniem pola świadomej zgody przy każdej zmianie zdjęcia, kadru, obrotu, modelu lub `outputCap`.
4. **Dodatkowe ustalenia recenzenta:**
   - [tools/ocr/run-mathnotes-isolated.sh](tools/ocr/run-mathnotes-isolated.sh): bezwarunkowe odrzucanie plików niebędących natywnym ELF (`\x7fELF`) w trybach `auto`, `release`, `--check-binary` i `--binary`, bezpieczna obsługa brakujących argumentów CLI oraz natychmiastowe zamykanie potomnego procesu aplikacji przy `SIGTERM`.
   - [src-tauri/src/storage/tests.rs](src-tauri/src/storage/tests.rs): rozszerzony test `migration_0009_accepts_superseded_4dc9697_v8_checksum_and_rejects_tampered_checksum` wykonujący **rzeczywisty historyczny SQL migracji `0008` z commitu `4dc9697`** przed upgrade'em `8 → 9` (bez modyfikowania istniejących plików migracji).
   - [src/platform/memory/ocr.ts](src/platform/memory/ocr.ts): dodano deterministyczne hashe PNG po czyszczeniu R13 dla `pl-03`/`pl-04`, przywracając pełny przejazd `tex_flow.py --export-only` w aplikacji desktopowej.
5. **Rozszerzony korpus syntetyczny i benchmark PRZED vs PO (`v0.2.0-complex`):**
   - [tools/ocr/make_complex_controls.py](tools/ocr/make_complex_controls.py), [tests/fixtures/ocr/v0.2.0-complex/](tests/fixtures/ocr/v0.2.0-complex/), [tools/ocr/eval_complex_ocr.py](tools/ocr/eval_complex_ocr.py), [tools/ocr/score_complex_ocr.mjs](tools/ocr/score_complex_ocr.mjs).
   - Wyniki na 12 złożonych próbkach (`qwen3-vl:8b-instruct`): renderowanie KaTeX wzrosło z **`10/12` → `12/12`** (`14/14` bloków matematycznych), składnia **`12/12`**, wierność polskich słów **`96,1% → 97,4%`**, tokeny matematyczne i nierówności **`58/58` (`100%`)**, zachowanie błędów autora **`3/3`**, nieczytelność **`1/1`**.

## Wyniki testów regresji (Arch Linux x86_64, `rustc 1.100.1`, `--locked --offline`)

- `python3 -B tests/desktop/v10_2_gui_flow.py` (domyślny `bash tools/ocr/run-mathnotes-isolated.sh` bez `--dev`, import GTK `cx-11`, auto-manifest, zoom, kadrowanie myszą z unieważnieniem manifestu i wyzerowaniem zgody, live OCR tabeli w KaTeX, walidacja na żywo, eksport `.tex`): **PASS** (23 s) · [zrzut ekranu](docs/screenshots/v10_2-table-ocr-gui.png)
- `python3 -B tests/desktop/v10_1_regression_flow.py` (domyślny launcher, upgrade bazy v8→v9, biblioteka, nowa notatka, izolowany OCR): **PASS** (14 s)
- `tests/desktop/editor_flow.py` + `tests/desktop/tex_flow.py --export-only` (binarium release v10.2): **PASS**
- Walidacja launchera (`run-mathnotes-isolated.sh --check-binary` / `--binary` na skryptach nie-ELF, sondzie ELF, starym ELF i świeżym release): **PASS**
- `cargo fmt --check` + `cargo clippy --locked --offline --all-targets -- -D warnings`: **PASS** (0 ostrzeżeń)
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --lib`: **97 passed, 0 failed, 4 ignored**
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib`: **98 passed, 0 failed, 5 ignored** (2.22 s)
- `python3 tools/ocr/rehearse.py --validate-only` + `node tests/editor/preview.mjs` + `node tests/editor/validation.mjs`: **PASS**
- Firefox BiDi (`tests/browser/workspace.mjs`, `--editor`, `--pdf`, `tests/ocr/check.mjs`): **PASS** (`Runtime fetch attempts: 0`)
- `bash tools/ocr/run-ollama-isolated.sh --verify-only`: **PASS**
- `bash tools/secrets/run-private-keyring-test.sh`: **PASS (kod wyjścia `0`)** — Etap 1 PASS (`0.03 s`) + Etap 2 PASS (`0.92 s`)
- Szczegóły: [docs/OCR_EVALUATION.md](docs/OCR_EVALUATION.md) · [reports/TEST_RESULTS.md](reports/TEST_RESULTS.md) · [reports/REVIEWER.md](reports/REVIEWER.md) · [reports/ARCHITECT.md](reports/ARCHITECT.md)

## Pozostałe blokady i ograniczenia

1. **Niezależna recenzja zewnętrzna `review/v10` (v10.2):** w tej sesji wykonano wyłącznie samodzielny przegląd na Gemini 4 Neon.
2. **Właściwy odbiór jakości OCR (`T07`/`T42`/`O03`):** 12-próbkowy korpus `v0.2.0-complex` i 24-próbkowy `v0.1.0` są syntetyczne — nie zastępują odbioru na zamrożonym korpusie rzeczywistego pisma odręcznego; na pochylonej, rozmytej tabeli (`cx-11`) odnotowano drobne literówki OCR w polskim tekście (`Monotonicznłość`, `Żródlo`), a w `cx-08` częściowe objęcie przekreśleniem `\cancel{x_1} = 4`, wymagające ręcznej korekty w edytorze.
3. **Otwarte blokady wydaniowe sprzed v8:** izolacja i odbiór Ubuntu 24.04 (`T06a`), prawa redystrybucji i źródła bundla LaTeX (`T06b`), natywne próby Windows.

## Ograniczenia obowiązujące przy przejęciu pracy

- Nie modyfikować `master`, `review/v9`, `review/v8`, `backup/v8-before-claude` ani `backup/v8-before-gemini`.
- Nie modyfikować istniejących migracji (`src-tauri/migrations/0001..0009`).
- Nie wykonywać `force push`, nie tworzyć archiwów `.tar.gz`/`.zip`.
- Zachować budżet zewnętrznych API = 0 USD, nie pobierać kolejnych modeli Ollama, nie usuwać istniejących modeli i nie przetwarzać prywatnych notatek bez osobnej zgody właściciela.
