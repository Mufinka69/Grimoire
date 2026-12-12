# Wyniki prób v7

Wyniki pochodzą z prób v7 na Arch Linux x86_64. Przeniesienie przekazania na GitHub wykorzystuje te dowody.

| Próba | Wynik i dowód |
|---|---|
| Budowa i Rust | Obie budowy Tauri `--no-bundle`, format i Clippy przeszły. Zaliczone 36 testów zwykłej konfiguracji, 37 z `local-latex` oraz oddzielnie jeden test z rzeczywistym profilem. [Raport](../docs/V7_REPORT.md#wznowienie-v7--12-grudnia-2026-r) |
| Czytnik i edytor | Firefox oraz natywny WebKitGTK przeszły scenariusze z restartem i trwałymi danymi. Czytnik sprawdzono także na 500-stronicowym PDF bez sieci. [Czytnik](../tests/desktop/reader_flow.py) · [Edytor](../tests/desktop/editor_flow.py) · [Firefox](../tests/browser/workspace.mjs) |
| Izolacja i skład | Odtworzono przypięty Tectonic. Przeszły kontrole plików, sieci, czasu, pamięci, tmpfs i anulowania. PDF korpusu powstały bez wywołań IP. [Korpus](../tools/latex-pl-en/check.py) · [Procedura Arch](../docs/LATEX_ARCH_LOCAL.md) |
| Eksport i OCR | GTK potwierdził zapis UTF‑8, odmowę i potwierdzenie podmiany oraz eksport ręcznej korekty. Firefox potwierdził zero wywołań `fetch` w teście prototypu. [GTK](../tests/desktop/tex_flow.py) · [Firefox](../tests/ocr/check.mjs) |
| IPC i CSP | W pierwszym przebiegu v7 wydaniowy webview uzyskał `PASS P1`. [Scenariusz](../tests/desktop/run-probe.py) · [Wynik](../docs/V7_REPORT.md#dowody-i-ograniczenia) |

Próby instalacyjne Ubuntu, natywne próby Windows i pomiar rzeczywistej jakości OCR pozostają otwarte. [Blokady wydania](../docs/V7_REPORT.md#blokady-wydania)
