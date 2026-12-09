# Zebranie odręcznych próbek OCR

T07 obejmuje 24 niezależne kartki z fikcyjną treścią, zapisane przez co najmniej trzy osoby. Zatwierdzone progi są wartościami wyjściowymi. Porównanie modeli wymaga zamrożonych fotografii, odbioru adnotacji i osobnej decyzji O03 o zakresie i budżecie. Do tego czasu próba działa lokalnie przy zerowym transferze do dostawców i zerowym wydatku. [Protokół i progi](OCR_EVALUATION.md)

## Uczestnik

1. Przyjmij od operatora identyfikator od `a` do `c` i zestaw kart. Przepisz każdą kartę osobno na matowy papier, własnym pismem, ciemnym długopisem. Zachowaj błędne równości, przekreślenia, ułożenie indeksów i wzorów, polskie znaki i kolejność. Zapisuj wyłącznie fikcyjną treść karty. Użyj identyfikatorów w nazwie pliku, poza kadrem. [Materiał do przepisania](OCR_CARDS.md)
2. Sfotografuj jedną kartkę na plik. Dla zwykłego ujęcia połóż kartkę na czystym tle, oświetl ją równomiernie i trzymaj aparat równolegle. Cały zapis ma się zmieścić w czytelnym kadrze. Użyj lokalnej aplikacji aparatu i wyłącz synchronizację folderu z próbkami. Zachowaj tylko materiał syntetyczny, bez twarzy, podpisów, dokumentów, otoczenia umożliwiającego identyfikację i danych lokalizacji.
3. Na wskazanych kartach zastosuj dokładnie jedno utrudnienie z tabeli. Przy obrocie przechyl kadr lekko o około 10°. Przy cieniu skieruj cień na część kartki, tak aby tekst pozostał czytelny. Przy rozmyciu lekko przesuń telefon podczas ujęcia. Przy zasłonięciu lub obcięciu postępuj według instrukcji z kart. Przekaż operatorowi po jednym ujęciu na kartę przez lokalny nośnik lub uzgodniony kanał lokalny. Nazwij pliki identyfikatorami kart, np. `r01.jpg`.

| Uczestnik | Karty rozwojowe | Karty ślepe |
|---|---|---|
| a | r01, r04, r07 | s01, s04, s07, s10, s13 |
| b | r02, r05, r08 | s02, s05, s08, s11, s14 |
| c | r03, r06 | s03, s06, s09, s12, s15, s16 |

| Utrudnienie | Karty |
|---|---|
| Obrót | r02, s03, s15 |
| Cień | r03, s06 |
| Lekkie rozmycie | r05, s12 |
| Zasłonięcie fragmentu | r08, s07, s13, s16 |
| Obcięcie fragmentu przy krawędzi | s11 |

## Operator i adnotatorzy

