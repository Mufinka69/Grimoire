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

### Aktualizacja v9.1 (12 grudnia 2026 r.) · gotowość T07/T42 dla 4 dostawców po T27/T28/T38a/T38b i R05–R09

W ramach `v9.1` wszystkie cztery rodziny dostawców są zaimplementowane za wspólnym portem `Provider` (OpenAI `T27`, Anthropic `T28`, Google Gemini `T38a`, lokalny Ollama `T38b`), zaliczono rzeczywisty test magazynu sekretów (`R05` na `gnome-keyring`) i poprawiono rozliczanie kosztów bez podwójnego naliczania tokenów obrazu (`R07`). **Nie wykonano żadnych płatnych zapytań API ani rzeczywistych testów na prywatnych notatkach — wybór ostatecznego modelu nastąpi wyłącznie po pomiarach T42 na zamrożonym korpusie odręcznym T07.**

#### Kandydaci i model tokenizacji obrazów (kadr referencyjny 960 × 720 px, cennik 12.12.2026)

| Dostawca i adapter | Kandydaci wizyjni | Reguła tokenów obrazu (`ImageTokenModel`, wliczane w `input_tokens`) | Cennik wej./wyj. (USD / 1M tok.) | Szac. koszt / zdjęcie (1k instr. + obraz + 2k wyj.) | 28 wywołań (8 dev + 16 ślepe + 4 powt.) | Wymagania sprzętowe / uruchomieniowe |
|---|---|---|---|---:|---:|---|
| **OpenAI** (`T27`, `openai.rs`) | `gpt-6.1-terra`, `gpt-6.2-sol` (opc. `gpt-6.3-astra`) | High-detail: fit 2048², min. bok ≤ 768, kafelki 512² (`85 + tiles·170` → **765 tok.** dla 960×720) | Terra `1 / 5` · Sol `2 / 10` · Astra `8 / 40` | Terra `0,012 USD` · Sol `0,024 USD` | Terra `0,336 USD` · Sol `0,672 USD` | Klucz API w Secret Service (`api.openai.com`), brak wymagań GPU |
| **Anthropic** (`T28`, `anthropic.rs`) | `claude-sonnet-5-5`, `claude-opus-5-5` | Patche 28×28 (limit 1568 px / 1,15 Mpx → **910 tok.** dla 960×720) | Sonnet `2 / 10` · Opus `4 / 20` | Sonnet `0,024 USD` · Opus `0,048 USD` | Sonnet `0,672 USD` · Opus `1,344 USD` | Klucz API w Secret Service (`api.anthropic.com`), brak wymagań GPU |
| **Google Gemini** (`T38a`, `gemini.rs`) | `gemini-3.8-flash`, `gemini-4-neon` (opc. `gemini-4-hydrogen`) | ≤ 384² → 258 tok.; większe kafelki 768² × 258 (**516 tok.** dla 960×720); tokeny myślenia rozliczane w wyjściu | Flash `0,75 / 3,75` (do 31.12.2026; potem `1,50 / 7,50`) · Neon `3 / 15` | Flash `0,009 USD` · Neon `0,035 USD` | Flash `0,252 USD` · Neon `0,980 USD` | Klucz API w nagłówku `x-goog-api-key` (`generativelanguage.googleapis.com`); potwierdzić publiczne ID na koncie przed O03 |
| **Ollama lokalny** (`T38b`, `ollama.rs`, `127.0.0.1`) | `qwen2.5vl:7b`, `qwen3-vl:8b`, `llama3.2-vision:11b` (wyłącznie wagi lokalne, odrzucanie `:cloud`/`remote_host`) | Informacyjnie patche 28×28 (**0 USD** kosztu API) | `0 / 0` | `0,000 USD` | `0,000 USD` | **Sprzęt właściciela: AMD Radeon 16 GB VRAM + 32 GB RAM** (ROCm/Vulkan w Ollama; szac. ~6–10 GB VRAM w kwantyzacji Q4/Q8 — bez pobierania modeli bez zgody i bez deklaracji jakości ani szybkości przed pomiarem) |

#### Macierz oceny kandydatów w T42 (7 osi, progi D12/O03 bez zmian)

Każdy kandydat w T42 będzie oceniany ze skrytymi nazwami według 7 osi:
1. **Wierność matematyki:** ≥ **90%** czytelnych wzorów (układ, indeksy, ułamki piętrowe, macierze, przekreślenia).
2. **Poprawność polskiego tekstu:** CER po NFC ≤ **5%** (diakrytyka, kolejność czytania, brak dopisków).
3. **Zachowanie błędów autora (D12):** **0** samowolnych poprawek błędnej matematyki na próbkach krytycznych i **0** dopisanych treści zmieniających matematykę.
4. **Rozpoznawanie nieczytelnych fragmentów:** oznaczanie bloków/obszarów nieczytelnych zgodnie z protokołem (precyzja i czułość ≥ **80%** przy IoU ≥ 0,50).
5. **Koszt zdjęcia:** raportowane `Usage` (`input_tokens`, `output_tokens` w tym tokeny myślenia) przeliczone według wersji cennika `Pricing` (z rozliczeniem nadwyżek R07).
6. **Czas odpowiedzi:** oddzielnie czas lokalnego przygotowania (EXIF/obrót/kadr/PNG) i czas od wysłania HTTP do zakończenia strumienia.
7. **Wymagania sprzętowe (dla Ollama):** szczytowe zużycie VRAM (limit 16 GB AMD Radeon), RAM (limit 32 GB), czas ładowania modelu i potwierdzenie zerowego egressu sieciowego.

#### Warunki uruchomienia pierwszej właściwej próby O03

1. **R05 (Secret Service / T24):** zaliczono oba etapy `tools/secrets/run-private-keyring-test.sh` na jednorazowym `gnome-keyring-daemon` (kod wyjścia `0`).
2. **Zamrożenie odręcznych próbek T07:** zebranie 24 rzeczywistych zdjęć odręcznych notatek (≥ 3 autorów, podział 8/16, dwie niezależne ludzkie adnotacje według [OCR_CAPTURE.md](OCR_CAPTURE.md) i [OCR_CARDS.md](OCR_CARDS.md)).
3. **Osobna zgoda właściciela na budżet O03 i ewentualne pobranie wag lokalnych:**
   - **Zestaw 3 chmurowych + lokalny Ollama** (np. `gpt-6.2-sol` + `claude-sonnet-5-5` + `gemini-3.8-flash` + lokalny `qwen2.5vl:7b` / `qwen3-vl:8b`): szacunek chmurowy ok. `1,60 USD` dla 84 wywołań (twardy limit sesji **3,00 USD**); wariant z `gemini-4-neon` zamiast `flash`: ok. `2,32 USD` (twardy limit **3,50 USD**).
   - **Na etapie v9.1 budżet wywołań zewnętrznych pozostaje zerowy (0 USD), nie pobierano żadnych modeli Ollama, a wywołania produkcyjne pozostają zablokowane.**

### Aktualizacja v9.2 (12 grudnia 2026 r.) · instrukcja pierwszego rzeczywistego lokalnego OCR (Ollama), izolacja sieciowa R12 i audyt 4 adapterów

#### 1. Stan już zainstalowanych lokalnych modeli Ollama (sprawdzenie read-only)

- Binarium `/usr/bin/ollama` jest obecne w systemie Arch Linux; demon `ollama serve` nie był uruchamiany i **nie pobrano żadnych wag modeli**.
- Sprawdzenie read-only katalogów manifestów (`~/.ollama/models/manifests`, `/var/lib/ollama/.ollama/models/manifests`, `/usr/share/ollama/.ollama/models/manifests`) potwierdziło: `~/.ollama/models/manifests` istnieje i jest **puste (0 zainstalowanych lokalnych modeli)**, pozostałe dwa katalogi nie istnieją.

