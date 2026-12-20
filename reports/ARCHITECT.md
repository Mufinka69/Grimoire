# Architektura · v10.4.1

Baza `review/v10.4` (`93d04673`), gałąź `review/v10.4.1`. Właściciel odebrał interfejs v10.4 z uwagą o folderach i zlecił audyt Cloud OCR. Zachowano schemat SQLite 10 i dotychczasowe zależności. Zmiany po stronie Rust, portu OCR TypeScript i widoku odpowiadają ustaleniom niezależnego recenzenta oraz kryteriom nawigacji.

```mermaid
flowchart TD
    Preview["Kanoniczny PNG i podgląd"] --> Crop{"Kadr zastosowany?"}
    Crop -->|Tak| Manifest["PreparedOcr + SHA-256 + requestVersion"]
    Crop -->|Nie| Hold["Zablokowany OCR, wyzerowana zgoda"]
    Manifest --> Check["IPC: hash, jednokrotne przejęcie, budżet"]
    Check --> Credential["Rewizja klucza"]
    Credential --> Dialog{"Natywne okno GTK: kadr, odbiorca, koszt"}
    Dialog -->|Odmowa / anulowanie| Cancel["Unieważniona próba"]
    Dialog -->|Akceptacja| Admit["Chat: rewizja klucza + rezerwacja w transakcji"]
    Admit --> Request["Provider: HTTPS, limit czasu i wyjścia"]
    Request --> Usage["Walidacja JSON i rozliczenie liczników"]
    Usage --> Ledger[("SQLite: próba i koszt")]
    Usage -->|Błąd zapisu| Block["Znane przekroczenie + blokada chmury w sesji"]
    Ledger --> Draft["Szkic, surowe wyjście, historia"]
```

- `confirmedByUser` jest sygnałem z interfejsu. Natywne okno zatwierdzające jest oddzielną granicą zaufania dla chmury. Obraz w oknie pochodzi z przejętego manifestu i jest dekodowany przez Rust poza wątkiem GUI. GTK wyświetla przygotowane piksele i pełny digest; okno ma bezpieczną domyślną odmowę, obsługę zamknięcia, cancel i ograniczony czas oczekiwania. Tylko jedna natywna prośba o zgodę może jednocześnie oczekiwać na decyzję. `Chat` sprawdza jeszcze raz rewizję klucza i budżet przed wysyłką. Próby lokalne korzystają z wcześniejszej ścieżki.
- `requestVersion` w JSON manifestu pozwala zachować porównywalność historycznych prób po aktualizacji konfiguracji Claude/Gemini. Opcjonalność pola zachowuje odczyt dawnych manifestów. Port TS pokazuje wersję w szczegółach w istniejącym widoku OCR.
- Rezerwacja w chmurze korzysta z pełnego rozmiaru tekstu stałego i schematu, wyceny obrazu oraz limitu wyjścia z 20% zapasem. Standardowa kwota z raportowanych tokenów może zwalniać rezerwację w poprawnie zakończonej próbie. Niespójny lub częściowy raport zachowuje co najmniej rezerwację, a większy znany koszt jest rejestrowany jako conservative. W razie błędu rozliczenia `ActiveGuard` utrzymuje znane przekroczenie, próbuje utrwalić przerwaną próbę i blokuje kolejne płatne dopuszczenia w sesji. Zmiana chwili naliczenia czasu oddziela oczekiwanie na decyzję od czasu wykonania.
- Widok kadrowania wstrzymuje wysyłkę przy roboczej selekcji i przy zmienionych polach liczbowych. Odmowa i nieudana transformacja zachowują poprzedni obraz z wyzerowaną zgodą. Dopasowanie pokazuje cały kadr. Historyczny wynik i ręczna redakcja pozostają chronione przed ucięciem przy dołączaniu i oznaczaniu niepewności. Strukturalna walidacja błędnego LaTeX ogranicza liczbę diagnostyk.
- Biblioteka korzysta z istniejących `selectFolderOnly`, `toggleExpand` i `useIds("expanded")`. Jedno kliknięcie wiersza folderu przełącza rozwinięcie i wskazuje go jako aktywny. Strzałka, menu, klawiatura i próg przeciągania korzystają z istniejącej obsługi. Stan rozwinięcia jest odczytywany z Web Storage w nowej sesji aplikacji. Breadcrumbs zachowują wcześniejszy sposób nawigacji.
- Import benchmarku sprawdza zakres zamrożonego zbioru, zgodność trwałej autoryzacji i manifestu, a ewaluacja wymaga jawnego potwierdzenia referencji oraz dopuszczonych ID.

[Integracja i źródła API](../docs/CLOUD_OCR.md) · [Przegląd](REVIEWER.md) · [Próby](TEST_RESULTS.md). Kolejny etap wymaga odrębnej decyzji właściciela po niezależnej recenzji ChatGPT.

---

# Architektura · v10.4

Baza review/v10.3.2 a3fef58, gałąź review/v10.4. Rozszerzono istniejący port Provider/Registry i ledger bez nowych zależności oraz migracji (schemat 10).

