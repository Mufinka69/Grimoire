# MathNotes · stan przekazania (v10 · pierwsze rzeczywiste lokalne OCR `qwen3-vl:8b`, izolacja sieciowa, poprawki v10)

## Gałąź, punkty przywracania i stan Git

- **Gałąź robocza:** `review/v10` (utworzona z `review/v9` `d39c3d8432617870f4668c47fe2bb497d49f2d7d`; gotowa do **zewnętrznej recenzji v10**; **nie scalać do `master` przed odbiorem właściciela**).
- **Główna gałąź produkcyjna:** `master` (odebrany v7, `e1aac572e60467281ad528b0700d42530f0c5584`).
- **Zachowane wcześniejsze gałęzie (niemodyfikowane):**
  - `review/v9` → `d39c3d8432617870f4668c47fe2bb497d49f2d7d` (warunkowo zaakceptowane v9.2)
  - `review/v8` → `e82b4f36996bfc79d13c122c67eb08b62715fb54` (v8.1)
  - `backup/v8-before-claude` → `65ecef86ede788890a119cf5640721e792f1ff22`
  - `backup/v8-before-gemini` → `78e7e1ac90e3261aa378cbeb48de66616231f265`
- **Zatrzymanie implementacji:** Zgodnie z poleceniem po domknięciu `v10` dalsza implementacja jest zatrzymana i projekt zostaje przekazany do zewnętrznej recenzji.

## Zadania zakończone w v10 (budżet zewnętrznych API = 0 USD, zero prywatnych notatek)

- **Poprawki bezpieczeństwa po recenzji v9.2:**
  1. Bezpieczne parsowanie `modelfile` w `is_remote_or_cloud_model` ([ollama.rs](src-tauri/src/ai/ollama.rs)) — usunięto indeksowanie bajtowe `trimmed[..5]` (brak paniki na wielobajtowym UTF-8).
  2. Ścisła weryfikacja pełnego **64-znakowego digestu SHA-256** w `valid_digest` ([ollama.rs](src-tauri/src/ai/ollama.rs)).
  3. Migracja v8 [0008_ai_cost_kind.sql](src-tauri/migrations/0008_ai_cost_kind.sql) i `CostKind::{Confirmed, Conservative}` w [chat.rs](src-tauri/src/ai/chat.rs) + [ai/mod.rs](src-tauri/src/ai/mod.rs) — rozróżnienie potwierdzonych kosztów rzeczywistych (`confirmed_spent`) od konserwatywnie zatrzymanych rezerwacji (`conservative_spent`) przy zachowaniu R10/R11 (`actual_spent = confirmed_spent + conservative_spent`).
- **Pierwszy rzeczywisty model lokalny i izolacja sieciowa:**
  - Pobrano wyłącznie jeden autoryzowany model: `qwen3-vl:8b` (`6,2 GB`, SHA-256 `9cf69da2b16d097f7def535917c4b55a95d6c7ee5700eb69ab86b01b3cfca487`).
  - Potwierdzono akcelerację GPU na **AMD Radeon RX 9060 XT (15,92 GiB VRAM)** przez `ollama 0.40.21-1` + `ollama-vulkan` (`Vulkan0`, `100% GPU`).
  - Przygotowano i zweryfikowano nieuprzywilejowaną izolację sieciową jądra Linux: [tools/ocr/run-ollama-isolated.sh](tools/ocr/run-ollama-isolated.sh) (`bwrap --unshare-net`, wagi `--ro-bind`, `OLLAMA_NO_CLOUD=1`, mostek `socat` wyłącznie na `127.0.0.1`; `--verify-only` PASS: IPv4/IPv6 `ENETUNREACH`, wagi `EROFS`).
  - Dodano obsługę `MATHNOTES_OLLAMA_URL` (wyłącznie zweryfikowany literalny loopback) w [ocr_commands.rs](src-tauri/src/ai/ocr_commands.rs), co pozwala uruchomić izolowany Ollama np. na `:11435` bez kolizji z istniejącą usługą systemową na `:11434`.