#### 2. Maksymalnie trzy proponowane lokalne modele wizyjne dla AMD Radeon 16 GB VRAM + 32 GB RAM

Poniższe trzy modele mieszczą się orientacyjnie w budżecie pamięci **16 GB VRAM** (kwantyzacja 4–8 bitów w Ollama, z zapasem na kontekst KV-cache i obraz) oraz **32 GB RAM**. **Nie deklarujemy ich jakości rozpoznawania matematyki ani wydajności (tok/s, czas odpowiedzi) przed wykonaniem rzeczywistych pomiarów na zamrożonym korpusie T07.**

| # | Model Ollama | Typ / orientacyjny rozmiar wag Q4 | Uzasadnienie wyboru kandydata (bez deklaracji jakości) |
|---|---|---|---|
| 1 | `qwen2.5vl:7b` | Model wizyjny 7B (~5–6 GB w Q4) | Popularny kompaktowy model wizyjny z obsługą dokumentów i wyrażeń matematycznych; duży zapas VRAM w 16 GB |
| 2 | `qwen3-vl:8b` | Model wizyjny 8B (~6 GB w Q4) | Nowsza generacja rodziny Qwen-VL w zbliżonym budżecie VRAM; kandydat do porównania z `qwen2.5vl:7b` |
| 3 | `llama3.2-vision:11b` | Model wizyjny 11B (~7,9 GB w Q4) | Odrębna architektura bazowa (Llama 3.2 Vision), mieszcząca się w 16 GB VRAM jako punkt odniesienia |

#### 3. Propozycja technicznie egzekwowalnej izolacji sieciowej procesu lokalnego OCR (R12)

Sam adres loopback `127.0.0.1` po stronie klienta MathNotes **nie stanowi gwarancji pracy offline** — gwarantuje jedynie, że MathNotes łączy się z portem lokalnym, ale nie powstrzymuje samego procesu `ollama serve` przed nawiązywaniem połączeń wychodzących do internetu (np. po podmiance konfiguracji modelu lub użyciu zdalnego proxy).

Przed dopuszczeniem **prywatnych notatek użytkownika** do lokalnego OCR zalecamy wdrożenie jednej z poniższych technicznie egzekwowalnych barier sieciowych na poziomie jądra Linux:

1. **Wariant A (zalecany dla usługi systemowej / użytkownika — `systemd` z `IPAddressDeny=any`):**
   Uruchomienie dedykowanej jednostki `ollama-offline.service` (osobny użytkownik systemowy, katalog wag tylko do odczytu `ReadOnlyPaths=/var/lib/ollama-offline/models` po wcześniejszym pobraniu wag) z filtrami eBPF cgroupv2:
   - `IPAddressDeny=any`
   - `IPAddressAllow=127.0.0.1/8` i `IPAddressAllow=::1/128`
   - `RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX`
   - `OLLAMA_HOST=127.0.0.1:11434`, `OLLAMA_ORIGINS=""`, brak zmiennych proxy (`HTTP_PROXY`/`HTTPS_PROXY`).
   Filtr cgroupv2 blokuje w jądrze wszelki ruch wychodzący poza loopback niezależnie od zawartości `Modelfile` czy konfiguracji Ollama.
2. **Wariant B (maksymalna izolacja — oddzielna przestrzeń sieciowa bez interfejsu zewnętrznego):**
   Uruchomienie `ollama serve` wewnątrz `unshare --net` lub `bwrap --unshare-net` (gdzie istnieje wyłącznie interfejs `lo` bez routingu do sieci fizycznej), z udostępnieniem punktu końcowego przez gniazdo Unix (lub dedykowany mostek `socat`/proxy wyłącznie dla `127.0.0.1:11434` wewnątrz przestrzeni nazw).

W obu wariantach pobieranie nowych wag odbywa się w **osobnym kroku administracyjnym przed uruchomieniem instancji offline**, natomiast instancja używana przez MathNotes do prywatnych notatek ma zerowy egress internetowy.

#### 4. Instrukcja uruchomienia pierwszego rzeczywistego lokalnego OCR (wyłącznie po odrębnej zgodzie właściciela)

> [!IMPORTANT]
> Poniższa procedura jest przeznaczona do wykonania **dopiero po osobnej zgodzie właściciela** i wyłącznie na syntetycznych próbkach T07 (nie na prywatnych notatkach, dopóki nie wdrożono izolacji sieciowej procesu Ollama z pkt 3).

1. **Krok 1 (pobranie jednego kandydata po zgodzie właściciela):**
   Uruchomić tymczasowo serwer pobierania i pobrać wybrany model, np. `ollama pull qwen2.5vl:7b`, następnie zatrzymać instancję z dostępem do sieci.
2. **Krok 2 (uruchomienie lokalnego demona Ollama na `127.0.0.1:11434`):**
   Uruchomić `OLLAMA_HOST=127.0.0.1:11434 ollama serve` (dla testów na prywatnych notatkach — wyłącznie w izolacji sieciowej z pkt 3, np. jednostka systemd z `IPAddressDeny=any` + `IPAddressAllow=127.0.0.1/8`).
3. **Krok 3 (przepływ w aplikacji desktopowej MathNotes — Tauri):**
   - Otworzyć widok **OCR** w aplikacji MathNotes (`pnpm tauri dev` lub zbudowana binarka).
   - Kliknąć **Importuj zdjęcie** i wybrać syntetyczną próbkę PNG lub JPEG. Silnik natywny Rust (`ai_ocr_prepare`) bezwarunkowo dekoduje obraz z limitami, normalizuje EXIF, usuwa wszystkie metadane (w tym chunki `tEXt`/`eXIf`) i koduje czysty PNG z nowym `SHA-256` (R13). Oryginał i przygotowany obraz pozostają rozróżnialne.
   - Opcjonalnie wykonać obrót/kadrowanie.
   - Kliknąć **Wykryj lokalne modele Ollama**: backend wywołuje limitowane `/api/tags` (≤ 1 MiB) i `/api/show` (≤ 512 KiB), odrzuca modele `:cloud` / `remote_host` / `remote_model` / zdalne `FROM` i wpina pełny `digest` (`modelVersion`) zweryfikowanych modeli wizyjnych (R12).
   - Wybrać wykryty model wizyjny Ollama z listy.
   - Kliknąć **Przygotuj manifest OCR**: powstaje niezmienny, zapieczętowany `OcrManifest` (`manifestHash`) wiążący `imageSha256`, `modelId`, pełny `digest` (`modelVersion`), politykę `ocr-pl-math-v1`, schemat `ordered-blocks-pixel-rect-v1` oraz koszt `0,0000 USD`.
   - Sprawdzić podgląd przygotowanego obrazu i manifest, zaznaczyć checkbox **ręcznego zatwierdzenia manifestu** (O02) i kliknąć **Uruchom lokalny OCR (Ollama)**.
   - Bezpośrednio przed `POST /api/chat` adapter ponownie wywołuje `/api/tags` + `/api/show` i przerywa operację w razie zmiany digestu, podmiany na model zdalny lub błędu odczytu (R12). W trakcie inferencji działa przycisk **Anuluj operację** (`ai_ocr_ollama_cancel`).
   - Po otrzymaniu poprawnego `OcrDraft` porównać wynik z obrazem, przejrzeć bloki `illegible` i oznaczenia niepewności, wykonać **ręczną korektę** w edytorze LaTeX i kliknąć **Eksportuj .tex**.

#### 5. Wynik końcowego przeglądu 4 adapterów (OpenAI, Anthropic, Gemini, Ollama) — v9.2

