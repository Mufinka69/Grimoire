# MathNotes · stan przekazania (v10.2 · benchmark rzeczywistych notatek matematycznych, prompt v3, strategie A/B/C i rozszerzenie UI)

## Gałąź, punkty przywracania i stan Git

- **Gałąź robocza:** `review/v10` (kontynuacja od `e69fa47`; gotowa do **zewnętrznej recenzji v10.2**; **nie scalać do `master` przed odbiorem właściciela**).
- **Główna gałąź produkcyjna:** `master` (odebrany v7, `e1aac572e60467281ad528b0700d42530f0c5584`).
- **Zachowane wcześniejsze gałęzie (niemodyfikowane):**
  - `review/v9` → `d39c3d8432617870f4668c47fe2bb497d49f2d7d`
  - `review/v8` → `e82b4f36996bfc79d13c122c67eb08b62715fb54`
  - `backup/v8-before-claude` → `65ecef86ede788890a119cf5640721e792f1ff22`
  - `backup/v8-before-gemini` → `78e7e1ac90e3261aa378cbeb48de66616231f265`
- **Zatrzymanie implementacji:** Zgodnie z poleceniem po przygotowaniu benchmarku, wykonaniu pomiarów bazowych, badaniu przygotowania zdjęć, wdrożeniu eksperymentalnych strategii A/B/C oraz rozszerzeniu UI dalsza implementacja jest zatrzymana i projekt zostaje przekazany do **zewnętrznej recenzji**. **Nie deklaruje się pełnego odbioru jakości OCR przed otrzymaniem zatwierdzonych niezależnych transkrypcji referencyjnych.**

## Zadania zakończone w bieżącym etapie v10.2 (budżet zewnętrznych API = 0 USD, 0 pobranych modeli, 0 prywatnych danych w Git)

1. **Ochrona prywatnego zbioru danych i deterministyczny podział 6/2/2:**
   - Dodano cały `private_ocr_dataset/` do [.gitignore](.gitignore) (`git ls-files private_ocr_dataset` = 0 plików; oryginały nietknięte `verify_originals_intact = True`).
   - [tools/ocr/real_benchmark/dataset.py](tools/ocr/real_benchmark/dataset.py): wygenerowano lokalny manifest `private_ocr_dataset/manifest.json` z sumami SHA-256, wymiarami, wykrytym kontenerem (wszystkie 10 plików `.jpg` to binarny WebP bez EXIF obrotu) i warstwowym podziałem `6 dev / 2 val / 2 final`. Zbiór końcowy `final` (`page-07`, `page-10`) ma `0` przetworzeń (`FINAL HOLDOUT TOUCHED: []`).
2. **Pomiar bazowy (`qwen3-vl:8b-instruct`, izolowany mostek HMAC) na 6 zdjęciach `dev`:**
   - [tools/ocr/real_benchmark/runner.py](tools/ocr/real_benchmark/runner.py) + [cli.py](tools/ocr/real_benchmark/cli.py): zapisano surowe odpowiedzi modelu, LaTeX, błędy, czasy, parametry, wersję promptu (`ocr-pl-math-v2`), VRAM i RAM do `private_ocr_dataset/runs/baseline_v10_2_dev.json` bez ręcznych poprawek.
   - Niespersonalizowany wynik bazowy (`dev`): **`4/6` poprawnych JSON** (2 pętle `done=length` po `111 s` na obróconym `page-04` i `page-09`), **`3/6` czystego KaTeX**, `2 625` znaków, średnio **`48,5 s`**, VRAM szczyt `8 760 MiB`, RAM szczyt `5 077 MiB`.
