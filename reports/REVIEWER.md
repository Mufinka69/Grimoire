# Niezależna recenzja v7

Zestawienie istniejącej recenzji v7. Ponowny przegląd wykonał GPT‑6.2 Astra. Przy przekazaniu do GitHub wykorzystano wyniki tego przeglądu.

| Zakres | Ustalenie i dowód poprawki |
|---|---|
| T14/T15 | Poprawiono rozróżnienie odmowy izolacji i błędu źródła, obsługę wielowierszowego dokumentu i anulowanie po publikacji PDF. [Adapter Arch](../src-tauri/src/latex/arch.rs) · [Regresja edytora](../tests/editor/flow.mjs) |
| T18/T19/T21 | Zweryfikowano odtworzenie strony w WebKitGTK i trwałość kotwic. Poprawiono wyścig wznowienia indeksu z końcowym odczytem stanu. [Próba natywna](../tests/desktop/reader_flow.py) · [Regresja czytnika](../tests/pdf/flow.mjs) |
| Eksport | Ponowna kontrola katalogu po publikacji wykrywa zaobserwowaną zmianę ścieżki. Test wymiany sprawdza zachowanie obu wersji. [Próby Rust](../src-tauri/src/tex_export/linux/tests.rs) |
| OCR | Zweryfikowano lokalną ścieżkę i jawne pochodzenie deterministycznej transkrypcji. Próba jakości rozpoznawania pozostaje otwarta. [Scenariusz](../tests/ocr/check.mjs) |

Właściciel odebrał czytnik, eksport, lokalny skład Arch i prototyp OCR w granicach udokumentowanych prób. Szczegóły, wagi i dowody obu przebiegów są w raporcie źródłowym. [Recenzja v7](../docs/V7_REVIEW.md) · [Wyniki prób](TEST_RESULTS.md)