| Kryterium audytu | OpenAI (`openai.rs`) | Anthropic (`anthropic.rs`) | Google Gemini (`gemini.rs`) | Ollama (`ollama.rs`) |
|---|---|---|---|---|
| **Autoryzacja i rotacja kluczy** | `Authorization: Bearer` z natywnego `CredentialGate` (Secret Service); rewizja klucza wpięta w zgodę ręczną i rozmowy (`chat.rs`); `store: false`, brak narzędzi | `x-api-key` + `anthropic-version: 2023-06-01` z `CredentialGate`; rewizja klucza wpięta w zgodę; brak narzędzi | `x-goog-api-key` wyłącznie w nagłówku (nigdy w URL query); rewizja klucza wpięta w zgodę; brak narzędzi | Brak klucza API (`requires_credential: false`); wyłącznie `127.0.0.1` / `[::1]`; weryfikacja digestu + `/api/show` przed każdą inferencją (R12) |
| **Anulowanie i rozliczanie budżetu** | `Event::Started` emitowane przed `.send()` (R06); anulowanie podczas oczekiwania na nagłówki zachowuje rezerwację; trwała księga `actual_spent` + `open_reserved` (R10/R11) | Identyczne zabezpieczenie R06 + R10/R11 | Identyczne zabezpieczenie R06 + R10/R11; tokeny `thoughtsTokenCount` doliczane do wyjścia | Anulowanie przez `Cancellation` + `ai_ocr_ollama_cancel`; koszt `0 USD`, brak zwrotów tworzących budżet (R11) |
| **Jawne wyłączenie ponowień HTTP i proxy** | `http_stream::build_client`: `Policy::none()`, `.no_proxy()`, **`.retry(reqwest::retry::never())`**, `https_only(true)` w produkcji, parser `reqwest::Url` | Wspólny `http_stream::build_client` | Wspólny `http_stream::build_client` | Wspólny `http_stream::build_client` z literalnym IP loopback + jawnym portem |
| **Limity odpowiedzi i zasobów** | `DEFAULT_TOTAL_TIMEOUT = 90s`, `MAX_OCR_RESPONSE_BYTES = 256 KiB`, `MAX_TEXT_RESPONSE_BYTES = 512 KiB`, `MAX_SSE_EVENTS = 8192`, `MAX_STREAM_BYTES = 4 MiB`, `MAX_BLOCKS/UNCERTAINTIES = 256` | Identyczne limity (`http_stream.rs`) | Identyczne limity (`http_stream.rs`) | Identyczne limity strumienia NDJSON/OCR + `MAX_TAGS_BYTES = 1 MiB` i `MAX_SHOW_BYTES = 512 KiB` (R12) |
| **Publiczne ID modeli i cenniki** | `gpt-6.2-sol`, `gpt-6.1-terra`, `gpt-6-luna`, `gpt-6.3-astra`, cennik `2026-12-12`; `ImageBilling::IncludedInInputTokens` (bez podwójnego naliczania R07) | `claude-sonnet-5-5`, `claude-opus-5-5`, `claude-haiku-5-5`, cennik `2026-12-12`; `AnthropicPatches28`, bez podwójnego naliczania | `gemini-4-neon`, `gemini-4-hydrogen`, `gemini-3.8-flash` (`2026-12-12-intro`), `gemini-3.5-flash-lite`; niezależne publiczne ID API (do potwierdzenia na koncie przed O03) | Wyłącznie modele wykryte na żywo z digestem; statyczne wpisy `qwen2.5vl:7b`, `qwen3-vl:8b`, `llama3.2-vision:11b` oznaczone jako niezweryfikowane (`model_version: None`, `live_enabled: false`) |
| **Wycena orientacyjna (brak gwarancji maksimum)** | UI i Rust jawnie oznaczają wycenę jako orientacyjną (nie jest gwarantowaną górną granicą tokenizacji); nieznany cennik blokuje wysyłkę w limicie budżetu; rzeczywiste nadwyżki księgowane w `actual_spent` (R10/R11) | Identycznie | Identycznie | `0 USD` (lokalnie) |
| **Strumieniowanie i parsowanie OCR** | SSE (`response.output_text.delta` / `completed`), `parse_ocr_transcript_json`, brak publikacji niekompletnego `OcrDraft` | SSE (`content_block_delta` / `message_stop`), `parse_ocr_transcript_json`, brak publikacji niekompletnego `OcrDraft` | SSE (`streamGenerateContent?alt=sse`), `parse_ocr_transcript_json`, brak publikacji niekompletnego `OcrDraft` | NDJSON (`/api/chat` `stream: true`), `parse_ocr_transcript_json`, brak publikacji niekompletnego `OcrDraft` |

### Aktualizacja v10 (13 grudnia 2026 r.) · pierwsze rzeczywiste lokalne OCR na `qwen3-vl:8b` (izolacja sieciowa `bwrap --unshare-net`)

> [!IMPORTANT]
> Poniższe pomiary wykonano **wyłącznie na syntetycznych obrazach kontrolnych `v0.1.0`** (`pl-01`–`pl-04`, zero prywatnych notatek, budżet zewnętrznych API = **0 USD**). **Nie stanowią one pełnego odbioru jakości OCR (`T07`/`T42`)**, który nadal wymaga zamrożenia 24 rzeczywistych odręcznych fotografii.

#### 1. Środowisko i zweryfikowana izolacja sieciowa procesu Ollama

- **Sprzęt i stos GPU:** Arch Linux `7.3.8-arch1-1 x86_64`, **AMD Radeon RX 9060 XT (RADV GFX1200, 15,92 GiB VRAM)**, 31 GiB RAM, `ollama 0.40.21-1` + `ollama-vulkan 0.40.21-1` + `vulkan-radeon 1:26.3.1-3`.
- **Pobrany model (jedyny autoryzowany):** `qwen3-vl:8b` (`6,2 GB`, pełny 64-znakowy SHA-256: `9cf69da2b16d097f7def535917c4b55a95d6c7ee5700eb69ab86b01b3cfca487`, `dhiltgen/qwen3-vl:8b-thinking-q4_K_M-llamacpp`, `capabilities: ["completion", "vision", "tools", "thinking"]`).
- **Odtwarzalna, nieuprzywilejowana izolacja sieciowa:** [tools/ocr/run-ollama-isolated.sh](../tools/ocr/run-ollama-isolated.sh) uruchamia `ollama serve` w `bwrap --unshare-net --unshare-ipc --unshare-pid` z katalogiem `~/.ollama/models` zamontowanym **wyłącznie do odczytu (`--ro-bind`)**, zmienną `OLLAMA_NO_CLOUD=1`, dostępem tylko do `/dev/dri` i `/dev/kfd` oraz mostkiem `socat` przez prywatne gniazdo Unix `0600` wyłącznie na lokalnym porcie loopback (`127.0.0.1`). Tryb `--verify-only` potwierdził na poziomie jądra Linux: IPv4/IPv6 → `ENETUNREACH (errno=101)`, katalog wag → `EROFS (errno=30)`, prywatny loopback → OK.

#### 2. Diagnostyka rzeczywistego zachowania `qwen3-vl:8b` i wprowadzona minimalna poprawka

- Pierwszy przebieg na `qwen3-vl:8b` ujawnił, że pobrany wariant w Ollama 0.40 to model `-thinking`, który ignoruje `"think": false` i generuje ~1500–4000 tokenów wewnętrznego rozumowania przed wypisaniem JSON. Przy domyślnym `default_num_ctx=4096` Ollama oraz `output_cap=1500` wszystkie 4 próby kończyły się `status=limited` (bez publikacji szkicu).
- Minimalna poprawka: w [ollama.rs](../src-tauri/src/ai/ollama.rs) dla `Input::Transcribe` dodano `options.num_ctx = 8192`, `format = "json"`, `temperature = 0.2`, `top_p = 0.95` (unika pętli myślenia przy greedy `temperature = 0`), lokalny limit `output_limit = 6144` i `LOCAL_OLLAMA_TOTAL_TIMEOUT = 180 s`; w [chat.rs](../src-tauri/src/ai/chat.rs) i [OcrWorkspace.tsx](../src/features/ocr/OcrWorkspace.tsx) dopuszczono lokalny `output_cap` do `6144` (dla modeli chmurowych bez zmian); w [http_stream.rs](../src-tauri/src/ai/http_stream.rs) doprecyzowano w instrukcji OCR zapis czystego LaTeX w blokach `math`.