3. **Wersjonowany prompt `ocr-math-transcribe-v3` i badanie 8 wariantów przygotowania zdjęć:**
   - Wdrożono `POLICY_VERSION = "ocr-math-transcribe-v3"` w [src-tauri/src/ai/ocr.rs](src-tauri/src/ai/ocr.rs) i [src-tauri/src/ai/http_stream.rs](src-tauri/src/ai/http_stream.rs) (pełne zasady z pkt 7: zakaz rozwiązywania/poprawiania/dopowiadania macierzy, zachowanie błędów autora, jawne oznaczanie nieczytelności i ucięć, rozróżnienie wykresów od ozdobników, osobna reprezentacja czytelnych skreśleń, zgodność z JSON Schema i KaTeX).
   - [tools/ocr/real_benchmark/preprocess.py](tools/ocr/real_benchmark/preprocess.py): wdrożono konsensusowy detektor orientacji (eliminujący fałszywe obroty 90° na stronach pionowych) oraz 8 osobno zapisywanych wariantów (`v1`–`v8`) chroniących cienkie kreski ułamkowe, minusy i kropki ([test_real_benchmark_preprocess.py](tests/ocr/test_real_benchmark_preprocess.py) PASS). Najlepszą stabilność techniczną osiągnął **`v6_orient_illum_denoise`**: **`6/6` JSON (0 pętli)**, **`5/6` składnia LaTeX**, `4 505` znaków, **`10,5 s` średnio** (4,6× szybciej niż baza).
4. **Eksperymentalne strategie A/B/C oraz sweep parametrów `num_ctx` / `num_predict`:**
   - [tools/ocr/real_benchmark/strategies.py](tools/ocr/real_benchmark/strategies.py) + [test_real_benchmark_strategies.py](tests/ocr/test_real_benchmark_strategies.py): na `v6_orient_illum_denoise` porównano **A** (cała strona), **B** (2–3 pasy blokowe z nakładką i deduplikacją granic) i **C** (hybrydowa: cała strona + celowana korekta trudnych fragmentów) na `dev` (6) i `val` (2).
   - Na `dev`: **B** osiągnęła `6/6` JSON, `0` pętli, `14,7 s` śr. (maks. `19,7 s`), `63` bloki / `9` macierzy / `6` gałęzi `cases` / `5 572` zn.; **C** uratowała nieudany przebieg A na `page-04` (`6/6` JSON, `3/6` KaTeX, `38,0 s`). Na `val`: wszystkie 3 strategie `2/2` JSON, **B** najszybsza (`13,0 s`), **C** wydobyła najwięcej struktur (`35` bloków, macierz + 2 `cases`, `22,5 s`).
   - Sweep parametrów (`dev`): `num_ctx=8192, num_predict=4096` dał **`6/6` JSON i `5/6` czystego KaTeX** w `11,1 s` przy najniższym VRAM (`8 577 MiB` vs `9 710 MiB` dla `16384`).
5. **Importer transkrypcji referencyjnych i silnik metryk:**
   - [reference_import.py](tools/ocr/real_benchmark/reference_import.py) (import z `private_ocr_dataset/reference/`, weryfikacja `sourceSha256` i `ownerVerified: true`, twarde odrzucenie wyjść `qwen`/`ollama`, bieżący status **`reference_pending`**) oraz [metrics.py](tools/ocr/real_benchmark/metrics.py) + [validate_latex_batch.mjs](tools/ocr/validate_latex_batch.mjs) (pełny zestaw metryk z pkt 9 z rozróżnieniem równoważności składniowej LaTeX vs zmiany znaczenia matematycznego).
6. **Rozszerzenie interfejsu OCR (pkt 10) bez osłabiania manifestów:**
   - [OcrWorkspace.tsx](src/features/ocr/OcrWorkspace.tsx), [ImageViewport.tsx](src/features/ocr/ImageViewport.tsx), [ocr.ts](src/platform/contracts/ocr.ts), [ocr.css](src/features/ocr/ocr.css): dodano wybór strategii A/B/C (z pasami blokowymi dla B i przygotowaniem fragmentu do ponownego OCR dla C — każdy kadr przechodzi przez natywny Rust R13, nowy `SHA-256`, unieważnienie manifestu i ręczną zgodę), **historię wcześniejszych transkrypcji** z porównaniem dwóch strategii obok siebie, oznaczanie niepewnych fragmentów (z podświetlaniem obszarów na zdjęciu) oraz bezwarunkową ochronę przed automatycznym nadpisywaniem ręcznych poprawek użytkownika.