```mermaid
flowchart LR
    UI["OcrWorkspace / port TS"] --> IPC["Rust: prepare, budget, run, cancel"]
    IPC --> Canonical["Kanoniczny PNG / SHA-256"]
    Canonical --> Manifest["PreparedOcr"]
    Manifest --> Gate["Chat: zgoda i rezerwacja"]
    Secret["SystemCredentialStore"] --> Gate
    Gate --> Registry["ProviderRegistry"]
    Registry --> OpenAI["Responses"]
    Registry --> Anthropic["Messages"]
    Registry --> Gemini["GenerateContent"]
    Registry --> Local["Ollama / fixture"]
    Registry --> Sink["OcrSink"]
    Sink --> DB[("SQLite: ai_attempts, ai_sessions")]
    Sink --> Draft["Surowy JSON + LaTeX i niepewność"]
    Draft --> UI
```

- Wspólny OcrQueue chroni atomowe przejście manifestu do aktywnej próby. Blokada kosztu sesji wynika z istniejącego ledgeru, z limitem pojedynczej próby odczytywanym z konfiguracji procesu. Po rozpoczęciu HTTP koszt może powstać także po anulowaniu lub błędzie.
- Uprawnienia IPC rozszerzono jedynie o komendy cloud OCR w oknie main. Klucze są dostępne przez istniejące komendy magazynu sekretów. Endpointy produkcyjne są stałe, mocki mają osobne konstruktory dostępne tylko w testach.
- Wszystkie importowane obrazy są spłaszczane na białym tle, a chmura przyjmuje wyłącznie dokładny kanoniczny PNG użyty w podglądzie. Nie ma wysyłki oryginalnego pliku, metadanych ani ukrytego RGB pod alfą.
- JSON Schema w API, lokalna walidacja typów, niepustej treści, liczby bloków i współrzędnych. Zachowano surowy tekst także gdy strumień jest niekompletny. Koperta odpowiedzi w polu response dla cloud OCR zawiera czas, surową odpowiedź, LaTeX i normalizacje. Nie opublikowano szkicu bez poprawnego zakończenia.
- Późniejsze warstwy Digital Ink i Document Annotation będą wymagać stabilnych współrzędnych dokumentu, wektorowych operacji/rewizji, kotwic dla ponownego składu LaTeX i jawnej obsługi konfliktów. Analiza została dodana do ARCHITECTURE.md; implementacja pozostaje poza bieżącym etapem.

[Źródła API, cennik, konfiguracja i benchmark](../docs/CLOUD_OCR.md) · [Architektura aplikacji](../docs/ARCHITECTURE.md)

---

# Architektura · v10.3.2

## v10.3.2 · Uproszczenie nagłówka biblioteki i poprawka bezpieczeństwa OCR (18 grudnia 2026 r.)

Na gałęzi `review/v10.3.2` (utworzonej z `review/v10.3.1` `f7af105`, commit implementacji i testów `e3f0518f4b0551673d8fbdad208ed6494da18650`) wprowadzono dwie precyzyjne zmiany frontendowe bez zmian w backendzie Rust, schemacie SQLite v10, uprawnieniach IPC ani zależnościach:

- **Kompaktowy nagłówek biblioteki i rozwijana wyszukiwarka (`LibraryList.tsx`, `App.tsx`, `App.css`):**
  - Scalono górny pasek panelu biblioteki do jednego rzędu `.library-header`: napis `Biblioteka` (`#library-title`) po lewej oraz pasek `role="toolbar"` z czterema jednolitymi przyciskami ikon (`28 × 28 px`, przy szerokości panelu ≤ 220 px przez `@container` płynnie zmniejszane do `24 × 24 px`, mieszcząc się bez zawijania i przepełnienia już przy minimalnych `176 px`): `Szukaj — Ctrl+P`, `Nowa notatka`, `Nowy folder`, `Importuj dokument`. Usunięto duży przycisk `.primary-button` oraz stale widoczne pole wyszukiwania.
  - Każda ikona ma opisową etykietę `aria-label` i natychmiastową podpowiedź CSS (`[data-tooltip]::after`, wyrównaną do prawej krawędzi przycisku wewnątrz panelu, widoczną zarówno po najechaniu `:hover`, jak i po uzyskaniu fokusu klawiaturą `:focus-visible`).
  - Pole wyszukiwania (`#library-search-box`) jest domyślnie ukryte i rozwija się bezpośrednio pod `.library-header` (nad dotychczasowymi breadcrumbs, które pozostały na miejscu) po kliknięciu lupy lub naciśnięciu `Ctrl+P` (z pominięciem pól edycji, `.cm-editor` i otwartych dialogów). Zapamiętywanie i odtwarzanie `savedScrollTop` przy zamykaniu wyszukiwarki chroni pozycję przewijania drzewa. `Escape` zamyka wyszukiwarkę wyłącznie wtedy, gdy nie jest otwarte nadrzędne menu (`Plik`, menu kontekstowe) ani dialog modalny, i zatrzymuje propagację, aby w trybie kompaktowym nie zamknąć równocześnie całej szuflady.
