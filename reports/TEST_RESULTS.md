# Wyniki prób · v10 (pierwsze rzeczywiste lokalne OCR `qwen3-vl:8b`, izolacja `bwrap`, regresja)

## Próby v10 · 13 grudnia 2026 r.

**Środowisko:** `Linux 7.3.8-arch1-1 x86_64` (Arch Linux), GPU **AMD Radeon RX 9060 XT (RADV GFX1200, 15,92 GiB VRAM)**, 31 GiB RAM, `ollama 0.40.21-1` + `ollama-vulkan 0.40.21-1`, `qwen3-vl:8b` (`6,2 GB`, SHA-256 `9cf69da2b16d097f7def535917c4b55a95d6c7ee5700eb69ab86b01b3cfca487`), `rustc 1.100.1`, `gnome-keyring-daemon`, Firefox headless BiDi, tryb offline Rust (`--locked --offline`), **budżet zewnętrznych API = 0 USD**, **zero prywatnych notatek**.

| Próba | Polecenie / scenariusz | Wynik | Dowód |
|---|---|---|---|
| **Weryfikacja izolacji sieciowej Ollama (jądro Linux)** | `OLLAMA_MODELS=... bash tools/ocr/run-ollama-isolated.sh --verify-only` | **PASS** | IPv4 (`1.1.1.1:443`) i IPv6 (`2606:4700:4700::1111:443`) zablokowane przez jądro (`Network is unreachable`, `errno=101`), katalog wag tylko do odczytu (`Read-only file system`, `errno=30`), prywatny loopback działa. [run-ollama-isolated.sh](../tools/ocr/run-ollama-isolated.sh) |
| **Rzeczywisty przepływ MathNotes OCR na `qwen3-vl:8b` (próbki syntetyczne `pl-01`–`pl-04`)** | `MATHNOTES_OLLAMA_URL=http://127.0.0.1:11435` + izolowany `run-ollama-isolated.sh --port 11435` + `live_isolated_qwen3_vl_ocr_pipeline_on_synthetic_samples --ignored --nocapture` | **PASS (`3/4` complete + `.tex`, `1/4` bezpiecznie `limited`)** | Pełny przepływ kroków 1–10: `ai_ocr_prepare` (`160–337 ms`) → wykrycie `qwen3-vl:8b` z 64-znakowym SHA-256 → manifest → ręczna zgoda → rzeczywista inferencja → `OcrDraft` → ręczna korekta → eksport `.tex`. `pl-01` (`36,84 s`, wzór 100%, 1 brak końcówki PL), `pl-02` (`42,54 s`, 100% bezbłędny), `pl-04` (`67,95 s`, zachowany celowy błąd autora `\frac{1}{\frac{1}{2}}=3`, 2 błędy końcówek/diakrytyków PL na rozmyciu), `pl-03` (`119,20 s`, `status=limited` po wyczerpaniu 6144 tok. na `thinking` — brak publikacji niekompletnego szkicu). |
| **Telemetria GPU / VRAM / RAM (rzeczywista inferencja)** | `/sys/class/drm/card1/device/mem_info_vram_used`, `gpu_busy_percent`, `ollama ps`, `ps rss` | **100% GPU (Vulkan)** | `qwen3-vl:8b` (`6,6 GB`, `CONTEXT 8192`, `100% GPU`); VRAM `0,94 GiB` → szczyt **`8,53 GiB`** / `15,92 GiB`; `GPU_BUSY` szczyt **`100%`**; RAM procesu `ollama` (RSS) szczyt **`66,7 MiB`**. |
| **Rzeczywisty test Secret Service (oba etapy)** | `bash tools/secrets/run-private-keyring-test.sh` | **PASS (kod wyjścia `0`)** | Etap 1 `linux_absent_service_is_unavailable`: **PASS** (0.05 s); Etap 2 `linux_private_keyring_lifecycle_and_lock`: **PASS** (0.87 s) na izolowanym `gnome-keyring-daemon`. |
| **Testy jednostkowe i integracyjne Rust (domyślne)** | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --lib` | **84 passed, 0 failed, 3 ignored** (2.19 s) | Zawiera nowe testy v10 (UTF-8 w `modelfile`, odrzucenie nie-64-znakowego digestu Ollama, `v10_distinguishes_confirmed_costs_from_conservatively_retained_reservations`, migracja v8 `0008_ai_cost_kind.sql`) oraz pełną regresję R01–R13 i P1–P4. |
| **Testy Rust z `local-latex`** | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib` | **85 passed, 0 failed, 4 ignored** (2.19 s) | Pełna regresja `local-latex` + P4 + v10. |
| **Formatowanie i Clippy** | `cargo fmt --check` + `cargo clippy --locked --offline --all-targets -- -D warnings` | **PASS** | 0 błędów, 0 ostrzeżeń. |
| **Budowa frontendu (TS + Vite)** | `pnpm build` | **PASS** (392 ms) | Czysta budowa ze zaktualizowanym `LOCAL_OLLAMA_OCR_OUTPUT_CAP = 6144`. |
| **Scenariusz przeglądarkowy OCR (Firefox BiDi)** | `node tests/ocr/check.mjs` | **PASS** (`Runtime fetch attempts: 0`) | Pełna regresja T30/T38 w przeglądarce bez ruchu sieciowego. |

### Próby niewykonane i ograniczenia (jawnie odnotowane)

- **Pełna ewaluacja jakości OCR na odręcznych notatkach (`T07`/`T42`):** próby v10 wykonano wyłącznie na 4 syntetycznych obrazach kontrolnych `v0.1.0` — **nie stanowią pełnego odbioru jakości OCR**.
- **Rzeczywiste wywołania zewnętrznych API (OpenAI, Anthropic, Gemini) i pobieranie kolejnych modeli Ollama:** celowo niewykonane (budżet API = 0 USD, zgoda obejmowała wyłącznie jeden model `qwen3-vl:8b`).
- **Niezależna recenzja cross-model:** w tej sesji wykonano wyłącznie samodzielny audyt na Gemini 4 Neon.
- **Otwarte blokady wydaniowe sprzed v8:** odbiór Ubuntu 24.04 (`T06a`), redystrybucja bundla LaTeX (`T06b`), natywne próby Windows.

## Historyczne dowody · v9.2, v9.1, v8.1 i v7
- **v9.2 (`d39c3d8`):** R10–R13, natywna sonda Tauri WebKitGTK (`PASS P1`), 83/84 passed — warunkowo zatwierdzone do lokalnych prób OCR.
- **v7 (odebrany na `master`):** [docs/V7_REPORT.md](../docs/V7_REPORT.md#wznowienie-v7--12-grudnia-2026-r).