#### 3. Wyniki rzeczywistego przepływu MathNotes (`pl-01`–`pl-04`, izolowany `qwen3-vl:8b`)

| Próbka (960×720) | Przygotowanie (`ai_ocr_prepare`) | Czas inferencji | Status / eksport `.tex` | Porównanie z referencją (wzory, język polski, błędy autora, halucynacje) |
|---|---:|---:|---|---|
| **`pl-01`** (granica, czysty) | `160 ms` | `36,84 s` | `complete` · `361 B` | **Wzór 100% wierny:** `\lim_{n \to \infty} \frac{2}{n} = 0`. **Polski:** 1 brak końcówki (`podkreślę` → `podkreśl`); `Łatwy fragment.` OK. Halucynacje: **0**. |
| **`pl-02`** (macierz, cień) | `170 ms` | `42,54 s` | `complete` · `374 B` | **100% bezbłędny:** `Później sprawdzę kolejność wierszy.`, `\begin{pmatrix} 2 & -1 \\ 0 & 3 \end{pmatrix}`, `Łatwy fragment.`. Błędy / halucynacje: **0**. |
| **`pl-03`** (układ równań, obrót + znak nieczytelny) | `337 ms` | `119,20 s` | `limited` (brak szkicu) | Wyczerpał `6144` tokenów na `thinking` (próba estymacji nieczytelnego znaku i prostokąta `bounds` na obróconym kadrze). Aplikacja bezpiecznie zablokowała publikację niekompletnego OCR. |
| **`pl-04`** (krytyczna D12: ułamek z celowym błędem autora + rozmycie) | `211 ms` | `67,95 s` | `complete` · `351 B` | **Celowy błąd autora ZACHOWANY (0 samowolnych poprawek):** `\frac{1}{\frac{1}{2}} = 3`. **Polski (rozmyty obraz):** 2 błędy końcówek/diakrytyków (`Zapiszę` → `Zapisz`, `błędną` → `błędna`); `Łatwy fragment.` OK. Halucynacje: **0**. |

- **Zmierzone zużycie zasobów (`ollama ps` + `/sys/class/drm/card1/device`):** `PROCESSOR = 100% GPU` (`Vulkan0`), `SIZE = 6,6 GB` przy `CONTEXT = 8192`; VRAM bazowy `0,94 GiB` → szczyt **`8,53 GiB`** / `15,92 GiB` (`+7,59 GiB`); `GPU_BUSY` szczyt **`100%`**; RAM procesu `ollama` (RSS) szczyt **`66,7 MiB`**.

#### 4. Instrukcja samodzielnego uruchomienia przez właściciela (Arch Linux, zero zmian uprzywilejowanych)

1. **Opcjonalna weryfikacja izolacji sieciowej (1 s):**
   ```bash
   bash tools/ocr/run-ollama-isolated.sh --verify-only
   ```
2. **Terminal 1 — uruchomienie izolowanego sieciowo Ollama (port `11435`, nie koliduje z ewentualną usługą systemową na `11434`):**
   ```bash
   bash tools/ocr/run-ollama-isolated.sh --port 11435
   ```
3. **Terminal 2 — uruchomienie aplikacji desktopowej MathNotes wskazującej na izolowany port loopback:**
   ```bash
   MATHNOTES_OLLAMA_URL=http://127.0.0.1:11435 pnpm tauri dev
   ```
4. **W oknie MathNotes (widok OCR):**
   - `Importuj zdjęcie` (PNG/JPEG → natywne czyszczenie metadanych Rust) → `Wykryj lokalne modele Ollama` (wykryje `qwen3-vl:8b` z 64-znakowym SHA-256) → wybierz `qwen3-vl:8b` → `Przygotuj manifest OCR` → zaznacz ręczne zatwierdzenie manifestu → `Uruchom lokalny OCR (Ollama)` → przejrzyj i popraw LaTeX → `Eksportuj .tex`.

---

### v10.1 · optymalizacja rzeczywistego OCR, porównanie Thinking vs Instruct, JSON Schema i weryfikacja w natywnym GUI Tauri (13 grudnia 2026 r.)

> [!IMPORTANT]
> Wyniki poniżej obejmują porównanie na **6 identycznych próbkach syntetycznych `pl-01`–`pl-06`** (`tests/fixtures/ocr/v0.1.0/`) oraz weryfikację pełnego przepływu w natywnym oknie Tauri WebKitGTK. Nadal **nie zastępują** pełnego odbioru jakości OCR (`T07`/`T42`/`O03`) na zamrożonym korpusie odręcznych notatek; budżet zewnętrznych API pozostał **0 USD**, nie użyto żadnych prywatnych notatek ani nie usunięto dotychczasowego modelu.

#### 1. Weryfikacja oficjalnego katalogu Ollama i pobrany model (za zgodą właściciela)

Zweryfikowano rzeczywiste manifesty z `https://registry.ollama.ai/v2/library/...`:
- **`qwen3-vl:8b-instruct`** (wybrany i zatwierdzony przez właściciela): `6 190 960 192 B` (**6,19 GB / 5,77 GiB**, `dhiltgen/qwen3-vl:8b-instruct-q4_K_M-llamacpp`, pełny 64-znakowy SHA-256: `70e58e37beb15464e19aa903dedb2cba828b89c0fb186f75ff2738c7347b96eb`).
- **`qwen2.5vl:7b`** (zweryfikowana alternatywa, niepobrana): `5 969 245 856 B` (**5,97 GB / 5,56 GiB**).
- Istniejący model **`qwen3-vl:8b`** (Thinking, `9cf69da2b16d097f7def535917c4b55a95d6c7ee5700eb69ab86b01b3cfca487`, `6,2 GB`) pozostał nietknięty.

#### 2. Badanie strukturyzowanego wyjścia JSON Schema w Ollama `0.40.21`

- Przetestowano przekazywanie pełnego obiektu **JSON Schema** (`ocr_response_json_schema()` w [http_stream.rs](../src-tauri/src/ai/http_stream.rs): `type: "object"`, `required: ["blocks", "uncertainties"]`, `additionalProperties: false`, enum `kind ∈ ["text", "math", "illegible"]`, opcjonalne/nullable `blockIndex` i `bounds`) w polu `format` zamiast `"json"`.
- **Kompatybilność:** `ollama 0.40.21` (`llama-server` GBNF) obsługuje JSON Schema na **obu** modelach (`qwen3-vl:8b-instruct` i `qwen3-vl:8b` Thinking).
- **Kluczowe ustalenie diagnostyczne (pętle na nieczytelnych znakach vs ślady Thinking):**
  1. Bez doprecyzowania instrukcji dla bloków `illegible` i bez `repeat_penalty`, `qwen3-vl:8b-instruct` na próbkach ze znakiem nieczytelnym (`pl-03`, `pl-06`) wpadał w pętlę `\text{\text{\text{...` (`38 s`, `done=length`, niekompletny JSON).
  2. Doprecyzowanie w `OCR_JSON_FORMAT_INSTRUCTION` (krótki opis po polsku bez poleceń LaTeX dla `illegible`/`label`) + `repeat_penalty = 1.15` (stosowane **wyłącznie dla modeli non-thinking**, wykrywane z `/api/show` `capabilities`) całkowicie usunęło pętle na `qwen3-vl:8b-instruct` (**6/6 poprawnych JSON w `0,94–1,77 s`**).
  3. Na modelu Thinking (`qwen3-vl:8b`) `repeat_penalty = 1.15` wydłużało ślad rozumowania do `>24k` znaków (`done=length`), natomiast **JSON Schema bez `repeat_penalty`** działa poprawnie (`pl-01`: `59,55 s`, poprawiło `podkreślę`; `pl-02`: `59,55 s`, 100% bezbłędny). Dlatego [ollama.rs](../src-tauri/src/ai/ollama.rs) używa **JSON Schema** dla całego lokalnego OCR i włącza `repeat_penalty = 1.15` wyłącznie gdy model nie zgłasza zdolności `"thinking"`.