- **Poprawka bezpieczeństwa niewyeksportowanej transkrypcji OCR (`OcrWorkspace.tsx`, `App.tsx`):**
  - Zewnętrzna recenzja `v10.3.1` słusznie wskazała, że `load(file)` sprawdzało wyłącznie `dirty` (`source !== (exported ?? proposal?.latex ?? "")`), przez co niewyeksportowany wynik OCR bez ręcznej edycji mógł zostać zastąpiony bez ostrzeżenia przy imporcie kolejnego zdjęcia lub wczytaniu próbki.
  - Wprowadzono spójny predykat `hasUnsavedWork = hasUnsavedResult || Boolean(pendingRun)` (gdzie `hasUnsavedResult = Boolean(source.trim() && source !== exported)`) obejmujący **wszystkie** ścieżki: `load(file)` (zarówno `Importuj zdjęcie`, jak i `Wczytaj próbkę`), ponowne uruchomienie OCR (`recordCompletedTranscription` kieruje nowy wynik do historii i banera `pendingRun` zamiast nadpisywać edytor), `applyHistoryEntry` (zawsze zachowuje poprzednią treść do przywrócenia), `loadRawModelOutput` oraz zamykanie okna (`closeGuardRef`, `×`, `Anuluj`, `Escape`, kliknięcie tła, `beforeunload`, `onCloseRequested`).
  - Błąd dekodowania/importu nowego pliku nie wywołuje gałęzi `apply()` w `run()`, więc poprzednie zdjęcie, transkrypcja, historia i stan edytora pozostają nienaruszone. W `App.tsx` przywracanie fokusu w `closeOcr()` zamieniono na synchroniczne, eliminując opóźnione przejęcie fokusu po zamknięciu okna OCR.

---

## Archiwum · Architektura · v10.3.1

## v10.3.1 · Dopracowanie ergonomii i nawigacji (18 grudnia 2026 r.)

Na gałęzi `review/v10.3.1` (utworzonej z `review/v10.3` `70ec516`, commit implementacji `43cc9af055273afab04e0a285364e8b26ac2ee68`) dopracowano ergonomię warstwy frontendowej bez zmian w backendzie Rust, schemacie SQLite (pozostaje v10), uprawnieniach IPC ani manifestach zależności (`0` nowych paczek npm/Cargo):

- **Nawigacja po folderach i stabilność drzewa (`tree.ts`, `LibraryList.tsx`, `LibraryTree.tsx`):**
  - Usunięto warunkowy przycisk strzałki „W górę” (`ArrowUp`) z wnętrza `.library-scroll`, który powodował pionowe skoki drzewa przy zmianie aktywnego folderu.
  - Dodano `treeIndex.trail(folderId)` (iteracyjne wyznaczanie ścieżki przodków z ochroną przed cyklami) oraz stały jednowierszowy pasek `<nav className="library-breadcrumbs" aria-label="Ścieżka folderu">` (wysokość 30 px, poza `.library-scroll`, bez zawijania). Długie ścieżki (> 2 poziomy zagnieżdżenia) zwijają środkowe segmenty pod klikalnym `…` (`Pokaż pełną ścieżkę`), a każdy segment przycina nazwę przez `text-overflow: ellipsis` z pełnym `title` oraz automatycznym przewinięciem paska w prawo do aktywnego folderu. Elementy ścieżki służą także jako cele upuszczania (`data-folder`).
  - Rozdzielono **zaznaczanie folderu** (pojedyncze kliknięcie na etykietę `[role="treeitem"]`, `Space`, kliknięcie segmentu breadcrumbs) od **rozwijania/zwijania** (osobny przycisk szewronu `.tree-chevron`, dwuklik, `ArrowRight`/`ArrowLeft`, polecenie „Rozwiń”/„Zwiń” z menu kontekstowego). `reveal()` nie wywołuje nadmiarowych zapisów `setOpen`, gdy przodkowie są już rozwinięci, a `onContextMenu` używa `focus({ preventScroll: true })`, zachowując dokładną pozycję `scrollTop`.
- **Stały przycisk zwijania biblioteki (`App.tsx`, `App.css`):**
  - Przeniesiono przełącznik panelu biblioteki do lewego górnego rogu `.app-header` (`.sidebar-toggle`, stały wymiar 36 × 36 px, ikona `PanelLeft`, stabilne `aria-label="Biblioteka"` + `aria-expanded`), usuwając duplikaty przycisku z prawego paska narzędzi i nagłówka panelu bocznego. Zwijanie i rozwijanie zachowuje identyczną pozycję przycisku oraz nie przesuwa paska narzędzi. Skrót `Ctrl+B` pozostał aktywny z pominięciem pól edycji, `.cm-editor` i otwartych dialogów.
- **Okno transkrypcji OCR (`App.tsx`, `OcrWorkspace.tsx`, `ocr.css`):**
  - Wydzielono przyklejony nagłówek `.ocr-dialog-header` z wyraźnym przyciskiem `×` w prawym górnym rogu (`aria-label="Zamknij okno transkrypcji"`, `title="Zamknij (Esc)"`), usunięto nieintuicyjny przycisk `← Powrót` z paska narzędzi oraz dodano dolny pasek akcji `.ocr-footer-actions` z `Anuluj` i `Eksportuj .tex`.
  - Rozdzielono wykrywanie ręcznej korekty (`dirty`) od ochrony niezapisanego wyniku transkrypcji (`hasUnsavedResult = Boolean(source.trim() && source !== exported)`), dzięki czemu zamknięcie okna (`×`, `Anuluj`, `Escape`, kliknięcie tła, zamknięcie okna aplikacji) chroni zarówno surowy nieeksportowany wynik OCR, jak i poprawki użytkownika.
  - Usunięto lukę pozostawiającą uruchomiony lokalny OCR po zamknięciu/odmontowaniu: `abortAllOcrWork()` i efekt czyszczący anulują zarówno `active.current` (`AbortController`), jak i `activeLocalAttemptId.current` (IPC `ai_ocr_ollama_cancel`) oraz oczekujący manifest `currentManifestRef.current`.
