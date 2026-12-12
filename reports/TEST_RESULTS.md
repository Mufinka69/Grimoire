# Wyniki prób · v8.1 (poprawki R01–R04) i historia v7

## Próby v8.1 · 12 grudnia 2026 r.

**Środowisko:** `Linux 7.3.8-arch1-1 x86_64` (Arch Linux), `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1 (3acc79c0c 2026-11-05)`, tryb offline (`--locked --offline`), **zerowy budżet rzeczywistych zapytań API**.

| Próba | Polecenie / scenariusz | Wynik | Dowód |
|---|---|---|---|
| Testy jednostkowe i integracyjne Rust (profil domyślny) | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline` | **68 passed, 0 failed, 2 ignored** (0.59 s) | Obejmuje pełne testy regresji R01, R02, R03 oraz wszystkie wcześniejsze testy T04–T25, T40 |
| Testy Rust z `local-latex` | `cargo test --locked --manifest-path src-tauri/Cargo.toml --offline --features local-latex --lib` | **69 passed, 0 failed, 3 ignored** (0.59 s) | Regresja modułów v7 + P4 + v8.1 |
| R04 · Izolowany test D-Bus / Secret Service | `bash tools/secrets/run-private-keyring-test.sh` | **Etap 1 PASS** (`linux_absent_service_is_unavailable`: 1 passed, 0.03 s); **Etap 2 BLOCKED (rc=2)** — brak `gnome-keyring-daemon` na hoście Arch | [run-private-keyring-test.sh](../tools/secrets/run-private-keyring-test.sh) · [secrets/tests.rs](../src-tauri/src/ai/secrets/tests.rs) |
| Formatowanie i Clippy | `cargo fmt --check` oraz `cargo clippy --locked --offline --all-targets -- -D warnings` | **0 błędów, 0 ostrzeżeń** | Czysta kompilacja wszystkich celów z `png 0.18.1` i `zune-jpeg 0.5.15` |
| Budowa frontendu (TS + Vite) | `pnpm build` (`tsc && vite build`) | **PASS** (522 ms) | Brak regresji UI/TypeScript |

### Nowe dowody regresji v8.1 (R01–R04)

- **R01 (JPEG):** test `image_validator_enforces_full_jpeg_progressive_and_png_crc_idat_and_sanitization` w [provider/tests.rs](../src-tauri/src/ai/provider/tests.rs) potwierdza pełne dekodowanie poprawnego 16×16 baseline JPEG oraz 10-skanowego **progressive JPEG** (z byte-stuffingiem `0xFF 0x00`), odrzucenie segmentu `COM` wstrzykniętego **po ostatnim `SOS` przed `EOI`**, bezpieczne przekodowanie takiego progresywnego JPEG do czystego PNG przez `Image::prepare_from_untrusted` bez śladu komentarza, odrzucenie bajtów doklejonych po `EOI` oraz odrzucenie spreparowanego JPEG z fałszywą entropią.
- **R02 (PNG):** ten sam test potwierdza odrzucenie PNG z odwróconym 1 bitem CRC-32, PNG bez chunka `IDAT`, PNG z bajtami po `IEND`, odrzucenie ważnego CRC chunka `tEXt` przez `from_prepared` oraz bezpieczne usunięcie `tEXt` przez `prepare_from_untrusted` przy zachowaniu wymiarów 960×720. Dodano także odrzucenie APNG (`acTL`/`fcTL`/`fdAT`).
- **R03 (SQLite + `ActiveGuard`):** test `final_sqlite_write_failure_marks_interrupted_cleans_active_and_preserves_budget` w [chat/tests.rs](../src-tauri/src/ai/chat/tests.rs) potwierdza: (1) błąd zapisu `status = 'complete'` oznacza `interrupted (storage)`, zwalnia `gate.active`, zachowuje rezerwację budżetu bez ponowienia; (2) błąd `release()` przy anulowaniu przed startem cofa transakcję, utrzymuje pełną spójność `gate.remaining` z `ai_sessions.debited` i oznacza `interrupted (storage)`; (3) całkowita blokada `UPDATE` dla czatu i OCR zwalnia `gate.active`, utrzymuje rezerwację i po restarcie (`Profile::open`) odzyskuje obie próby jako `interrupted (processLost)` bez zwolnienia budżetu.
- **R04 (Secret Service):** [run-private-keyring-test.sh](../tools/secrets/run-private-keyring-test.sh) pomyślnie przeszedł Etap 1 na prywatnym `dbus-daemon` (`HOME`/`XDG_*` w `/tmp/mathnotes-t24.*`) i jawnie zwrócił kod `2` (BLOCKED) dla Etapu 2, ponieważ na hoście nie ma `gnome-keyring-daemon`, a `ksecretd` wymaga interaktywnego promptu GUI. **Pominięty test Etapu 2 nie jest oznaczony jako zaliczony.**

## Historyczne dowody odebranego zakresu · v7

Pełne wyniki prób desktopowych, przeglądarkowych, izolacji LaTeX, eksportu `.tex` i prototypu OCR z v7 zachowano w [docs/V7_REPORT.md](../docs/V7_REPORT.md#wznowienie-v7--12-grudnia-2026-r). Otwarte pozostają odbiór Ubuntu 24.04, natywne próby Windows, redystrybucja bundla LaTeX oraz ocena jakości rzeczywistego OCR.
