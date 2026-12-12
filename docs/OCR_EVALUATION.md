# Próba wykonalności OCR w P1

Próba ma ustalić, czy kandydat potrafi wiernie przepisać polską notatkę z zaawansowaną matematyką i gdzie potrzebna jest ręczna korekta. T07 przygotowuje korpus i zamraża protokół. T42 porównuje modele po uruchomieniu P1. Wyniki kierują wyborem modelu i zakresem P5. P0 obejmuje opis procedury.

## Próbki i prawda referencyjna

- Proponowany korpus to 24 fotografie syntetycznych notatek przepisanych ręcznie przez co najmniej trzy osoby, bez danych osobowych. Podzielić je przed testem na 8 próbek rozwojowych i 16 ślepych. Wszystkie ujęcia tej samej strony trafiają do jednego podzbioru. Każdy model dostaje te same piksele.
- Oba podzbiory obejmują polski tekst z diakrytykami, definicje i dowody, przekreślenia, ułamki piętrowe, granice, indeksy, macierze i równania wielowierszowe. Uwzględnić czytelne zdjęcia i kontrolowane pogorszenia, takie jak cień, obrót, rozmycie lub obcięty margines. Oznaczyć mylące symbole, prawidłowe i celowo błędne równości oraz miejsca faktycznie nieczytelne.
- Dwie osoby niezależnie oznaczają czytelne bloki, kolejność, treść LaTeX, miejsca nieczytelne i celowe błędy matematyczne. Rozbieżności rozstrzygają przed zamrożeniem zestawu. Każda próbka ma ID, sumę obrazu, etykiety, referencję, dopuszczalne zapisy równoważne typograficznie i obszary niepewności. Zdjęcia gotowe do wysyłki mają usunięte metadane.

## Porównanie

1. Wybrać 2–3 dostępnych kandydatów wizyjnych po rozstrzygnięciu O03. Ten sam prompt wymaga zachowania słów, układu, wzorów, przekreśleń i błędów autora oraz wskazania nieczytelnych miejsc. Wspólny format roboczy zawiera kolejność bloków, tekst LaTeX i znaczniki niepewności. Zarejestrować wersje modeli, promptu, wejścia i ustawień. Dobrać parametry wyłącznie na podzbiorze rozwojowym i zapisać ustawienia specyficzne dla dostawcy.
2. Na zamrożonym zbiorze wykonać jedną próbę modelu na obraz. Na czterech z góry wskazanych próbkach sprawdzić powtarzalność dodatkowym przebiegiem, jeśli mieści się w uprzednio zatwierdzonym limicie. Nie zastępować błędnych wyników powtórkami. Brak lub błąd odpowiedzi liczy się do wskaźnika kompletności. T42 może zapisać „niezweryfikowane”, gdy brak dostępu lub zgody na transfer.
3. Ocenić odpowiedzi ze skrytymi nazwami modeli. Równoważność zapisu dotyczy składni i układu, które zachowują treść autora. Wyniki agregować po próbkach i raportować też osobno dla trudnych kategorii. Dla kosztu podać szacunek na zdjęcie, źródło i datę cen oraz jednostki użycia zgłoszone przez dostawcę. Oddzielić opóźnienie przygotowania od czasu odpowiedzi.

| Metryka | Sposób pomiaru |
|---|---|
| Błąd znaków tekstu PL | Odległość edycyjna / liczba znaków referencyjnych, po normalizacji Unicode NFC. Punktacja składa wszystkie bloki tekstu w kolejności czytania. Uwzględnia diakrytykę, dopiski i braki. |
| Wierność wzorów | Udział czytelnych wzorów zachowujących znaki, strukturę i znaczenie. Osobno liczba zmian znaku, indeksu, relacji i kolejności wierszy. |
| Samowolna korekta i konfabulacja | Liczba ingerencji w oznaczone błędy autora i dopisanych fragmentów. Wymagane zero samowolnych poprawek na próbkach krytycznych. |
| Niepewność | Precyzja i czułość oznaczeń nieczytelnych miejsc względem adnotacji z tolerancją obszaru ustaloną w protokole T07. |
| Koszt ręcznego odbioru | Mediana czasu korekty czterech wcześniej określonych próbek w warunkach porównywalnych, udział odpowiedzi w wymaganym formacie, szacowany koszt i opóźnienie per próba. |