- **Jednolite automatyczne zamykanie menu (`menuBus.ts`, `App.tsx`, `LibraryMenu.tsx`, `LibraryList.tsx`):**
  - Zastąpiono `<details className="file-menu">` kontrolowanym menu z przyciskiem `.file-menu-trigger` i panelem `.file-menu-content` (nawigacja `ArrowUp`/`ArrowDown`/`Home`/`End`), a menu kontekstowe biblioteki przełączono na niemodalny `<dialog>.show()` w stałej warstwie (`position: fixed; z-index: 30`) z oddzielnymi funkcjami `closeMenu` i `closeForm`.
  - Oba menu podłączono do lekkiej szyny `menuBus.ts` (`dismissOtherMenus` / `onDismissMenus`) oraz globalnych nasłuchów w fazie capture (`pointerdown` poza menu, `focusin` poza menu, `Escape`, `blur`, `resize` / przewinięcie drzewa), zapewniając natychmiastowe zamknięcie w jednym kliknięciu przy przejściu do innej części aplikacji lub otwarciu innego menu.
- **Usunięcie panelu „Tytuł i folder” i maksymalizacja przestrzeni edytora (`NoteWorkspace.tsx`, `App.tsx`, usunięto `PdfMetadata.tsx`):**
  - Usunięto zduplikowane formularze zarządzania tytułem i folderem z obszaru edytora notatek i czytnika PDF. Nagłówek dokumentu wyświetla wyłącznie ścieżkę folderu (`.document-kind`) oraz tytuł (`#document-title`). Zmiana nazwy odbywa się przez bibliotekę, menu kontekstowe oraz skrót `F2` (zarówno w drzewie, jak i globalnie dla aktywnego dokumentu poza polami edycji i `.cm-editor`), a przenoszenie przez przeciąganie lub menu kontekstowe. Zagęszczono obramowanie nagłówka i zwiększono wysokość pola edytora i podglądu KaTeX bez pełnego redesignu graficznego.

---

## Archiwum · Architektura · v10.3

## v10.3 · L10.3a

Wbudowane dekodery obsługiwały wyłącznie JPEG i PNG. Dodano wąski dekoder Rust `image-webp` 0.2.5 oraz pośrednio `byteorder-lite` i `quick-error`. Zwiększa kod binarny i powierzchnię dekodowania, działa offline po zbudowaniu, bez zewnętrznego procesu ani pełnego pakietu formatów. W obu warstwach sprawdzamy RIFF, ramkę i płótno, odrzucamy animacje oraz zachowujemy limity 8 MiB, 8192 px i 16 mln pikseli. Natywna ścieżka sprawdza bufor wynikowy do 64 MiB i koduje czysty PNG. Uprawnienia i formaty dostawców bez zmian.

## v10.3 · L10.3b

Migracja 0010 dodaje kolumny trashed do folders, notes i documents w istniejącej transakcji z kopią profilu. Zachowujemy numery rewizji, FK, obiekty i indeksy. IPC library_set_trashed operuje na rodzaju i ID. Odmawia ukrycia niepustego folderu oraz odtworzenia bez rodzica. library_list_trash stronicuje metadane. library_rename_folder zmienia wyłącznie nazwę po walidacji. Elementy o identycznych tytułach zachowują odrębne UUID. Zmiana folderu korzysta z transakcyjnej kontroli przodków.

## v10.3 · L10.3c

- Widok korzysta z LibraryPort i dotychczasowych portów PDF. tree.ts indeksuje logiczne foldery i pozycje według ID, zapamiętuje ścieżki, buduje widoczne wiersze iteracyjnie, łączy dopasowanie fragmentu nazwy z FTS notatek. Nie czyta plików z dysku. Dotychczasowy indeks pełnej treści PDF pozostaje w czytniku.
- Panel pobiera stronicowane metadane po 100, przerywa kolejne odczyty po zmianie zapytania. W pamięci pozostają metadane całego drzewa. Przy każdej zmianie źródła edytor nie renderuje ponownie panelu. Lokalnie w Web Storage zapisujemy ID rozwiniętych folderów, ulubionych, do ośmiu ostatnich dokumentów oraz szerokość i ustawienia sekcji. Czyszczenie Web Storage usuwa te preferencje. Dane dokumentów pozostają w profilu SQLite.
- Kliknięcie wybiera dokument lub rozwija folder. Polecenia z menu, F2, Delete oraz przeciąganie wskaźnikiem korzystają ze wspólnej walidacji. Kontrola cyklu w Rust jest rozstrzygająca. Przeniesienie nie nadpisuje tytułu notatki. Zapis aktywnej notatki używa kontrolera szkicu, pozostałych ich aktualnej generacji. PDF pobiera aktualne metadane. Przy usuwaniu aktywnego dokumentu wymagamy opróżnienia kolejki zapisu, zachowania pozycji czytnika i zatrzymania składu.
- Plik LaTeX odpowiada istniejącej notatce ze źródłem LaTeX. Nie dodano importu osobnych plików .tex. Zdjęcie i kadr pozostają w sesji OCR, bez fikcyjnej pozycji w bazie. Bez synchronizacji, pracy w chmurze i nowej identyfikacji wizualnej.

---

## Archiwum · Architektura · v10.2 (benchmark rzeczywistych notatek matematycznych, prompt v3, strategie A/B/C, przygotowanie zdjęć i UX porównywania)

