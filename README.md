# MathNotes

Lokalny edytor notatek matematycznych i czytnik książek PDF. Aplikacja zapisuje notatki, pozycje i zaznaczenia w prywatnym profilu SQLite i pracuje bez sieci. Pełny skład LaTeX jest dostępny z przypiętym profilem deweloperskim Arch. Wydanie kompilatora wymaga osobnego odbioru izolacji i redystrybucji. [Stan projektu](docs/PROGRESS.md) · [Skład lokalny](docs/LATEX_ARCH_LOCAL.md)

## Uruchomienie na Arch Linux x86_64

Na aktualnym Arch z graficzną sesją użytkownika zainstaluj narzędzia systemowe. Jeśli masz już Rust z działającym `cargo`, możesz użyć istniejącego toolchainu. Na świeżej instalacji `rustup` wybierz toolchain `stable`. Sprawdzone środowisko to Node 26.14.0, pnpm 12.27.0, Rust 1.100.1, GTK 3.24.52 i WebKitGTK 2.54.4. [Wymagania Tauri dla Linuksa](https://v2.tauri.app/start/prerequisites/#linux)

```bash
sudo pacman -S --needed base-devel webkit2gtk-4.1 rustup nodejs pnpm
rustup default stable
pnpm install --frozen-lockfile
pnpm tauri dev
```

Wybierz **Nowa notatka** albo otwórz istniejącą w **Bibliotece**. Wpisz np. `Suma: $s_n=\sum_{k=1}^n k$.` Oddziel dłuższy wzór przez `\[ … \]`. Widok **Źródło i podgląd** pokazuje oba panele obok siebie. Zmień tytuł dokumentu przez bibliotekę, menu kontekstowe lub skrót **F2**, a przenieś go przeciąganiem albo z menu kontekstowego. Pole wyszukiwania przeszukuje tytuły i aktualnie zapisaną treść.

Zmiany zapisują się po 750 ms bezczynności, najpóźniej co 5 sekund podczas ciągłego pisania. **Plik → Zapisz** i **Ctrl+S** wymuszają trwały zapis i zachowują wersję, jeśli treść różni się od ostatniej w historii. Punkt okresowy powstaje po 10 minutach pracy ze zmianami. W **Historii** można porównać tekst, przywrócić wersję i wrócić do stanu sprzed przywrócenia. Przy konflikcie wybierz zapis swojego szkicu albo wczytanie wersji z dysku po porównaniu obu treści.

### Biblioteka i nawigacja (v10.3 – v10.3.2)

Przycisk panelu bocznego w lewym górnym rogu oraz **Ctrl+B** zwijają lub rozwijają bibliotekę bez przesuwania pozostałych elementów nagłówka. Kompaktowy nagłówek biblioteki mieści napis **Biblioteka** oraz ikony z podpowiedziami (**Szukaj — Ctrl+P**, **Nowa notatka**, **Nowy folder**, **Importuj dokument**). Wyszukiwarka jest domyślnie ukryta — kliknięcie lupy lub **Ctrl+P** rozwija ją pod nagłówkiem, a **Escape** zamyka wyszukiwarkę (jeśli nie jest otwarte inne menu ani okno) z zachowaniem pozycji przewijania. Strzałka w dół przenosi fokus do drzewa. Strzałki w lewo i prawo (albo ikona strzałki przy folderze i dwuklik) zwijają i rozwijają foldery niezależnie od ich zaznaczania. Pojedyncze kliknięcie folderu wybiera go jako aktywny folder i aktualizuje klikalną ścieżkę nawigacyjną (`Biblioteka / …`) bez zmiany pozycji przewijania. **Enter** otwiera dokument, **F2** zmienia nazwę zaznaczonej pozycji lub aktywnego dokumentu, **Delete** otwiera potwierdzenie przeniesienia do kosza, **Escape** zamyka menu i okna dialogowe. W polach edycji skróty biblioteki pozostają nieaktywne.

Kliknij folder, aby utworzyć w nim notatkę, podfolder albo zaimportować dokument PDF. Kliknij dowolny element ścieżki nawigacyjnej (lub **Wszystkie pliki**), aby przejść do wybranego folderu nadrzędnego albo poziomu głównego. Przenieś pozycję myszą na folder, na element ścieżki albo na **Wszystkie pliki**. Prawy przycisk, wielokropek lub **Shift+F10** otwiera menu kontekstowe, które (podobnie jak menu **Plik**) zamyka się automatycznie po kliknięciu poza nim, wybraniu polecenia, otwarciu innego menu, przejściu do innej części aplikacji lub naciśnięciu **Escape**. Ustawienia na dole pozwalają ukrywać sekcje, czyścić ostatnie i zwijać foldery. Kosz przywraca pozycje w dotychczasowym miejscu. Najpierw przywróć ich rodzica. Usuwać można tylko puste foldery.

**Zdjęcie notatki** otwiera okno transkrypcji z widocznym przyciskiem **×** w prawym górnym rogu, przyciskiem **Anuluj** oraz obsługą **Escape**. Każdy niewyeksportowany wynik transkrypcji (także bez ręcznych poprawek) jest chroniony potwierdzeniem przed utratą przy wczytaniu kolejnego zdjęcia, próbki, ponownym OCR lub zamknięciu okna; błąd importu zachowuje dotychczasowe dane, a zamknięcie podczas działania OCR przerywa aktywne zadanie w tle. Importer przyjmuje statyczny PNG, JPEG i WebP niezależnie od rozszerzenia. W drzewie przechowywane są notatki ze źródłem LaTeX i dokumenty PDF.

Zmień szerokość panelu strzałkami po przejściu klawiszem `Tab` na separator. W małym oknie `Escape` zamyka szufladę i przenosi fokus na przycisk jej otwierania.

W desktopowej **Bibliotece** przycisk **Importuj PDF** dodaje książkę do otwartego folderu. Czytnik zachowuje numer strony, skalę i obrót. Zaznacz tekst i wybierz **Zapisz zaznaczenie**, żeby zachować wyróżnienie po restarcie. **Szukaj** pozwala uruchomić lub wznowić lokalną indeksację, a wynik otwiera właściwą stronę. Skan bez tekstu ma osobny stan.

**Plik → Eksportuj do .tex** zapisuje bieżący szkic jako samodzielny dokument LaTeX dla XeTeX. Pełne źródło dokumentu zachowuje jego preambułę, a fragment używa preambuły MathNotes. Wybór pliku i potwierdzenie nadpisania odbywają się w dialogu systemowym. **Zdjęcie notatki** obsługuje podgląd zdjęcia i ręczną transkrypcję. Dołączona próbka pozwala przejść lokalny przepływ z deterministycznym wynikiem z korpusu. [Prototyp](docs/OCR_LOCAL_PROTOTYPE.md)

Na Linuksie prywatny profil znajduje się w `${XDG_DATA_HOME:-$HOME/.local/share}/com.mathnotes.app/profile/`. Pierwszy odczyt biblioteki otwiera bazę. Wariant przeglądarkowy uruchomisz przez `pnpm dev` pod adresem `http://localhost:1420`. Korzysta on z przykładowych danych w pamięci.

Pierwsze uruchomienie deweloperskie może pobrać zależności Cargo i pomocniczy plik GStreamer używany przez CLI Tauri. Do lokalnej próby gotowej aplikacji użyj pakietu wydaniowego.

## Budowanie i testy

```bash
pnpm build
cargo test --locked --manifest-path src-tauri/Cargo.toml
pnpm tauri build --bundles deb -- --locked
python3 tools/ocr/rehearse.py --validate-only
python3 tools/ocr/rehearse.py
```

Pakiet próbny `.deb` znajduje się w `src-tauri/target/release/bundle/deb/`. Na Arch można sprawdzić plik wykonywalny wypakowany przez `bsdtar`; system referencyjny wydania to Ubuntu 24.04 LTS. [Scenariusze i wyniki testów](docs/P2_TESTS.md) · [Odbiór P1](docs/P1_REVIEW.md) · [Próba składu LaTeX](docs/LATEX_P1.md)
