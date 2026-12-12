# MathNotes · v8

Odebrany zakres v7 jest na `master`. Obejmuje czytnik T18/T19/T21, eksport `.tex`, lokalny wariant deweloperski Arch T06/T14/T15 i lokalny prototyp OCR. [Decyzja](docs/DECISIONS.md#odbiór-v7-i-rozpoczęcie-p4) · [Dowody v7](reports/TEST_RESULTS.md)

Właściciel zatwierdził rozpoczęcie P4. Na gałęzi `review/v8` zacznij od T22, T23, T24, T25 i T40 na danych syntetycznych. Użyj zerowego budżetu rzeczywistych zapytań API. Przygotuj też kontrakt OCR na autoryzowanych obrazach i procedurę uruchamiania istniejącego profilu LaTeX na Arch. [Zadania](docs/TASKS.md)

Skrypt uruchomienia lokalnego składu jest dostępny na gałęzi v8. `--check` przeszedł na przypiętym profilu i odrzucił starsze binarium. [Procedura](docs/LATEX_ARCH_LOCAL.md#przygotowanie-deweloperskie)

Otwarte pozostają warunki redystrybucji kompilatora, odbiór Ubuntu i Windows oraz pomiar jakości rzeczywistego OCR.