## Rozszerzenie v10.2 · benchmark rzeczywistych notatek matematycznych (17 grudnia 2026 r.)

Na gałęzi `review/v10` (kontynuacja od `e69fa47`, bez scalania do `master`, budżet zewnętrznych API = **0 USD**, 0 pobranych modeli, **zero prywatnych zdjęć ani transkrypcji w repozytorium**) zrealizowano architekturę benchmarku rzeczywistych notatek odręcznych oraz rozszerzono prompt, przygotowanie zdjęć i interfejs OCR bez osłabiania granic bezpieczeństwa (izolacja sieciowa `bwrap --unshare-net`, wagi RO, wzajemne uwierzytelnienie HMAC-SHA256, autoryzacja dokładnych bajtów SHA-256 i brak zmian migracji `0001..0009`):

| Obszar | Implementacja i granice architektoniczne |
|---|---|
| **Izolacja prywatnego zbioru i podział 6/2/2** | Dodano `private_ocr_dataset/` do [.gitignore](../.gitignore) (zweryfikowano `git ls-files private_ocr_dataset` = 0). [dataset.py](../tools/ocr/real_benchmark/dataset.py) utrzymuje oryginały w `private_ocr_dataset/images/` wyłącznie do odczytu (`verify_originals_intact`), buduje lokalny manifest `private_ocr_dataset/manifest.json` z sumami SHA-256 i deterministycznym warstwowym podziałem `6 dev / 2 val / 2 final` (zbiór `final` jest twardo blokowany bez jawnego `--allow-final` i nie był użyty w żadnej optymalizacji). Wykryto realny przypadek brzegowy kontenerów: wszystkie 10 plików `.jpg` ma binarny kontener **WebP** bez znacznika EXIF mimo fizycznego obrotu o 90° — odnotowano jako przyszły kandydat do bezpiecznego dekodowania w Rust po recenzji. |
| **Wersjonowany prompt `ocr-math-transcribe-v3`** | Zaktualizowano `POLICY_VERSION`, `POLICY` ([ocr.rs](../src-tauri/src/ai/ocr.rs)) oraz `OCR_JSON_FORMAT_INSTRUCTION` ([http_stream.rs](../src-tauri/src/ai/http_stream.rs)) zgodnie z pełnymi zasadami wiernej transkrypcji (zakaz rozwiązywania/poprawiania błędów autora/dopowiadania komórek macierzy, jawne oznaczanie nieczytelności i obciętych krawędzi, rozróżnienie wykresów od ozdobników, osobna reprezentacja czytelnych skreśleń) przy zachowaniu JSON Schema `ordered-blocks-pixel-rect-v1`, zasad KaTeX i izolacji treści obrazu jako danych. |
| **Przygotowanie zdjęć zachowujące cienkie kreski** | [preprocess.py](../tools/ocr/real_benchmark/preprocess.py) zapisuje osobno 8 wariantów obrazu (`v1_orient`..`v8_orient_illum_res075`) w czystym `PIL` + `numpy` bez nowych zależności. Wprowadzono **konsensusowy detektor orientacji** (jawna weryfikacja odczytu w poziomie na obróconych miniaturach zamiast podatnego na fałszywe obroty jednostrzałowego pytania VLM), miękką normalizację oświetlenia bez destrukcyjnej binaryzacji, lokalny kontrast, zachowawcze kadrowanie/perspektywę, prostowanie krzywizny i krawędziowy filtr 3×3 chroniący 1-pikselowe minusy, kropki i kreski ułamkowe (zweryfikowane syntetycznie w [test_real_benchmark_preprocess.py](../tests/ocr/test_real_benchmark_preprocess.py)). |
| **Eksperymentalne strategie A / B / C i pomiar zasobów** | [runner.py](../tools/ocr/real_benchmark/runner.py) + [strategies.py](../tools/ocr/real_benchmark/strategies.py) + [cli.py](../tools/ocr/real_benchmark/cli.py): wszystkie wywołania idą wyłącznie przez uwierzytelniony mostek HMAC [run-ollama-isolated.sh](../tools/ocr/run-ollama-isolated.sh) z ciągłym próbkowaniem VRAM (`/sys/class/drm/card*/device/mem_info_vram_used`) i RAM (`/proc/*/status` dla `ollama`/`llama-server`). Zaimplementowano: **A** (cała strona), **B** (segmentacja na 2–3 nakładające się pasy blokowe z deduplikacją granic i zachowaniem kolejności czytania), **C** (hybrydowa: cała strona + celowana korekta trudnych/niepewnych/błędnych fragmentów z bezpiecznym zachowaniem Pass 1). |
| **Importer referencji i metryki z równoważnością LaTeX** | [reference_import.py](../tools/ocr/real_benchmark/reference_import.py) importuje niezależne transkrypcje z `private_ocr_dataset/reference/`, wymusza zgodność `sourceSha256` + `ownerVerified: true`, twardo odrzuca jakiekolwiek referencje wygenerowane przez `qwen`/`ollama` i blokuje deklarację dokładności w stanie `reference_pending`. [metrics.py](../tools/ocr/real_benchmark/metrics.py) + [validate_latex_batch.mjs](../tools/ocr/validate_latex_batch.mjs) obliczają pełny zestaw metryk (CER/WER surowe i kanoniczne, symbole mat., wymiary i komórki macierzy, znaki `+/-`, indeksy/wykładniki, warunki `cases`, pominięcia, halucynacje, składnię KaTeX, kolejność bloków, nieczytelności, czas i pamięć). |
| **Rozszerzenie UI OCR bez naruszenia manifestów** | [OcrWorkspace.tsx](../src/features/ocr/OcrWorkspace.tsx), [ImageViewport.tsx](../src/features/ocr/ImageViewport.tsx), [ocr.ts](../src/platform/contracts/ocr.ts), [ocr.css](../src/features/ocr/ocr.css): zachowano istniejący interfejs (zoom 50%–400%, kadrowanie myszą, „Zaawansowane”, automanifest) i dodano wybór strategii A/B/C (z pasami blokowymi dla B i przygotowaniem zaznaczonego fragmentu do ponownego OCR dla C — każdy kadr przechodzi przez natywny Rust R13, nowy `SHA-256`, unieważnienie starego manifestu i ręczną zgodę), **historię wcześniejszych transkrypcji** z porównaniem dwóch strategii obok siebie, ręczne oznaczanie niepewnych fragmentów z podświetlaniem obszarów na zdjęciu oraz bezwarunkową ochronę przed automatycznym nadpisaniem ręcznych poprawek użytkownika. |