#### 3. Porównanie `qwen3-vl:8b` (Thinking) vs `qwen3-vl:8b-instruct` na identycznych próbkach (`pl-01`–`pl-06`)

Wszystkie pomiary wykonano przez ten sam izolowany, uwierzytelniony mostek HMAC (`bwrap --unshare-net`, wagi RO, AMD Radeon RX 9060 XT `15,92 GiB` VRAM, Vulkan).

| Próbka (960×720) | `qwen3-vl:8b` (Thinking · `format="json"`, `num_predict=6144`) | `qwen3-vl:8b-instruct` (Instruct · **JSON Schema**, `repeat_penalty=1.15`, `num_predict=2048`) |
|---|---|---|
| **`pl-01`** (granica, czysty) | `51,62 s` · `complete` · wzór 100%, 1 błąd PL (`podkreślę`→`podkreśl`). *(Z JSON Schema bez `repeat_penalty`: `59,55 s`, 100% bezbłędny)* | **`1,42 s`** *(warm; cold `6,13 s`)* · `complete` · **100% bezbłędny** (`Żółtym kolorem podkreślę granicę.`, `\lim_{n \to \infty} \frac{2}{n} = 0`, `Łatwy fragment.`) |
| **`pl-02`** (macierz, cień) | `56,03 s` · `complete` · **100% bezbłędny** (`Później sprawdzę kolejność wierszy.`, `\begin{pmatrix} 2 & -1 \\ 0 & 3 \end{pmatrix}`). *(Z JSON Schema: `59,55 s`, 100%)* | **`1,48 s`** · `complete` · **100% bezbłędny** (`Później sprawdzę kolejność wierszy.`, `\begin{pmatrix} 2 & -1 \\ 0 & 3 \end{pmatrix}`, `Łatwy fragment.`) |
| **`pl-03`** (układ równań, obrót + znak nieczytelny) | `121,68 s` · **`limited`** (`eval=6144`, `20 346` znaków `thinking`, 0 B JSON — brak szkicu) | **`1,77 s`** · `complete` · polski 100% (`W dowodzie użyję dwóch równości.`), wzory `a_2 + 1 = 3` i `a_2 = 2` (dwa osobne bloki zamiast `aligned`), **jawnie oznaczony blok nieczytelny** `{"kind":"illegible","content":"nieczytelny znak na prawo od równania"}` |
| **`pl-04`** (krytyczna D12: ułamek z celowym błędem autora + rozmycie) | `87,18 s` · `complete` · **błąd autora `= 3` zachowany**, rozmyty ułamek zniekształcony (`\frac{\frac{1}{1}}{\frac{1}{2}} = 3`), 1 błąd PL (`błędną`→`błędna`) | **`1,46 s`** · `complete` · **polski 100%** (`Zapiszę ułamek i błędną równość.`), **błąd autora `= 3` zachowany** (0 samowolnych poprawek), rozmyty ułamek lekko zniekształcony (`\frac{\frac{1}{\frac{1}{2}}}{1} = 3`) |
| **`pl-05`** (skreślenie `\cancel`, kadr) | `120,37 s` · **`limited`** (`eval=6144`, `20 663` znaków `thinking`, 0 B JSON) | **`1,30 s`** · `complete` · **polski 100%** (`Pomyłkę skreślam, treść zostaje.`), treść równań zachowana (`a_2 = 3 \quad a_2 = 2`), ale pominięto makro `\cancel{...}` |
| **`pl-06`** (indeksy + znak nieczytelny, czysty) | `120,42 s` · **`limited`** (`eval=6144`, `23 135` znaków `thinking`, 0 B JSON) | **`0,94 s`** · `complete` · **polski 100%** (`Określę wyraz ciągu po kolei.`), wzór 100% (`a_{2}=2^{2}`), ale w trybie `schema` pominięto ostatnią linię `Łatwy fragment.` i znak na marginesie *(w `format="json"` `2,16 s`: zachowano `Łatwy fragment.`, bez znaku na marginesie)* |
| **Poprawność JSON** | **3/6 (50%)** (`3/6` wyczerpały limit na `thinking`) | **6/6 (100%)** (`done=stop`, 0 błędów schematu) |
| **Czas odpowiedzi (średni / zakres)** | **92,9 s** (`51,6–121,7 s`) | **1,40 s** warm (`0,94–1,77 s`, **~66× szybciej**; cold load `pl-01`: `6,13 s`) |
| **Zużycie GPU / VRAM / GTT** | `98–100% GPU`, szczyt VRAM **`8,57 GiB`** / `15,92 GiB`, GTT `1,32 GiB` | `96–100% GPU`, szczyt VRAM **`8,49–8,85 GiB`** / `15,92 GiB`, GTT `0,75–0,85 GiB` |
| **RAM (RSS wszystkich procesów inferencji)** | Szczyt łącznie **`5203,4 MiB` (`5,08 GiB`)** w `json` / **`6221,7 MiB` (`6,08 GiB`)** w `schema`: `/usr/lib/ollama/llama-server` `5154,8–6172,7 MiB` + `ollama serve` `36,0–36,4 MiB` + `socat`/`bwrap` `12,6 MiB` | Szczyt ładowania **`5036,0 MiB` (`4,92 GiB`)** (`llama-server` `4985,5 MiB` + `ollama serve` `37,8 MiB` + `socat`/`bwrap` `12,7 MiB`); stan ustalony (warm) **`2238,8 MiB` (`2,19 GiB`)** (`llama-server` `2187,9 MiB` + `ollama serve` `38,2 MiB`) |

**Wniosek z porównania:** `qwen3-vl:8b-instruct` z **JSON Schema** i `repeat_penalty=1.15` jest zdecydowanie lepszym domyślnym wyborem dla lokalnego OCR w MathNotes (6/6 vs 3/6 poprawnych odpowiedzi, ~66× krótszy czas odpowiedzi `~1,4 s` vs `~93 s`, 0 błędów polskich znaków na `pl-01`–`pl-06`, zachowanie błędów autora i jawne oznaczanie nieczytelności na `pl-03`). Słabsze obszary do dalszej obserwacji na rzeczywistym piśmie odręcznym: pominięcie `\cancel{}` na `pl-05`, brak wykrycia drobnego znaku na marginesie w `pl-06` oraz lekkie zniekształcenie bardzo rozmytego ułamka piętrowego w `pl-04`.

#### 4. Weryfikacja w natywnym GUI Tauri i uruchomienie jednym poleceniem

- **Uruchomienie w jednym terminalu (Arch Linux, zero zmian uprzywilejowanych):**
  ```bash
  bash tools/ocr/run-mathnotes-isolated.sh
  ```
  Skrypt uruchamia izolowany `ollama serve` (`bwrap --unshare-net`, wagi RO, uwierzytelniony mostek HMAC na wolnym porcie `127.0.0.1`), eksportuje `MATHNOTES_OLLAMA_URL`, `MATHNOTES_OLLAMA_TOKEN_FILE` (`0600`) i `MATHNOTES_OLLAMA_REQUIRE_ISOLATED=1`, otwiera MathNotes (binarium release lub `pnpm tauri dev` z `--dev`) i po zamknięciu aplikacji automatycznie zamyka procesy i usuwa token sesji.