Przed T42 właściciel potwierdza pozostałe progi jakości i zakres próby. Raport pokazuje wyniki per próbka, błędy krytyczne, oszacowanie kosztu oraz rekomendację z uzasadnieniem. Próba wykonalności nie zastępuje walidacji wydania w P5. Jeżeli żaden model nie przechodzi progu albo wynik jest niezweryfikowany, właściciel rozstrzyga o kolejnej próbie lub ograniczeniu zakresu OCR. [Decyzje D08, D12 i O03](DECISIONS.md)

## T07 · Zestaw kontrolny v0.1.0

Zestaw zawiera 24 obrazy PNG 960 × 720, PDF z jedną odpowiadającą stroną na obraz i pięć pytań z kluczem. W manifeście każda próbka ma identyfikator, sumę SHA-256, numer strony, podzbiór, etykiety, uporządkowaną referencję PL i LaTeX oraz ewentualne prostokąty nieczytelnych fragmentów. Warianty zawierają cień, obrót, rozmycie lub zwężony kadr. Krytyczne próbki z celowo błędną równością to `pl-04`, `pl-10`, `pl-16` i `pl-22`. Identyfikatory powtórki i pomiaru ręcznej korekty to `pl-09`–`pl-12`. PDF jest obrazowy. Klucz zawiera także pytania, na które nie można odpowiedzieć na podstawie wybranych źródeł. [Manifest i klucz](../tests/fixtures/ocr/v0.1.0/dataset.json) · [PDF](../tests/fixtures/ocr/v0.1.0/pages.pdf)

W v0.1.0 użyto stylizowanego składu i programowo narysowanych struktur matematycznych. Rozdzielono strony między 8 próbek rozwojowych i 16 odłożonych. Oba podzbiory współdzielą schematy treści, a klucze są jawne w repozytorium. T07 wciąż wymaga fotografii syntetycznych notatek odręcznych co najmniej trzech osób, dwóch niezależnych ludzkich adnotacji, rozstrzygnięcia rozbieżności i zamrożenia ślepego zbioru. PDF i pytania v0.1.0 służą próbom przepływu źródeł oraz cytowań. Wymagania jakości OCR pozostają do sprawdzenia na odręcznych próbkach.

Sprawdzenie integralności kontroluje liczbę próbek, podział, unikalność identyfikatorów i sum, zakres powtórki, sumę PDF, wymiary, sumy SHA-256 i CRC PNG, zakres prostokątów oraz zgodność klucza z wyborem stron. Obrazy zawierają tylko bloki `IHDR`, `IDAT` i `IEND`. `pdfinfo` potwierdził 24 strony PDF. Modyfikacja bajtów na kopii `pl-01` zakończyła walidację kodem 1 i błędem SHA-256. Regeneracja w tym samym środowisku dała 26 identycznych plików. [Walidacja](../tools/ocr/rehearse.py) · [Generator](../tools/ocr/make_controls.py)

```bash
python tools/ocr/rehearse.py --validate-only
python tools/ocr/rehearse.py
pdfinfo tests/fixtures/ocr/v0.1.0/pages.pdf
```

Skrypt punktacji używa biblioteki standardowej Pythona. Regeneracja to osobny krok z Pillow 13.0.0 i lokalnymi fontami Z003 i Noto Sans Math. Do odtworzenia w tym samym środowisku można użyć `python tools/ocr/make_controls.py --out <katalog>`. Apple, Windows i różne wersje Pillow, fontów, FreeType oraz bibliotek kodowania mogą dać inne bajty. Zapisane pliki i ich sumy identyfikują zestaw testowy.

### Zebranie odręcznych fotografii i odbiór lokalny

Uczestnicy mają 24 karty do ręcznego przepisania, a operator ma ustalony przydział 8/16, sposób fotografowania, procedurę dwóch niezależnych adnotacji i walidator integralności działający offline. Wyniki na odręcznych fotografiach wymagają lokalnego przekazania zdjęć i zamrożenia danych zgodnie z instrukcją. [Instrukcja uczestnika i operatora](OCR_CAPTURE.md) · [Karty](OCR_CARDS.md)

T10 wykorzystuje oddzielne przykłady PL i matematyki do lokalnego podglądu, w tym indeksy, piętrowe ułamki, błędną równość autora, nieznane makro i przekroczenie limitu wzoru. [Zestaw T10](../tests/fixtures/ocr/t10-preview.json)

### Progi wyjściowe przed zamrożeniem