## Zmiany architektoniczne i utwardzenie v10.2 (13 grudnia 2026 r.)

Na gałęzi `review/v10` (od warunkowo zaakceptowanego v10.1-fix `39ca075`) wdrożono usprawnienia jakości i użyteczności OCR oraz zamknięto uwagi recenzenta dotyczące launchera i testów migracji, bez osłabiania granic bezpieczeństwa (CSP, HMAC, izolacja, manifesty) ani modyfikowania istniejących migracji SQLite:

| Obszar | Implementacja i granice (v10.2) |
|---|---|
| **Walidacja LaTeX i rozróżnienie błędów składni vs ograniczeń KaTeX** | Rozszerzono [latexPreview.ts](../src/features/editor/latexPreview.ts) (samodzielne środowiska KaTeX: `array`, `cases`, `pmatrix`, `bmatrix` itp., rozpoznawanie standardowych środowisk dokumentowych typu `tabular`/`table`/`itemize` poza matematyką, ignorowanie komentarzy `%`, precyzyjna klasyfikacja `ParseError`) oraz dodano [latexValidation.ts](../src/features/editor/latexValidation.ts) (`validateLatexDocument`). System jawnie rozróżnia `syntax` (błędy składni: niedomknięte `{`/znaczniki, niezgodne `\begin`/`\end`, zagnieżdżone `$`/`$$` w trybie matematycznym lub `tabular`, polskie znaki bez `\text{...}`) od `unsupported` (poprawny LaTeX nieobsługiwany przez KaTeX, np. `\begin{tabular}`, `\mbox`, `\multicolumn`, z podpowiedzią zamiennika i zachowaniem pełnego eksportu `.tex`). W [NotePreview.tsx](../src/features/editor/NotePreview.tsx) i [OcrWorkspace.tsx](../src/features/ocr/OcrWorkspace.tsx) diagnostyki wskazują dokładny wiersz i kolumnę oraz pozwalają jednym kliknięciem przenieść kursor do miejsca błędu w edytorze korekty. |
| **Prompt OCR `ocr-pl-math-v2`, bezpieczna normalizacja i zachowanie surowej odpowiedzi** | Podniesiono `POLICY_VERSION` do `"ocr-pl-math-v2"` ([ocr.rs](../src-tauri/src/ai/ocr.rs), [http_stream.rs](../src-tauri/src/ai/http_stream.rs)) z jawnymi regułami dla tabel (`\begin{array}` bez `$`/`$$` w komórkach, zachowanie nagłówków i nierówności `<`, `>`, `\le`, `\ge`, `\ne`), macierzy, funkcji przedziałowych (`cases`), całek, ułamków, indeksów i polskiego tekstu (`\text{...}` bez `\mbox`). Dodano deterministyczny, czysto składniowy normalizator [ocr_normalize.rs](../src-tauri/src/ai/ocr_normalize.rs) (konwersja prostego `tabular`→`array`, `\mbox`→`\text`, usunięcie nadmiarowych/zagnieżdżonych `$`/`$$`, operatory Unicode→LaTeX, otaczanie gołych polskich słów `\text{...}`), który **nigdy nie modyfikuje** wartości liczbowych, znaków, błędów autora ani bloków `illegible`. `OcrDraft::render_latex()` oraz zapis w SQLite zachowują **niemutowaną surową odpowiedź modelu**, a [ocr_commands.rs](../src-tauri/src/ai/ocr_commands.rs) zwraca zarówno `latex` (znormalizowany), `rawLatex` (dokładna surowa odpowiedź), jak i listę zastosowanych reguł `normalizationNotes` (do wglądu i przywrócenia w „Zaawansowane”). |
| **UX kadrowania, powiększania/przesuwania, „Zaawansowane” i automanifest** | Dodano [ImageViewport.tsx](../src/features/ocr/ImageViewport.tsx): tryby „Przesuwaj” i „Kadruj myszą” (zaznaczanie prostokąta myszą z podglądem wymiarów w pikselach i poprawnym składaniem zagnieżdżonych kadrów), powiększanie `50%–400%` (przyciski + `Ctrl`/kółko) i „Dopasuj”. Szczegóły techniczne (hashe SHA-256, szczegółowa wycena tokenów, kadr liczbowy, `outputCap`, surowa odpowiedź modelu) przeniesiono do zwijanej sekcji `<details>` **„Zaawansowane”**. Przygotowanie niezmiennego manifestu w [OcrWorkspace.tsx](../src/features/ocr/OcrWorkspace.tsx) jest w pełni zautomatyzowane w tle, a każda zmiana zdjęcia, obrotu, kadru, modelu lub `outputCap` **natychmiast unieważnia poprzedni manifest** (zarówno w UI, jak i przez `ai_ocr_ollama_cancel` po stronie Rust) i zeruje pole świadomej zgody użytkownika — żaden przebieg OCR nie uruchomi się bez ręcznego zaznaczenia zgody dla bieżącego `manifestHash`. |
| **Utwardzenie launchera (odrzucanie plików nie-ELF) i determinizm próbek R13** | W [run-mathnotes-isolated.sh](../tools/ocr/run-mathnotes-isolated.sh) usunięto lukę w `validate_binary`, która przepuszczała dowolny plik niebędący ELF-em: wszystkie tryby (`auto`, `release`, `--check-binary`, `--binary`) bezwarunkowo wymagają nagłówka `\x7fELF` i znacznika `MATHNOTES_FRONTEND_KIND=app;SCHEMA_VERSION=9;IPC_OLLAMA_STATUS=1`, a `cleanup` kończy także proces aplikacji przy `SIGTERM`. W [memory/ocr.ts](../src/platform/memory/ocr.ts) dodano deterministyczne hashe PNG po natywnym czyszczeniu R13 dla `pl-03`/`pl-04`, przywracając zgodność trybu próbek testowych w aplikacji desktopowej (`tex_flow.py`). |