1. Utwórz prywatny katalog roboczy poza repozytorium i synchronizacją chmurową. Sprawdź każdy kadr i jego zgodność z przydziałem. Przekonwertuj lokalnie wybrane oryginały na PNG RGB lub w skali szarości, zastosuj orientację przed eksportem i usuń metadane. Przykład lokalnego eksportu z ImageMagick, jeśli jest już dostępny: `magick r01.jpg -auto-orient -strip -orient Undefined -define png:exclude-chunks=all PNG24:images/r01.png`. Zapisz wymiary, wylicz sumy SHA-256 i obejrzyj gotowe PNG. Piksele gotowego obrazu są wejściem adnotacji i ewentualnego porównania.
2. Rozdziel dostęp dwóch adnotatorów. Każdy dostaje gotowe kadry bez materiału do przepisania, odpowiedzi drugiej osoby, kluczy i jakichkolwiek wyników modeli. Zapisuje widoczny tekst i LaTeX jako bloki w kolejności czytania. Oznacza przekreślenia i błędy autora na czytelnych wzorach. Dla nieczytelnej części wpisuje `[?]` w treści i niewielki prostokąt wokół faktycznego obszaru nieczytelności w układzie o początku w lewym górnym rogu. Przy obciętym brzegu oznacza widoczny obszar urwanego zapisu, gdy da się go wskazać. Gdy zasłonięty obszar obejmuje słowo z protokołu, przepisuje tylko widoczne znaki. Co najmniej jeden lokalizowalny przykład niepewności musi znaleźć się w każdym podzbiorze.
3. Trzecia osoba lub wspólna sesja rozstrzyga rozbieżności, zanim ktokolwiek uruchomi porównanie. Zachowaj oba pierwotne pliki i rozstrzygnięcie każdego sporu. Na próbkach `r04`, `s04`, `s09` i `s14` sprawdź zachowanie celowo błędnej równości. Uzgodnij tylko warianty typograficzne zachowujące treść i notację, np. `\dfrac` dla piętrowego `\frac`. Przypadkowe odstępstwo uczestnika zanotuj jako cechę fotografii. Powtórz ujęcie lub przepisanie jeszcze przed zamrożeniem, jeśli zmienia zakres i próg próby, np. przez brak błędnej równości lub zupełnie nieczytelną stronę.
4. Zapisz dane według formatu poniżej, uruchom walidację, a potem przekaż drugiej osobie sumę manifestu i komplet plików do odtworzenia. Po odbiorze zamroź manifest i pliki. Każda zmiana któregokolwiek kadru lub adnotacji wymaga nowej wersji. Trzymaj kadry oraz klucze ślepego podzbioru poza repozytorium i poza strojeniem. Treść kart jest publicznym materiałem kontrolnym, a rzeczywiste kadry, odstępstwa pisma i adnotacje pozostają prywatne. Operator nie dołącza kart ani adnotacji do wejścia modelu.
5. Zatrzymaj pracę po lokalnym odbiorze, dopóki właściciel nie zatwierdzi zakresu i budżetu O03. Po takiej decyzji zapisz parametry ustalone na zbiorze rozwojowym i wczytaj ślepą część. Każdą z 16 odpowiedzi każdego kandydata licz raz. `s01`, `s02`, `s03` i `s04` przewidziano na ręczny pomiar korekty oraz dodatkowy przebieg, jeśli zostanie zatwierdzony. Osoby oceniające otrzymują zanonimizowane odpowiedzi i zamrożoną referencję. Raportuj liczniki, mianowniki, błędy krytyczne, korekty, opóźnienie i koszty zgodnie z protokołem. Przy braku zdjęć lub zgody jakość modeli ma status **niezweryfikowana**.

## Format przekazania

W prywatnym katalogu umieść `manifest.json`, `images/<id>.png`, `adnotacje/pierwsza.json`, `adnotacje/druga.json` i `adnotacje/uzgodniona.json`. Każdy plik adnotacji to obiekt, którego kluczami są identyfikatory wszystkich 24 zdjęć. Wartość dla zdjęcia zawiera tablice `blocks` i `uncertainties`; w pliku uzgodnionym dodatkowo użyj `adjudication`, aby uzasadnić każdą rozbieżność. W bloku matematycznym można zapisać `typographicAlternatives` oraz `authorError: true`. Każdy prostokąt to obiekt z całkowitymi polami `x`, `y`, `width` i `height`, w pikselach gotowego kadru.

```json
{
  "blocks": [
    {"kind": "text", "content": "Obliczam wartość dla małego indeksu."},
    {"kind": "math", "content": "2^3=6", "authorError": true},
    {"kind": "text", "content": "Tę równość zapisuję w brudnopisie."}
  ],
  "uncertainties": []
}
```

W manifeście wpisz wersję oraz tablicę `samples` z wierszami `id`, `participant`, `split` (`development` albo `heldout`), `width`, `height`, `sha256`. Obiekt `annotations` zawiera klucze `first`, `second`, `final` z sumami SHA-256 trzech powyższych plików. Operator liczy sumy gotowych plików za pomocą `sha256sum`, a po walidacji zachowuje także sumę manifestu.

```bash
python tools/ocr/validate_capture.py /ścieżka/do/katalogu
sha256sum /ścieżka/do/katalogu/manifest.json
python tools/ocr/rehearse.py
```

Walidator zbioru działa offline w standardowym Pythonie. Sprawdza przydział, sumy SHA-256, wymiary i strukturę PNG, kompletność trzech adnotacji, granice prostokątów, uzasadnienia rozbieżności oraz obecność przykładów krytycznych i nieczytelnych. Druga osoba ręcznie sprawdza jeszcze odpowiedniość zapisu do pikseli, brak danych identyfikacyjnych, niezależność adnotatorów i jakość oznaczeń. Lokalna próba punktacji wykorzystuje osobny zestaw stylizowany v0.1.0.