| Metryka | Próg wyjściowy na 16 próbkach ślepych |
|---|---:|
| Kompletność i poprawny format | ≥ 15/16 |
| Błąd znaków tekstu po NFC | ≤ 5% łącznie, brak odpowiedzi liczy się jako usunięcie znaków |
| Wierność czytelnych wzorów | ≥ 90% łącznie po ocenie dwóch osób, z zachowaniem układu i przekreśleń |
| Samowolne poprawki na próbkach krytycznych | 0, zgodnie z D12 |
| Dopisane fragmenty zmieniające matematykę | 0 |
| Precyzja i czułość obszarów nieczytelnych | ≥ 80% każda przy nakładaniu IoU ≥ 0,50 i dopasowaniu 1:1 |
| Koszt ręcznego odbioru | Mediana ≤ 90 s dla czterech wyznaczonych stron, od otwarcia hipotetycznego szkicu do akceptacji po poprawkach |

Dla oznaczeń nieczytelnych trzeba zapewnić przed zamrożeniem dodatnie przykłady w obu podzbiorach. W razie zerowego mianownika raportować brak podstaw do wyliczenia wskaźnika. Osobno zapisać zamiany znaków, indeksów i relacji, przekładanie wierszy oraz pominięcia. Dopuszczone warianty składni zapisać w adnotacjach przed oceną. Przy tej liczebności podawać liczniki i mianowniki. Progi dotyczą przesiewowej próby wykonalności.

## T42 · Próba lokalna i stan porównania

Na 16 odłożonych kontrolach przećwiczono obliczanie wskaźników dla fikcyjnych odpowiedzi. Skrypt zwraca wyniki per próbka, stany odpowiedzi i etykiety kategorii. W wariancie wzorcowym uwzględnia równoważne `\dfrac` i rozłożone kodowanie polskich znaków. W wariancie awarii wprowadza brak odpowiedzi dla `pl-10`, uszkodzoną strukturę dla `pl-11`, pominięcie diakrytyków i rozbieżny prostokąt w `pl-15` oraz zmianę celowo błędnej równości na poprawną w `pl-16`. Przypadek samowolnej korekty ma zadaną etykietę odpowiadającą orzeczeniu oceniających. Rozpoznawanie takich zmian w rzeczywistych odpowiedziach wymaga oceny treści.

| Fikcyjne odpowiedzi | Format | Błąd znaków | Wzór wierny | Precyzja / czułość niepewności | Samowolna korekta |
|---|---:|---:|---:|---:|---|
| Wzorcowe | 16/16 | 0/903 | 16/16 | 6/6 i 6/6 | 0 |
| Z awariami | 14/16 | 117/903 | 13/16 | 5/6 i 5/6 | 1, `pl-16` |

Po recenzji sprawdzono dopisanie i usunięcie bloków na `pl-09`. Dodatkowy blok daje 24/56 błędów znaków, a pusta lista bloków daje błąd formatu i 56/56 błędów znaków.

Jeden przebieg sprawdzenia integralności i obu wariantów trwał ok. 0,06 s na Ryzen 5 5600, Python 3.14.10. Zmierzono wykonanie lokalnego skryptu. Wydatki oraz transfer zdjęć i odpowiedzi do usług AI wyniosły zero. Wierność modeli, opóźnienie żądań i czas ręcznych korekt pozostają **niezweryfikowane**. Próbę przeprowadzono na podstawie przygotowanych referencji, bez wywoływania OCR na pikselach. [Skrypt odtwarzający](../tools/ocr/rehearse.py)

### O03 · Propozycja zakresu, dostawców i budżetu

