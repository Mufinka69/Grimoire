# MathNotes · przekazanie v7

Odebrany zakres v7 jest dostępny na `master`. Przypięty commit z recenzji to `492a869f1e338705c9324a9a3214ed8856cb1c71`. [Stan przekazania](../NEXT_TASK.md) · [Zbiorcze wyniki](../reports/TEST_RESULTS.md)

Właściciel odebrał T16, T17 i T20 na Arch i rozdzielił odbiory składu LaTeX według platformy i wariantu. Czytnik PDF korzysta z osobnego portu zakresów i działa bez zależności od kompilatora. W archiwum są kod źródłowy, dokumentacja, syntetyczne materiały testowe i zrzuty rzeczywistych okien. [Decyzje](DECISIONS.md#decyzje-właściciela-po-raporcie-v6) · [Niezależna recenzja](V7_REVIEW.md)

Implementację zapisano w `a456d2b`, a poprawkę skoku w WebKit, przebiegi desktopowe i zrzuty w `8547f47`.

## Zestawienie zmian kodu

| Zakres | Zmiana | Kod i dokumentacja |
|---|---|---|
| T18 | Import z biblioteki i normalny widok PDF, zmiana tytułu i folderu, osobna pozycja każdej książki, skala i obrót. Wirtualizacja do pięciu płócien. PDF.js i jego zasoby są częścią zwykłej budowy. | [Czytnik](../src/features/pdf/PdfReader.tsx) · [Integracja biblioteki](../src/app/App.tsx) · [Adapter PDF.js](../src/platform/pdf/document.ts) |
| T19 | Zaznaczenie tekstu i zapis czworokątów w oryginalnym układzie strony, powiązanych z wersją książki. Zapis wielu kotwic jest transakcyjny. Migracja v4 weryfikuje i kopiuje także pliki PDF. | [Kotwice](../src/features/pdf/PdfPage.tsx) · [Magazyn](../src-tauri/src/pdf_reader.rs) · [Kopie](../src-tauri/src/storage/backup.rs) |
| T21 | Szukanie w książce z wyimkiem, przejście do strony, postęp, przerwanie i wznowienie. Indeksacja używa osobnej sesji workera. Skan bez tekstu ma odrębny stan od braku trafień. | [Panel](../src/features/pdf/PdfSearch.tsx) · [Wyszukiwanie](../src-tauri/src/pdf_index.rs) |
| T06/T14/T15 · lokalny Arch | Pełny skład migawki zapisanej generacji z limitem i anulowaniem, surowe zakresy artefaktu, diagnostyka z przejściem do źródła i oznaczenie wyniku starszej generacji. Kompilator ma funkcję budowy `local-latex` i wymaga lokalnych, przypiętych plików. | [Adapter Arch](../src-tauri/src/latex/arch.rs) · [Interfejs](../src/features/editor/LatexComposition.tsx) · [Przygotowanie](LATEX_ARCH_LOCAL.md) |
| Eksport `.tex` | UTF-8 z natywnym wyborem pliku, jawne potwierdzenie podmiany, atomowe publikowanie i zachowanie wypartej zawartości w razie wykrytej zmiany. Fragment notatki otrzymuje preambułę, pełne źródło dokumentu zachowuje treść. | [Eksport Linux](../src-tauri/src/tex_export/linux.rs) · [Preambuła](../src/features/editor/note-preamble.tex) |
| Lokalny prototyp OCR | Import PNG/JPEG, oryginał obok LaTeX, niepewność z pozycją, korekta i eksport. Adapter zwraca próbki po SHA‑256. Inne obrazy można przepisać ręcznie. | [Prototyp](OCR_LOCAL_PROTOTYPE.md) · [Port OCR](../src/platform/contracts/ocr.ts) |

## Dowody i ograniczenia

Próby wykonano na Arch x86_64, GTK 3.24.52, WebKitGTK 2.54.4, bubblewrap 0.13.1 i systemd 262.2. Próby GUI używały rzeczywistego okna GTK przez Xvfb i AT-SPI na tymczasowym profilu. Scenariusze przeglądarkowe uruchomiono w Firefoksie. Wykorzystano wyłącznie dane syntetyczne.

- **Arch, zapisy i migracja.** `cargo fmt --check`, 34 testy Rust bez funkcji `local-latex` oraz Clippy z funkcją i `-D warnings` przeszły. Próby objęły kopię ze współdzielonym obiektem PDF, rollback wielostronicowej kotwicy, restart, odczyt indeksu i wyścig przy atomowej wymianie eksportu. Oddzielny scenariusz wydaniowego edytora potwierdził zapis ręczny i automatyczny, wymuszony restart, wyszukiwanie, przywracanie i dokończenie zapisu przy zamknięciu.
- **IPC i CSP w wydaniowym webview.** `PASS P1`. Przeszły lista biblioteki, odmowa niedozwolonej komendy, blokada obrazu HTTP, postęp, odtworzenie migawki po podłączeniu i dokładnie jeden wynik anulowania. Lokalny serwer zobaczył jedno żądanie kontrolne i zero z webview. [Próba](../tests/desktop/run-probe.py)
- **Firefox.** Przeszły regresje biblioteki i paneli, scenariusz zapisu i historii O01 oraz próba PDF z limitem pięciu canvas, transformacjami, wyścigiem zaznaczeń, wyszukiwaniem i skanem. Prototyp OCR przeszedł PNG/JPEG, oznaczenie niepewności, anulowanie, odrzucenie błędnego formatu, ręczną korektę i przekazanie jej do portu eksportu. Licznik żądań `fetch` prototypu wyniósł zero.
- **Czytnik T18/T19/T21 w wydaniowym webview.** `PASS native T18/T19/T21`. Dwa importy GTK obejmowały 17-stronicowy dokument i 500-stronicową książkę o rozmiarze 105 137 282 B. Przeniesienie do folderu i niezależne pozycje `(7, 125%, 90°)` i `(499, 100%, 0°)` przetrwały restart po SIGKILL. Na stronie 499 były trzy aktywne widoki stron. Dwuwierszowa kotwica zachowała co najmniej dwa czworokąty. Indeks wznowił się po przerwaniu i czytnik nadal zmieniał strony. Polska fraza otworzyła stronę 1, a skan otrzymał status bez tekstu. Cały scenariusz użył odłączonej przestrzeni sieciowej. Niedostępny portal dokumentów w sesji testowej zastąpił natywny wybór GTK. [Czytnik z kotwicą](screenshots/v7-reader.png) · [Wyszukiwanie](screenshots/v7-index.png)
- **Arch, izolacja.** Dwie czyste budowy Tectonic po zmianie glibc dały identyczne ELF. Przeszły plik i sieć hosta, tmpfs, limit czasu, pamięć, anulowanie i pusta cgroup, zimne PDF-y korpusu oraz brak zasobu i błąd makra. Próba wydaniowego interfejsu lokalnego Arch potwierdziła render PDF, oznaczenie starszej generacji, wskazanie wiersza błędu i anulowanie. [Procedury](LATEX_ARCH_LOCAL.md) · [Zrzut składu](screenshots/v7-latex.png)
- **Eksport i OCR w Tauri.** Scenariusz zapisał UTF‑8 przez selektor GTK w wybranym tymczasowym katalogu. Odmowa podmiany zachowała treść, potwierdzenie opublikowało nowy `.tex`. Widok OCR pokazał syntetyczny oryginał, LaTeX i oznaczoną niepewność. [Test](../tests/desktop/tex_flow.py) · [Zrzut OCR](screenshots/v7-ocr.png)

## Wznowienie v7 · 12 grudnia 2026 r.

Punktem wyjścia był `5d90f37` zgodny z `origin/master`. Git nie wykazał niezapisanych zmian w plikach śledzonych. Porównanie poprzedniego archiwum z drzewem potwierdziło dostarczenie kodu i raportów v7. Wznowienie objęło przypadki brzegowe z nowej, niezależnej recenzji. [Ustalenia i poprawki](V7_REVIEW.md#ponowna-recenzja-v7)

| Obszar | Wyniki ze wznowienia |
|---|---|
| T18, T19, T21 | Przeszły Firefox i zwykłe wydanie WebKitGTK bez sieci. Próba natywna ponownie zaimportowała 500-stronicową książkę, sprawdziła niezależne pozycje, restart, kotwicę, polskie wyszukiwanie i skan. Próba Firefox wymusiła opóźnienie stanu po anulowaniu indeksu, sprawdziła nawigację, wznowienie i brak trafień. |
| T06 · profil Arch | Dwie czyste budowy dały identyczne ELF o przypiętej sumie SHA‑256. Istniejący zestaw prób potwierdził granicę pliku i sieci, limit tmpfs, czas, pamięć, anulowanie, pustą cgroup i skład korpusu bez wywołań IP. Przeszły też błąd makra, brak `polish.ldf` i odczyt wzorców PL i EN. |
| T14, T15 | Przeszła integracja Rust z przypiętym profilem, w tym skład z migawki, błąd makra, anulowanie, zachowanie poprzedniego PDF i ponowny skład wielowierszowego dokumentu. W końcowym wydaniu WebKitGTK sprawdzono render PDF, starszą generację, przejście do wiersza błędu i anulowanie. Firefox objął późne anulowanie po publikacji PDF. Rust sprawdził rozróżnienie odmowy przygotowania, błędu źródła i przekroczenia czasu przez IPC. |
| Eksport `.tex` | Pięć prób Rust na ext4 sprawdziło zapis UTF‑8, podmianę, odmowę przy zmianie celu, zachowanie danych przy wymianie i zmianę katalogu przed publikacją oraz po niej. Próba GTK potwierdziła odmowę nadpisania, zgodę na podmianę, anulowanie selektora i automatyczne dopisanie rozszerzenia. |
| OCR | Firefox potwierdził import prawidłowych obrazów, awarię importu z zachowaniem korekty, anulowanie, transkrypcję z oznaczeniem niepewności i przekazanie poprawionego tekstu do eksportu. Zero wywołań `fetch`. GTK zapisał ręczną korektę syntetycznego OCR jako samodzielny plik `.tex`. |
| Regresja edytora | Przeszły Firefox oraz wydaniowy WebKitGTK bez sieci. W próbie natywnej sprawdzono trwały autosave, Ctrl+S i Plik → Zapisz, deduplikację punktów historii, przeniesienie, restart po SIGKILL, wyszukiwanie, przywracanie i dokończenie zapisu przy zamknięciu. Sterownik czeka na pełny tekst tytułu przed wysłaniem formularza. |
| Windows | Uzupełniono przegląd podmiany plików, ACL i zachowania obu wersji po błędzie. Próba budowy i WebView2 wymaga środowiska Windows. [Przenośność](WINDOWS_PORTABILITY.md) |

Próby wykonano na Arch x86_64 z Firefox 162.0, GTK 3.24.52, WebKitGTK 2.54.4, bubblewrap 0.13.1 oraz systemd 262.2. Obie budowy Tauri `--no-bundle`, `cargo fmt --check` i Clippy z `-D warnings` przeszły. Zwykła konfiguracja Rust zaliczyła 36 testów, a `local-latex` zaliczyła 37. Test integracji z profilem uruchomiono osobno i uzyskano jedno zaliczenie. Wynik IPC/CSP pochodzi z pierwszego przebiegu v7. Skład lokalny używa przypiętego profilu deweloperskiego. Odbiór pakietu i warunki redystrybucji są osobnymi pracami.

## Odtworzenie prób UI

Przeglądarkę i Vite uruchom według procedury z [raportu odbioru P1](P1_REVIEW.md). Uruchom odpowiednio `node tests/browser/workspace.mjs`, `node tests/browser/workspace.mjs --editor`, `node tests/browser/workspace.mjs --pdf` oraz `node tests/ocr/check.mjs`.

Po zwykłej budowie `pnpm tauri build --no-bundle -- --locked` uruchom próbę edytora. `xvfb-run` i `dbus-run-session` mają użyć prywatnej sesji.

```bash
binary="$PWD/src-tauri/target/release/mathnotes"
shots=$(mktemp -d)
unshare --map-current-user --net xvfb-run -a -s '-screen 0 1440x960x24' \
  dbus-run-session -- bash tests/desktop/run-flow.sh "$binary" "$shots"
```

W tej samej zwykłej budowie odtwórz próbę czytnika z przegenerowanymi PDF-ami.

```bash
pdf_test=$(mktemp -d)
node tests/desktop/pdf-generate.mjs "$pdf_test/fixtures" --reader
unshare --map-current-user --net xvfb-run -a -s '-screen 0 1440x1100x24' \
  dbus-run-session -- bash -c '
  export ATSPI_DBUS_IMPLEMENTATION=dbus-daemon GDK_BACKEND=x11 GTK_A11Y=always GTK_MODULES=gail:atk-bridge
  dbus-update-activation-environment ATSPI_DBUS_IMPLEMENTATION
  python3 -B tests/desktop/reader_flow.py "$1" "$2" "$3"
' -- "$binary" "$pdf_test/fixtures" "$pdf_test/screenshots"
```

Po budowie `--features local-latex --no-bundle` i [przygotowaniu profilu](LATEX_ARCH_LOCAL.md) uruchom wydaniowy scenariusz LaTeX, eksportu i OCR. Zwykła tożsamość użytkownika hosta jest potrzebna do sprawdzenia właściciela narzędzi systemowych. Sama kompilacja wchodzi do opisanej wyżej izolacji sieciowej i plikowej.

```bash
MATHNOTES_LOCAL_LATEX_PROFILE="$profile" xvfb-run -a -s '-screen 0 1440x1100x24' \
  dbus-run-session -- bash -c '
  export ATSPI_DBUS_IMPLEMENTATION=dbus-daemon GDK_BACKEND=x11 GTK_A11Y=always
  dbus-update-activation-environment ATSPI_DBUS_IMPLEMENTATION
  python3 -B tests/desktop/tex_flow.py "$1" "$2"
' -- "$binary" "$shots"
```

## Blokady wydania

- **T06 na Ubuntu 24.04.** Zatwierdzono rozwój izolacji systemowej. Pozostają implementacja, przegląd kodu uprzywilejowanego i próba instalacyjna pod domyślną polityką AppArmor. Środowisko tej sesji nie miało uruchomionej maszyny referencyjnej. [Projekt](LATEX_SUPERVISOR_PROPOSAL.md)
- **Redystrybucja profilu LaTeX.** Do potwierdzenia pozostają odpowiadające źródła i noty linkowanych składników oraz warunki części zasobów, w tym pełne prace LPPL, metryki i `tex-text.tec`. Archiwum v7 ani zwykła budowa nie zawierają kompilatora Tectonic i tego bundla. [Audyt](LATEX_PL_EN.md)
- **Windows.** Przegląd wskazał oddzielne adaptacje dialogów, atomowego zapisu, ścieżek i ACL oraz izolacji kompilatora. Brak dowodu z budowy lub rzeczywistego WebView2. [Przenośność](WINDOWS_PORTABILITY.md)
- **Jakość OCR.** Potrzebne są odręczne materiały, sprawdzenie adnotacji i osobna decyzja o rzeczywistej ewaluacji. Budżet wywołań zewnętrznych wyniósł zero. Pełna integracja P4 wymaga osobnego polecenia. [Protokół](OCR_EVALUATION.md)