- **Rzeczywista próba pełnego przepływu MathNotes OCR (kroki 1–10) i minimalna poprawka dla modeli thinking:**
  - Diagnostyka na żywym `qwen3-vl:8b` (`dhiltgen/qwen3-vl:8b-thinking-q4_K_M-llamacpp`) wykazała, że domyślne `num_ctx=4096` i `output_cap=1024..2000` były za małe dla obrazu + `thinking` + JSON. Wprowadzono minimalną poprawkę w [ollama.rs](src-tauri/src/ai/ollama.rs) (`num_ctx=8192`, `format="json"`, `temperature=0.2`, `top_p=0.95`, `output_limit=6144`, `total=180 s`), [chat.rs](src-tauri/src/ai/chat.rs) i [OcrWorkspace.tsx](src/features/ocr/OcrWorkspace.tsx) (`LOCAL_OLLAMA_OCR_OUTPUT_CAP = 6144`).
  - Wyniki na 4 syntetycznych próbkach (`pl-01`–`pl-04`, **nie stanowią pełnego odbioru T07/T42**):
    - `pl-01` (`36,84 s`): `complete`, wzór `\lim_{n \to \infty} \frac{2}{n} = 0` 100% wierny, 1 brak końcówki PL (`podkreślę`→`podkreśl`), `.tex` wyeksportowany (`361 B`).
    - `pl-02` (`42,54 s`): `complete`, **100% bezbłędny** tekst PL i macierz `\begin{pmatrix} 2 & -1 \\ 0 & 3 \end{pmatrix}`, `.tex` (`374 B`).
    - `pl-04` (krytyczna D12 z błędem autora + rozmycie, `67,95 s`): `complete`, **celowy błąd autora `\frac{1}{\frac{1}{2}} = 3` w 100% zachowany** (0 samowolnych poprawek), 2 błędy końcówek/diakrytyków PL (`Zapiszę`→`Zapisz`, `błędną`→`błędna`), `.tex` (`351 B`).
    - `pl-03` (`119,20 s`): `limited` (wyczerpane `6144` tokenów na `thinking` przy estymacji nieczytelnego obszaru) — aplikacja bezpiecznie nie opublikowała niekompletnego szkicu.
  - Telemetria GPU/RAM: `100% GPU`, szczyt VRAM **`8,53 GiB`** / `15,92 GiB`, szczyt RAM `ollama` **`66,7 MiB`**.

## Wyniki testów regresji (Arch Linux x86_64, `rustc 1.100.1`, `--locked --offline`)

- `bash tools/ocr/run-ollama-isolated.sh --verify-only`: **PASS** (IPv4/IPv6 `ENETUNREACH`, wagi `EROFS`)
- `live_isolated_qwen3_vl_ocr_pipeline_on_synthetic_samples` (izolowany `qwen3-vl:8b` na `:11435`): **PASS** (`3/4` complete + `.tex`, `1/4` bezpiecznie `limited`)
- `bash tools/secrets/run-private-keyring-test.sh`: **PASS (kod wyjścia `0`)** — Etap 1 PASS (0.05 s) + Etap 2 PASS (0.87 s)
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --lib`: **84 passed, 0 failed, 3 ignored** (2.19 s)
- `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib`: **85 passed, 0 failed, 4 ignored** (2.19 s)
- `cargo fmt --check` + `cargo clippy --locked --offline --all-targets -- -D warnings`: **PASS**
- `pnpm build`: **PASS** (392 ms)
- `node tests/ocr/check.mjs` (Firefox BiDi): **PASS** (`Runtime fetch attempts: 0`)
- Szczegóły: [docs/OCR_EVALUATION.md](docs/OCR_EVALUATION.md) · [reports/TEST_RESULTS.md](reports/TEST_RESULTS.md) · [reports/REVIEWER.md](reports/REVIEWER.md) · [reports/ARCHITECT.md](reports/ARCHITECT.md)

## Pozostałe blokady i ograniczenia

1. **Zewnętrzna recenzja `review/v10`:** w tej sesji wykonano wyłącznie samodzielny audyt na Gemini 4 Neon.
2. **Właściwy odbiór jakości OCR (`T07`/`T42`/`O03`):** syntetyczne próby v10 nie zastępują oceny na zamrożonym korpusie 24 odręcznych fotografii; ponadto wariant `qwen3-vl:8b` (`-thinking`) generuje długie ślady rozumowania (`37–119 s`, `status=limited` na `pl-03`) — w kolejnym etapie po zgodzie właściciela warto porównać go z lokalnym modelem non-thinking/instruct (np. `qwen2.5vl:7b`) oraz/lub chmurowymi kandydatami po zatwierdzeniu `O03`.
3. **Otwarte blokady wydaniowe sprzed v8:** izolacja i odbiór Ubuntu 24.04 (`T06a`), prawa redystrybucji i źródła bundla LaTeX (`T06b`), natywne próby Windows.

## Ograniczenia obowiązujące przy przejęciu pracy

- Nie modyfikować `master`, `review/v9`, `review/v8`, `backup/v8-before-claude` ani `backup/v8-before-gemini`.
- Nie wykonywać `force push`, nie tworzyć archiwów `.tar.gz`/`.zip`.
- Zachować budżet zewnętrznych API = 0 USD, nie pobierać kolejnych modeli Ollama i nie przetwarzać prywatnych notatek bez osobnej zgody właściciela.