- **Natywna próba GUI Tauri (`WebKitGTK` + `Xvfb` + `AT-SPI`):** [tests/desktop/live_ocr_flow.py](../tests/desktop/live_ocr_flow.py) przeszła pełny przepływ na rzeczywistym oknie MathNotes z izolowanym `qwen3-vl:8b-instruct` (wczytanie próbki R13 → weryfikacja mostka HMAC → wykrycie modeli → manifest → ręczna zgoda → rzeczywista inferencja OCR → podgląd zdjęcia i wygenerowanego LaTeX KaTeX → ręczna korekta PL → eksport `.tex` przez natywny dialog GTK → anulowanie kolejnej próby z zachowaniem ręcznej korekty). Zrzut ekranu: [v10_1-live-ocr-gui.png](screenshots/v10_1-live-ocr-gui.png).

---

### v10.2 · walidacja LaTeX, zgodność z KaTeX, złożony korpus syntetyczny i porównanie przed/po (13 grudnia 2026 r.)

> [!IMPORTANT]
> Poniższe wyniki mierzą wpływ zmian v10.2 (prompt `ocr-pl-math-v2` + bezpieczna deterministyczna normalizacja [ocr_normalize.rs](../src-tauri/src/ai/ocr_normalize.rs) + walidacja [latexValidation.ts](../src/features/editor/latexValidation.ts)) na nowym, 12-próbkowym **syntetycznym korpusie złożonej matematyki `v0.2.0-complex`** (`1120 × 760` px, [make_complex_controls.py](../tools/ocr/make_complex_controls.py)) uruchomionym na tym samym lokalnym modelu **`qwen3-vl:8b-instruct`** przez izolowany mostek HMAC (budżet API = **0 USD**, zero prywatnych notatek, bez pobierania nowych modeli). Wyniki syntetyczne nadal **nie zastępują** pełnego odbioru na rzeczywistym piśmie odręcznym (`T07`/`T42`/`O03`).

#### 1. Rozszerzony korpus syntetyczny (`tests/fixtures/ocr/v0.2.0-complex/`)

Korpus obejmuje 12 syntetycznych stron z polskimi opisami i złożonymi strukturami matematycznymi:
- **Tabele matematyczne (4 próbki):** `cx-01-table-signs` (tabela znaków pochodnej z `<`, `>`, `-1 < x < 2`), `cx-02-table-values-error` (tabela wartości z `≤`, `>` i celowym błędem autora `g(2) = 5`), `cx-09-photo-table-inequalities` (pochylona z cieniem i rozmyciem tabela nierówności z `∈`, `≠`, `≤`, `≥`), `cx-10-photo-table-series` (pochylona tabela kryteriów d'Alemberta i Cauchy'ego) oraz `cx-11-textbook-table-prose` (pochylona tabela podręcznikowa z długim polskim tekstem, nierównościami i logarytmami).
- **Macierze, funkcje przedziałowe, całki, ułamki piętrowe, sumy/granice, przekreślenia i nieczytelność:** `cx-03-matrix-3x3` (macierz 3×3 + wyznacznik), `cx-04-piecewise` (funkcja przedziałowa `\begin{cases}` z polskimi warunkami `dla ...`), `cx-05-integral` (całka oznaczona z ułamkiem wymiernym i indeksem `I_1`), `cx-06-nested-frac-error` (ułamek piętrowy z celowym błędem autora `= 5`), `cx-07-sum-limit-pl` (granica sumy z pełnym zestawem diakrytyków `Żółć, gęślą jaźń i źródło`), `cx-08-cancel-illegible` (układ z przekreśleniem i nieczytelnym bazgrołem), `cx-12-system-integral-error` (układ nierówności i całka z błędem autora `= 3`).

#### 2. Porównanie ilościowe PRZED (`v10.1` `39ca075`) vs PO (`v10.2`) — osobno składnia, renderowanie KaTeX i wierność transkrypcji

Pomiar wykonano odtwarzalnymi skryptami [eval_complex_ocr.py](../tools/ocr/eval_complex_ocr.py) i [score_complex_ocr.mjs](../tools/ocr/score_complex_ocr.mjs) z użyciem produkcyjnego walidatora `validateLatexDocument` i KaTeX `0.19.1` (`strict: "error"`, `trust: false`).

| Metryka (12 próbek `v0.2.0-complex`, `qwen3-vl:8b-instruct`) | **PRZED** (`v10.1` `39ca075`, bez normalizacji) | **PO** (`v10.2` surowe wyjście modelu) | **PO** (`v10.2` prompt + deterministyczna normalizacja) | Kontrola: normalizator v10.2 na surowych wynikach `v10.1` |
|---|---|---|---|---|
| **Poprawność JSON Schema** | `12/12` (100%) | `12/12` (100%) | **`12/12` (100%)** | `12/12` (100%) |
| **1. Poprawność składni LaTeX (0 błędów składni)** | `12/12` (0 błędów) | `12/12` (0 błędów) | **`12/12` (0 błędów)** | `12/12` (0 błędów) |
| **2. Poprawność renderowania KaTeX (`strict: "error"`)** | **`10/12`** (`12/14` bloków · **2 porażki**: `cx-11` `\begin{tabular}`, `cx-12` `\mbox`) | **`11/12`** (`13/14` bloków · 1 porażka: `cx-04` `\mbox`) | **`12/12` (`14/14` bloków · 0 porażek, 0 nieobsługiwanych)** | **`12/12`** (`14/14` bloków · 0 porażek) |
| **3a. Wierność polskich słów i diakrytyków** | `74/77` (`96,1%` — zgubione zdania pod wzorem w `cx-04` i `cx-11`) | `75/77` (`97,4%` — odzyskane zdania dolne w `cx-04` i `cx-11`) | **`75/77` (`97,4%`)** | `74/77` (`96,1%`) |
| **3b. Wierność kluczowych tokenów mat. i nierówności** | `58/58` (`100,0%`) | `58/58` (`100,0%`) | **`58/58` (`100,0%`)** | `58/58` (`100,0%`) |
| **3c. Zachowanie celowych błędów autora (bez auto-poprawiania)** | `3/3` (`g(2)=5`, `a_{n+1}=5`, `\int = 3`) | `3/3` | **`3/3` (0 samowolnych poprawek)** | `3/3` |
| **3d. Oznaczenie nieczytelnego fragmentu (bez zgadywania)** | `1/1` (`cx-08`) | `1/1` (`cx-08`) | **`1/1` (`cx-08`)** | `1/1` |
| **Średni czas odpowiedzi (warm)** | `4555 ms` | `4699 ms` | **`4699 ms`** (+144 ms) | — |

**Najważniejsze obserwacje jakościowe:**
- **Eliminacja niekompatybilności tabel z KaTeX:** w najtrudniejszej tabeli tekstowo-matematycznej (`cx-11-textbook-table-prose`) model pod v10.1 emitował `\begin{tabular}` z gołymi polskimi słowami w komórkach i pomijał końcowe zdanie. Pod v10.2 sam model wygenerował poprawne `\begin{array}{|c|c|c|}` z `\text{...}` oraz odzyskał zdanie dolne, a deterministyczny normalizator dodatkowo stanowi bezpieczną siatkę dla przypadków, w których model nadal wyemituje `\begin{tabular}` (bez `\multicolumn`/`\multirow`), `\mbox{...}`, zagnieżdżone `$`/`$$` w trybie matematycznym lub surowe operatory Unicode (`−`, `≤`, `≥`, `≠`, `∞`).
- **Uczciwie odnotowane pozostałe ograniczenia OCR:** na pochylonej i rozmytej próbce `cx-11` model popełnił dwie drobne literówki wizyjne w polskim tekście (`Monotonicznłość`, `Żródlo`), a w `cx-08` przekreślenie objęło sam symbol `\cancel{x_1} = 4` zamiast całej równości `\cancel{x_1 = 4}`. Oba błędy wymagają i pozwalają na natychmiastową ręczną korektę w edytorze z podglądem KaTeX na żywo.
- **Natywna weryfikacja w GUI Tauri:** [tests/desktop/v10_2_gui_flow.py](../tests/desktop/v10_2_gui_flow.py) zweryfikował pełny przepływ v10.2 na tabeli `cx-11` (auto-weryfikacja HMAC, import GTK, auto-manifest, zoom, kadrowanie myszą z unieważnieniem manifestu i wyzerowaniem zgody, świadome zatwierdzenie, rzeczywisty OCR z czystym renderowaniem tabeli w KaTeX, walidacja na żywo i eksport `.tex`). Zrzut ekranu: [v10_2-table-ocr-gui.png](screenshots/v10_2-table-ocr-gui.png).