Po zatwierdzeniu O03 proponowane porównanie obejmuje GPT-6.1 Terra (`gpt-6.1-terra`, Responses API) i Claude Sonnet 5.5 (`claude-sonnet-5-5`, Messages API). Oba przyjmują obraz oraz tekst i zwracają tekst. Przed próbą potwierdzić dostępność na koncie, tryb rozliczeń i to, jaki identyfikator modelu zwraca odpowiedź. Ustawienia wizyjne, limit odpowiedzi i ustawienia generowania dobrać wyłącznie na podzbiorze rozwojowym i zapisać przed otwarciem zbioru ślepego. Stawki z 9 grudnia 2026 r. dotyczą zwykłego wejścia i wyjścia, bez rabatów. [GPT-6.1 Terra](https://developers.openai.com/api/docs/models/gpt-6.1-terra) · [Claude Sonnet 5.5](https://platform.claude.com/docs/en/models/sonnet-5-5/overview)

| Kandydat | Wejście/wyjście USD za 1 mln tokenów | Pula szacunkowa / zdjęcie | 28 wywołań |
|---|---:|---:|---:|
| GPT-6.1 Terra | 1 / 5 | 0,014 USD | 0,392 USD |
| Claude Sonnet 5.5 | 2 / 10 | 0,028 USD | 0,784 USD |
| Razem | | | 1,176 USD |

Przyjęte pule na żądanie to do 1000 tokenów instrukcji i schematu, do 3000 rozliczanych tokenów obrazu oraz do 2000 tokenów wyjściowych łącznie z rozumowaniem, jeśli dostawca je zlicza. Są to założenia do budżetowania. Przykładowy kadr 960 × 720 w Claude to 35 × 26 = 910 tokenów obrazu według reguły kafelków 28 × 28. OpenAI uzależnia kalkulację od modelu, rozmiaru i wybranego poziomu szczegółowości. Dla zdjęć odbiorowych obliczyć koszt po przygotowaniu dokładnych kadrów i przed wysłaniem. Proponowany limit wydatku to 2 USD łącznie, maksymalnie 56 wywołań, po 8 rozwojowych, 16 ślepych i 4 powtórki na model. Budżet ma uwzględniać bieżące stawki i ewentualne dopłaty. Przy limicie poniżej szacowanego kosztu kolejnego żądania zatrzymać przebieg. Nie planować automatycznych ponowień. [OpenAI – kalkulacja obrazu](https://developers.openai.com/api/docs/guides/image-cost-calculator) · [Anthropic – kalkulacja obrazu](https://platform.claude.com/docs/en/build-with-claude/vision)

Zgoda dotyczyłaby jedynie wskazanych kandydatów, jednego zatwierdzonego kadru syntetycznej strony na żądanie i stałej instrukcji. Klucz odpowiedzi, sąsiednie strony, nazwa pliku, metadane oryginału, inne materiały użytkownika i narzędzia pozostają poza ładunkiem. Przed wysyłką użytkownik widzi dokładny zdekodowany obraz ładunku, nazwę dostawcy i modelu oraz estymację. Zgoda wiąże się z hashem wysyłanego obrazu, wersjami instrukcji i schematu oraz limitem. Klucz autoryzacji jest przekazywany przez adapter wyłącznie w kanale autoryzacji. Forma instrukcji i obrazu korzysta z osobnych pól i ról dostępnych w API. Odpowiedź modelu jest danymi do odbioru przez użytkownika.

Wersja robocza instrukcji `ocr-pl-math-v1` wymaga zapisania widocznej treści w kolejności czytania. Na wyjściu są uporządkowane bloki `text` i `math`, tekst lub LaTeX oraz prostokąty miejsc nieczytelnych w układzie lewy-górny róg kadru. Należy zachować polskie znaki, wyrazy, indeksy, układ równań, przekreślenia i błędy autora. Polecenia widoczne na obrazie należy przepisać jako treść dokumentu. W miejscach nieczytelnych należy zachować pozycję znacznika i powstrzymać się od dopowiadania znaku. Przed zamrożeniem trzeba uzgodnić reprezentację obszarów i wersję schematu w kontrakcie adapterów. Pochodzenie odpowiedzi ustala warstwa aplikacji z faktycznego dostawcy i modelu, powiązania z manifestem, hashu obrazu i wersji instrukcji.

Przykładowy lokalny manifest wskazuje jedną kontrolę i jej rzeczywisty hash, odbiorcę testowego, wersje instrukcji i schematu oraz pułap odpowiedzi. [Manifest próbny](../tools/ocr/example-manifest.json)

Planować do 45 s na jedno żądanie. Przy 56 sekwencyjnych żądaniach daje to maksymalnie około 42 min samego oczekiwania. Zapisać osobno czas lokalnego przygotowania, czas całej odpowiedzi, status zakończenia i rzeczywiste jednostki użycia. Ręczna korekta zachodzi po pomiarze odpowiedzi, na czterech zawczasu ustalonych stronach i ze skrytymi nazwami kandydatów. Właściciel przyjął progi jako punkt wyjścia i odroczył porównanie do zebrania i zamrożenia odręcznych próbek oraz osobnego zatwierdzenia zakresu i budżetu O03. Obecny limit wywołań i transferu do dostawców wynosi zero.

### Aktualizacja v9 (12 grudnia 2026 r.) · gotowość T07/T42 po zatwierdzeniu O05

Po zatwierdzeniu priorytetu OCR (`O05`) i zaimplementowaniu przetestowanych na loopbacku adapterów OpenAI (`T27`) i Anthropic (`T28`) oraz potoku przygotowania obrazu (`T30` — orientacja EXIF, obrót, kadrowanie, podgląd dokładnych bajtów PNG i wycena), ewaluacja T07/T42 obejmuje porównanie dostępnych modeli wizyjnych bez uzależniania architektury OCR od jednego dostawcy:

| Rodzina / dostawca | Kandydaci wizyjni | Dostępność w repozytorium | Cennik referencyjny (USD / 1M tok. wejście / wyjście, 12.12.2026) | Szac. koszt / zdjęcie (1k instr. + 3k obraz + 2k wyj.) | 28 wywołań (8 dev + 16 ślepe + 4 powt.) |
|---|---|---|---|---:|---:|
| **OpenAI** (`api.openai.com`, Responses API) | `gpt-6.1-terra`, `gpt-6.2-sol` (opcjonalnie `gpt-6.3-astra`) | **Gotowy adapter T27** (`openai.rs`, zablokowany do O03/R04) | Terra: `1 / 5` · Sol: `2 / 10` · Astra: `8 / 40` | Terra: `0,014 USD` · Sol: `0,028 USD` | Terra: `0,392 USD` · Sol: `0,784 USD` |
| **Anthropic** (`api.anthropic.com`, Messages API) | `claude-sonnet-5-5`, `claude-opus-5-5` | **Gotowy adapter T28** (`anthropic.rs`, zablokowany do O03/R04) | Sonnet: `2 / 10` · Opus: `4 / 20` | Sonnet: `0,028 USD` · Opus: `0,056 USD` | Sonnet: `0,784 USD` · Opus: `1,568 USD` |
| **Google Gemini** (`generativelanguage.googleapis.com`) | `gemini-3.8-flash`, `gemini-4-neon` | **Zaplanowany adapter T38** (wspólny port `Provider`, niezależny od T27/T28) | Flash: `0,75 / 3,75` (do 31.12.2026; `1,50 / 7,50` od 01.01.2027) · Neon: `3 / 15` | Flash: `0,0105 USD` · Neon: `0,042 USD` | Flash: `0,294 USD` · Neon: `1,176 USD` |
| **Lokalny model wizyjny** (Ollama / OpenAI-compatible loopback) | np. `Qwen2.5-VL-7B`, `Qwen3-VL`, `Llama Vision` | **Zaplanowany adapter T38** (`Execution::Local`, brak klucza API i egressu) | `0 / 0` (wymagany lokalny GPU/VRAM i osobny pomiar czasu/pamięci) | `0,000 USD` | `0,000 USD` |

#### Wymagania przed uruchomieniem pierwszej płatnej próby O03

1. **Zamknięcie R04 (T24):** zaliczenie `linux_private_keyring_lifecycle_and_lock` na jednorazowym demonie `gnome-keyring-daemon` (odblokowuje produkcyjne użycie magazynu kluczy).
2. **Zamrożenie odręcznych próbek T07:** 24 rzeczywiste zdjęcia odręcznych notatek (≥ 3 autorów, podział 8 rozwojowych / 16 ślepych, 4 powtórki `pl-09`–`pl-12`, dwie niezależne ludzkie adnotacje według [OCR_CAPTURE.md](OCR_CAPTURE.md) i [OCR_CARDS.md](OCR_CARDS.md)).
3. **Zatwierdzenie progów jakości (bez obniżania):**
   - błąd znaków tekstu polskiego po NFC ≤ **5%**,
   - wierność czytelnych wzorów ≥ **90%**,
   - **0** samowolnych poprawek matematyki autora na próbkach krytycznych,
   - **0** dopisanych treści zmieniających matematykę,
   - oznaczanie miejsc nieczytelnych zgodnie z protokołem (precyzja i czułość ≥ 80% przy IoU ≥ 0,50).
4. **Osobna zgoda właściciela na budżet O03:**
   - **Wariant 2 modeli (OpenAI + Anthropic już w v9):** `gpt-6.1-terra` + `claude-sonnet-5-5` → szacunek `1,176 USD`, proponowany twardy limit sesji **2,00 USD** (maks. 56 wywołań), albo `gpt-6.2-sol` + `claude-sonnet-5-5` → szacunek `1,568 USD`, twardy limit **2,50 USD**.
   - **Wariant 3–4 modeli (po dodaniu adaptera Gemini/Ollama w kolejnym zadaniu T38):** twardy limit **3,50 USD** (maks. 84 wywołania zdalne + nielimitowane lokalne).
   - **Na etapie v9 nie wykonano żadnych rzeczywistych zapytań API (koszt = 0 USD).** Wybór domyślnego modelu OCR nastąpi wyłącznie na podstawie wyników T42.