## Wyniki weryfikacji i regresji (17 grudnia 2026 r., Arch Linux x86_64)

- `python3 -m unittest discover -s tests/ocr -p "test_real_benchmark_*.py" -v`: **9/9 PASS** (`0.61 s`)
- `cargo fmt --check` + `cargo clippy --locked --offline --all-targets -- -D warnings`: **PASS** (`0` ostrzeżeń)
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --lib`: **97 passed, 0 failed, 4 ignored**
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib`: **98 passed, 0 failed, 5 ignored**
- `pnpm build` + `pnpm tauri build --no-bundle -- --locked --offline` + `run-mathnotes-isolated.sh --check-binary`: **PASS**
- Walidacja R14 launchera (odrzucenie skryptu nie-ELF z podrobionym znacznikiem + brak argumentów CLI): **PASS**
- Natywne GUI Tauri (`xvfb-run` + `dbus-run-session` + `tests/desktop/v10_2_gui_flow.py`): **PASS** (`23 s`)
- Firefox BiDi (`tests/ocr/check.mjs`, `workspace.mjs`, `--editor`, `--pdf`): **PASS** (`Runtime fetch attempts: 0`)
- `node tests/editor/preview.mjs` + `node tests/editor/validation.mjs` + `python3 tools/ocr/rehearse.py --validate-only`: **PASS**
- `bash tools/ocr/run-ollama-isolated.sh --verify-only` + `bash tools/secrets/run-private-keyring-test.sh`: **PASS** (`rc=0`)
- Szczegóły: [docs/OCR_EVALUATION.md](docs/OCR_EVALUATION.md) · [reports/TEST_RESULTS.md](reports/TEST_RESULTS.md) · [reports/REVIEWER.md](reports/REVIEWER.md) · [reports/ARCHITECT.md](reports/ARCHITECT.md)

## Blokady i warunek podjęcia kolejnej pracy

1. **Niezależna recenzja zewnętrzna `review/v10`:** niniejszy etap zweryfikowano autorecenzją na jednym modelu (**Gemini 4 Neon**); wymagana niezależna recenzja zewnętrzna przed jakimikolwiek dalszymi zmianami lub scalaniem.
2. **Niezależne transkrypcje referencyjne (warunek oceny jakości OCR):** po przygotowaniu transkrypcji przez zewnętrznego recenzenta (ChatGPT) i weryfikacji przez właściciela należy umieścić pliki w `private_ocr_dataset/reference/` (zgodnie ze schematem `private_ocr_dataset/reference/SCHEMA.json` i `ownerVerified: true`), a następnie uruchomić `PYTHONPATH=tools/ocr python3 -m real_benchmark.cli eval-refs --run private_ocr_dataset/runs/<plik>.json` (i dopiero po decyzji właściciela ocenić zbiór końcowy `final`).
3. **Otwarte obserwacje na kolejny etap (po recenzji):** obsługa kontenera WebP w natywnym `Image::prepare_with_options` (rzeczywiste pliki `.jpg` z telefonów/komunikatorów), zestawienie `temperature=0.0` vs `0.2` po otrzymaniu referencji, oraz wcześniejsze blokady wydaniowe (Ubuntu 24.04 `T06a`, redystrybucja bundla LaTeX `T06b`, Windows).
4. **Niezmienne ograniczenia:** nie modyfikować `master`, `review/v9`, `review/v8`, `backup/*` ani migracji `0001..0009`; nie wykonywać `force push`; nie pobierać modeli bez zgody; nie rozpoczynać RAG ani aplikacji mobilnej; nie wysyłać prywatnych zdjęć ani transkrypcji poza komputer.