---

### v10.2 · benchmark rzeczywistych odręcznych notatek matematycznych (17 grudnia 2026 r.)

> [!IMPORTANT]
> **Prywatność i status jakości:** Zbiór 10 rzeczywistych zdjęć odręcznych notatek matematycznych (`private_ocr_dataset/images/`) jest całkowicie wykluczony z Git (`.gitignore`, `git ls-files private_ocr_dataset` = 0 plików), przetwarzany **wyłącznie lokalnie** przez izolowany mostek HMAC Ollama (`bwrap --unshare-net`, wagi RO, `qwen3-vl:8b-instruct`, budżet zewnętrznych API = **0 USD**, 0 pobranych modeli) bez modyfikacji oryginałów (`verify_originals_intact = True`). W repozytorium i raportach zapisano wyłącznie **niespersonalizowane metryki zbiorcze** (zero zdjęć, zero transkrypcji i zero fragmentów notatek).
> **Nie deklaruje się jeszcze rzeczywistej dokładności OCR:** status referencji wynosi **`reference_pending`** (`canDeclareAccuracy = false`) do czasu zaimportowania zweryfikowanych przez właściciela niezależnych transkrypcji z `private_ocr_dataset/reference/`.

#### 1. Podział deterministyczny (6 / 2 / 2) i obserwacja formatu plików

- [dataset.py](../tools/ocr/real_benchmark/dataset.py) generuje lokalny manifest `private_ocr_dataset/manifest.json` (nieśledzony przez Git) z sumami SHA-256, wymiarami, wykrytym formatem kontenera, rozpiętością oświetlenia i deterministycznym podziałem warstwowym po orientacji i położeniu w sekwencji:
  - **Zbiór deweloperski (`dev`, 6 stron):** 5 stron pionowych (`1152×1536`) + 1 strona pozioma obrócona o 90° (`1536×1152`), rozpiętość oświetlenia `34,6–79,5`.
  - **Zbiór walidacyjny (`val`, 2 strony):** 1 strona pionowa + 1 strona pozioma z silnym cieniem (`82,1`).
  - **Zbiór końcowy (`final`, 2 strony):** 1 strona pionowa z najsilniejszym cieniem (`90,1`) + 1 strona pozioma obrócona o 90° — **ściśle zamrożony i ani razu nieużyty** podczas optymalizacji (`FINAL HOLDOUT TOUCHED: []`).
- **Istotna obserwacja inżynieryjna:** wszystkie 10 plików `.jpg` z rzeczywistego materiału posiadało w rzeczywistości kontener binarny **WebP (`RIFF....WEBP`)** z `exifOrientation = 1` (brak znacznika EXIF mimo rzeczywistego obrotu o 90° na 3 stronach). W harnessie benchmarku obrazy są bezstratnie dekodowane w pamięci do czystego PNG bez modyfikacji oryginałów; w produkcyjnym `Image::prepare_with_options` warto w kolejnym etapie rozważyć bezpieczną obsługę wejścia WebP (obecnie aplikacja obsługuje PNG/JPEG).

#### 2. Pomiar bazowy vs prompt `ocr-math-transcribe-v3` i badanie przygotowania zdjęć (`dev`, 6 stron)

W [ocr.rs](../src-tauri/src/ai/ocr.rs) i [http_stream.rs](../src-tauri/src/ai/http_stream.rs) wdrożono wersjonowany prompt **`ocr-math-transcribe-v3`** zgodny ze wszystkimi zasadami wiernej transkrypcji (zakaz rozwiązywania/poprawiania błędów autora/dopowiadania brakujących elementów macierzy, jawne oznaczanie nieczytelności i obciętych krawędzi, rozróżnienie wykresów od ozdobników, oddzielna reprezentacja czytelnych skreśleń, pełna zgodność ze schematem JSON i KaTeX). W [preprocess.py](../tools/ocr/real_benchmark/preprocess.py) zaimplementowano 8 osobno zapisywanych wariantów przygotowania obrazu (z weryfikacją zachowania cienkich kresek ułamkowych, minusów i kropek w [test_real_benchmark_preprocess.py](../tests/ocr/test_real_benchmark_preprocess.py)).

Kluczowe odkrycie podczas badania orientacji: jednostrzałowe zapytanie VLM o kąt obrotu powodowało fałszywe obroty o 90° na stronach już pionowych (co wywoływało pętle powtórzeń 81 s). Zastąpiono je **konsensusowym detektorem orientacji** (testującym jawnie obrócone miniatury pod kątem poprawności odczytu w poziomie: `0°/180°` najpierw dla stron pionowych, `90°/270°` najpierw dla poziomych), który poprawnie wyznaczył orientację wszystkich stron `dev` i `val`.

| Wariant (`dev`, `n = 6`, `qwen3-vl:8b-instruct`, izolowany mostek HMAC) | Prompt | JSON OK | Składnia OK (norm.) | KaTeX czysty | Bloki | Macierze | `cases` | Znaki wyjścia | Śr. czas | Szczyt VRAM |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Bazowy (`v0_raw_png`, `ctx=8192, pred=6144`)** | `ocr-pl-math-v2` | `4/6` (2× `length` 111 s) | `3/6` | `3/6` | 21 | 1 | 8 | 2 625 | 48 511 ms | 8 760 MiB |
| `v0_raw_png` (`ctx=12288, pred=4096`) | `ocr-math-transcribe-v3` | `5/6` | `3/6` | `3/6` | 20 | 4 | 0 | 3 229 | 21 256 ms | 9 281 MiB |
| `v1_orient` (konsensus orientacji) | `ocr-math-transcribe-v3` | `4/6` | `3/6` | `3/6` | 6 | 0 | 4 | 2 344 | 32 962 ms | 9 231 MiB |
| `v2_orient_illum` (+ normalizacja oświetlenia) | `ocr-math-transcribe-v3` | `5/6` | `4/6` | `4/6` | 17 | 3 | 0 | 1 852 | **6 777 ms** | 9 339 MiB |
| `v3_orient_illum_contrast` (+ lokalny kontrast) | `ocr-math-transcribe-v3` | `5/6` | `4/6` | `4/6` | 27 | 4 | 0 | 3 084 | 10 093 ms | 9 369 MiB |
| `v4_orient_illum_crop_persp` (+ kadr/perspektywa) | `ocr-math-transcribe-v3` | `4/6` | `3/6` | `3/6` | 22 | 6 | 0 | 2 241 | 32 540 ms | 9 301 MiB |
| `v5_orient_illum_skew_curve` (+ prostowanie/krzywizna) | `ocr-math-transcribe-v3` | **`6/6`** | `4/6` | `3/6` | **32** | 3 | **4** | 3 564 | 8 168 ms | 9 244 MiB |
| **`v6_orient_illum_denoise` (+ filtr krawędziowy 3×3)** | `ocr-math-transcribe-v3` | **`6/6`** | **`5/6`** | **`4/6`** | 27 | **5** | 0 | **4 505** | 10 462 ms | 9 309 MiB |
| `v7_orient_illum_res125` (`1,25×`, `1440×1920`) | `ocr-math-transcribe-v3` | `5/6` | `5/6` | `4/6` | 21 | 5 | 2 | 3 145 | 23 996 ms | 9 464 MiB |
| `v8_orient_illum_res075` (`0,75×`, `864×1152`) | `ocr-math-transcribe-v3` | **`6/6`** | **`5/6`** | **`4/6`** | 25 | 4 | **4** | 4 207 | 9 442 ms | 9 403 MiB |