## Zmiany architektoniczne i utwardzenie v10.1 (13 grudnia 2026 r.)

Na gałęzi `review/v10` (od commitu `0670dcf`) zoptymalizowano rzeczywisty przepływ lokalnego OCR i usunięto problemy ujawnione podczas weryfikacji w natywnym GUI Tauri, audytu mostka lokalnego oraz migracji `0008`, bez przebudowywania architektury portów.

| Obszar | Implementacja i granice (v10.1) |
|---|---|
| **Naprawa błędu runtime w natywnym GUI Tauri (`spawn_os_blocking`)** | Próba pełnego przepływu w natywnym oknie WebKitGTK wykryła, że `tauri::async_runtime::spawn_blocking` działa wewnątrz kontekstu Tokio (`Handle::try_current().is_ok()`), przez co `http_stream::run_async` natychmiast zwracało `ProviderError::Transport` w GUI (mimo przechodzących testów jednostkowych Rust). W [ocr_commands.rs](../src-tauri/src/ai/ocr_commands.rs) blokujące komendy IPC Ollama (`ai_ollama_discover`, `ai_ocr_ollama_prepare_manifest`, `ai_ocr_ollama_run`, `ai_ocr_ollama_cancel`) przeniesiono na dedykowany wątek OS (`spawn_os_blocking` + `tokio::sync::oneshot`), co eliminuje kolizję z pulą Tokio. Dodano także brakujące uprawnienie `ai_ollama_status` w [build.rs](../src-tauri/build.rs) i [capabilities/default.json](../src-tauri/capabilities/default.json). |
| **Uwierzytelniony mostek lokalny i twarde powiązanie z izolowanym Ollama** | Zastąpiono nieuwierzytelniony hostowy `socat TCP-LISTEN` dedykowanym mostkiem HTTP→Unix [tools/ocr/isolated-ollama-bridge.py](../tools/ocr/isolated-ollama-bridge.py) (stdlib Python 3): bindowanie wyłącznie na `127.0.0.1:<port>`, jednorazowy 256-bitowy token sesji (`0600` w katalogu hosta **poza** przestrzenią montowań `bwrap`), stałoczasowa weryfikacja `X-MathNotes-Bridge-Token`, **wzajemne uwierzytelnienie HMAC-SHA256** (`X-MathNotes-Bridge-Nonce` → `X-MathNotes-Bridge-Proof`), odrzucanie nagłówka `Origin` (anti-CSRF) i niezgodnego `Host` (anti-DNS-rebinding), biała lista wyłącznie 3 ścieżek (`GET /api/tags`, `POST /api/show`, `POST /api/chat`), limit rozmiaru żądania (16 MiB) i równoległości (8) oraz strumieniowe przekazywanie NDJSON z propagacją anulowania. Po stronie Rust ([ollama.rs](../src-tauri/src/ai/ollama.rs), [ocr_commands.rs](../src-tauri/src/ai/ocr_commands.rs)): `IsolatedBridgeAuth` (token w `Zeroizing<String>`, HMAC-SHA256 na `sha2` bez nowych crate'ów), weryfikacja uprawnień pliku `0600` i UID właściciela, brak cichego powrotu do `127.0.0.1:11434` przy błędnym `MATHNOTES_OLLAMA_URL`, tryb fail-closed `MATHNOTES_OLLAMA_REQUIRE_ISOLATED=1` oraz status `ai_ollama_status` widoczny w UI. |
| **Strukturyzowane wyjście JSON Schema i dobór parametrów per zdolność modelu** | W [http_stream.rs](../src-tauri/src/ai/http_stream.rs) dodano `ocr_response_json_schema()` i doprecyzowano opis pól `illegible`/`label` (krótki opis po polsku bez poleceń LaTeX). W [ollama.rs](../src-tauri/src/ai/ollama.rs) wszystkie lokalne wywołania OCR wysyłają `format: <JSON_SCHEMA>`, a `verify_local_model_live` odczytuje zdolność `"thinking"` z `/api/show`, włączając `repeat_penalty = 1.15` wyłącznie dla modeli Instruct (eliminuje pętle powtórzeń bez degradowania modeli Thinking). |
| **Uruchamianie jednym poleceniem** | [tools/ocr/run-mathnotes-isolated.sh](../tools/ocr/run-mathnotes-isolated.sh) uruchamia izolowane Ollama na wolnym porcie loopback, przekazuje `MATHNOTES_OLLAMA_URL`, `MATHNOTES_OLLAMA_TOKEN_FILE` i `MATHNOTES_OLLAMA_REQUIRE_ISOLATED=1` do MathNotes (release binary lub `pnpm tauri dev`) i po zakończeniu zamyka wszystkie procesy oraz usuwa token sesji. |
| **Użyteczność widoku OCR** | W [OcrWorkspace.tsx](../src/features/ocr/OcrWorkspace.tsx) i [ocr.css](../src/features/ocr/ocr.css) dodano: odznakę statusu izolowanego mostka HMAC, wyraźny pasek postępu ze spinnerem i zegarem na żywo (`Czas trwania`), zapis czasu ostatniej operacji (`durationMs` z Rust), widoczny przycisk anulowania z zachowaniem poprawek, podgląd wygenerowanego LaTeX w offline KaTeX ([NotePreview.tsx](../src/features/editor/NotePreview.tsx)) obok podglądu zdjęcia, czytelne polskie komunikaty błędów (`failureMessage`) oraz ochronę i jednoklikowe przywracanie ręcznych poprawek. |
| **Utwardzenie migracji `0008` / forward migracja `0009` (schema v9)** | [0008_ai_cost_kind.sql](../src-tauri/migrations/0008_ai_cost_kind.sql) przywrócono bajt-w-bajt do niezmiennej wersji z v10 (`0670dcf`, SHA-256 `4d6a1abad...`), a rygorystyczną klasyfikację SQLite JSON1 (`json_valid`, obiekt JSON, `$.final == true`, nieujemne całkowite `inputTokens`/`outputTokens`, brak `price_version: null`, `MIN(actual_spent, ...)`) przeniesiono do nowej migracji [0009_ai_cost_kind_reclassify.sql](../src-tauri/migrations/0009_ai_cost_kind_reclassify.sql) (`SCHEMA_VERSION = 9`). W [storage/mod.rs](../src-tauri/src/storage/mod.rs) `validate_history` akceptuje dla v8 oryginalny checksum v10 oraz wycofany checksum z commitu `4dc9697` (`0911d8cbb...`), nadal odrzucając fail-closed dowolny nieznany/zmodyfikowany checksum. |
| **Bezpieczny wybór pliku wykonywalnego w launcherze i typowane błędy profilu** | [build.rs](../src-tauri/build.rs) generuje deterministyczny znacznik `MATHNOTES_BUILD_MARKER=MATHNOTES_FRONTEND_KIND={app|probe|dev};SCHEMA_VERSION=9;IPC_OLLAMA_STATUS=1` wkompilowany w `.rodata` ([lib.rs](../src-tauri/src/lib.rs), [main.rs](../src-tauri/src/main.rs) `--print-build-info`). [run-mathnotes-isolated.sh](../tools/ocr/run-mathnotes-isolated.sh) statycznie weryfikuje znacznik `app` oraz świeżość `target/release/mathnotes` względem źródeł (odrzucając stare lub testowe binaria sondy `Odbiór IPC i CSP` i bezpiecznie uruchamiając `pnpm tauri dev` w razie niezgodności). [lib.rs](../src-tauri/src/lib.rs) mapuje `ProfileError::InvalidSchema`/`UnsafePath`/`Io`/`Sqlite` na rozróżnialne kody `CommandError` z rzeczywistą przyczyną zamiast generycznego błędu, a [LibraryList.tsx](../src/features/library/LibraryList.tsx), [App.tsx](../src/app/App.tsx) i [probe.js](../tests/desktop/probe.js) wyświetlają czytelny komunikat bez `[object Object]`. |

## Historia wcześniejsza (v10 / v9.2 / v9.1 / v8.1 / v7)
- **v10 (`0670dcf`):** pierwsze lokalne OCR `qwen3-vl:8b`, bazowe `run-ollama-isolated.sh`, poprawki UTF-8, 64-hex SHA-256 i `CostKind`.
- **v9.2 (`d39c3d8`):** R10–R13, jawne `.retry(reqwest::retry::never())`, lokalny przepływ OCR Ollama (IPC + UI).
- **v9.1 (`fd4937f`):** R05–R09, T38a (Gemini), T38b (Ollama), natywne IPC OCR.
- **v8 / v8.1 (`e82b4f3`):** fundament P4 (T22–T25, T40), R01–R03, analiza wieloplatformowa P8–P10 (`O06`).
- **v7 (odebrane na `master`):** edytor CodeMirror/KaTeX, historia, czytnik PDF.js, lokalny skład LaTeX Arch, eksport `.tex`, lokalny prototyp OCR.