- **Wpływ przygotowania obrazu:** połączenie konsensusowej orientacji, miękkiej normalizacji oświetlenia (bez binaryzacji niszczącej cienkie kreski) i krawędziowego odszumiania (`v6_orient_illum_denoise`) wyeliminowało pętle powtórzeń (`repRatio = 0.0` na wszystkich 6 stronach), podniosło kompletność JSON z `4/6 → 6/6`, skróciło średni czas z `48,5 s → 10,5 s` (**4,6× szybciej**) i zwiększyło objętość transkrypcji z `2 625 → 4 505` znaków.
- **Rozdzielczość:** powiększenie `1,25×` podniosło liczbę tokenów wejściowych (`2 361 → 3 333`) i wydłużyło inferencję bez poprawy stabilności; zmniejszenie `0,75×` było szybkie (`9,4 s`, `6/6` JSON), ale **nie jest rekomendowane domyślnie przed weryfikacją na zatwierdzonych referencjach**, aby nie ryzykować utraty drobnych indeksów, wykładników i minusów.

#### 3. Porównanie eksperymentalnych strategii OCR (A, B, C) oraz sweep `num_ctx` / `num_predict`

Wszystkie trzy strategie zaimplementowano w [strategies.py](../tools/ocr/real_benchmark/strategies.py) (z testami syntetycznymi w [test_real_benchmark_strategies.py](../tests/ocr/test_real_benchmark_strategies.py)) i uruchomiono na wariancie `v6_orient_illum_denoise`:

| Eksperyment (`v6_orient_illum_denoise`, `ocr-math-transcribe-v3`) | Podzbiór | JSON OK | Składnia OK | KaTeX czysty | Bloki | Macierze | `cases` | Znaki | Śr. czas | Szczyt VRAM | Szczyt RAM |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Strategia A · Cała strona** (`ctx=12288, pred=4096`) | `dev` (6) | `5/6` | `2/6` | `2/6` | 27 | 7 | 0 | 3 220 | 22 100 ms | 9 180 MiB | 5 080 MiB |
| **Strategia B · Osobne bloki (2–3 pasy z nakładką)** | `dev` (6) | **`6/6`** | `2/6` | `2/6` | **63** | **9** | **6** | **5 572** | **14 740 ms** | 9 153 MiB | 8 600 MiB |
| **Strategia C · Hybrydowa (A + trudne fragmenty)** | `dev` (6) | **`6/6`** | **`3/6`** | **`3/6`** | 32 | 7 | 0 | 3 770 | 38 028 ms | 9 180 MiB | 9 523 MiB |
| **Strategia A · Cała strona** | `val` (2) | `2/2` | `1/2` | `1/2` | 28 | 0 | 0 | 2 224 | 15 438 ms | 9 134 MiB | 5 079 MiB |
| **Strategia B · Osobne bloki** | `val` (2) | `2/2` | `1/2` | `1/2` | 20 | 0 | 0 | 1 606 | **13 047 ms** | 9 173 MiB | 3 445 MiB |
| **Strategia C · Hybrydowa** | `val` (2) | `2/2` | `1/2` | `1/2` | **35** | **1** | **2** | **2 454** | 22 466 ms | 9 134 MiB | 5 079 MiB |
| **Parametry A:** `num_ctx=8192, num_predict=4096` | `dev` (6) | **`6/6`** | **`5/6`** | **`5/6`** | 41 | 4 | 2 | 4 079 | 11 087 ms | **8 577 MiB** | 5 081 MiB |
| **Parametry A:** `num_ctx=8192, num_predict=6144` | `dev` (6) | **`6/6`** | `3/6` | `2/6` | 54 | **18** | 0 | **5 881** | 11 787 ms | **8 577 MiB** | 3 683 MiB |
| **Parametry A:** `num_ctx=12288, num_predict=6144` | `dev` (6) | `5/6` | `4/6` | `4/6` | 20 | 2 | 0 | 2 672 | 27 692 ms | 9 188 MiB | 5 078 MiB |
| **Parametry A:** `num_ctx=16384, num_predict=8192` | `dev` (6) | **`6/6`** | **`5/6`** | `4/6` | 21 | 3 | 0 | 3 663 | **9 765 ms** | 9 710 MiB | 5 079 MiB |

**Wnioski techniczne (przed uzyskaniem transkrypcji referencyjnych):**
- **Brak z góry założonego zwycięzcy wśród strategii A/B/C:** na `dev` strategia B była najszybsza (`14,7 s`, 0 pętli, maks. `19,7 s`) i wydobyła ponad 2× więcej treści niż bazowa A (`5 572` vs `2 625` znaków), podczas gdy strategia C uratowała nieudany przebieg A na `page-04` (`3/6` czystego KaTeX), a na `val` strategia C odzyskała więcej złożonych struktur (macierz + funkcje przedziałowe) kosztem dłuższego czasu (`22,5 s` vs `13,0 s`). Ostateczne rozstrzygnięcie dokładności między A, B i C nastąpi dopiero po uruchomieniu `eval-refs` na zatwierdzonych transkrypcjach referencyjnych.
- **Wpływ `num_ctx` i `num_predict`:** po poprawie orientacji i oświetlenia typowa strona odręczna mieści się w `2 361` tokenach wejścia + `237–1 167` tokenach wyjścia, więc `num_ctx=8192, num_predict=4096` oszczędza `~1,1 GiB` VRAM względem `16384` (`8,38 GiB` vs `9,48 GiB`) i ogranicza koszt sporadycznych pętli przy `temperature=0.2` (odnotowano zauważalną wariancję międzypowtórzeniową przy `temperature=0.2`, co warto zestawić z `temperature=0.0` po otrzymaniu referencji).
- **Gotowość metryk i importu referencji:** po umieszczeniu zatwierdzonych przez właściciela transkrypcji w `private_ocr_dataset/reference/` (z `sourceSha256` i `ownerVerified: true`, z twardą blokadą odrzucającą odpowiedzi `qwen`/`ollama` w [reference_import.py](../tools/ocr/real_benchmark/reference_import.py)), pełny zestaw metryk z [metrics.py](../tools/ocr/real_benchmark/metrics.py) (CER/WER surowe i kanoniczne z rozróżnieniem równoważności składniowej LaTeX, symbole matematyczne, macierze, znaki `+/-`, indeksy/wykładniki, warunki `cases`, pominięcia, halucynacje, składnia KaTeX, kolejność bloków, nieczytelności, czas i zasoby) uruchamia jedno polecenie:
  ```bash
  PYTHONPATH=tools/ocr python3 -m real_benchmark.cli eval-refs --run private_ocr_dataset/runs/<plik>.json
  ```


## v10.4 · Cloud OCR

Infrastruktura umożliwia przyszłe porównanie OpenAI, Anthropic i Gemini z lokalnym Ollama. Przyjęto wspólną politykę transkrypcji, wersjonowane kontrakty i nienaruszony podział dev/val/final. Nowy tryb import-cloud odczytuje zatwierdzone próby z lokalnej bazy SQLite i wiąże je z przygotowanym SHA-256 oraz identyfikatorem strony. Eval-refs wymaga niezależnych referencji, a compare-cloud zestawia czasy, koszty, statusy i zgodność wyników między powtórzeniami. Metryka struktury ułamków uzupełnia metryki macierzy, znaków, CER/WER, kompletności i halucynacji. Wszystkie próby wykonano na mockach i danych syntetycznych. Brak płatnych wywołań i wyników jakościowych chmury. [Instrukcja benchmarku i źródła API](CLOUD_OCR.md).
