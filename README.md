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

Wybierz **Nowa notatka** albo otwórz istniejącą w **Bibliotece**. Wpisz np. `Suma: $s_n=\sum_{k=1}^n k$.` Oddziel dłuższy wzór przez `\[ … \]`. Widok **Źródło i podgląd** pokazuje oba panele obok siebie. Zmień tytuł lub przenieś pozycję przez **Tytuł i folder**. Pole wyszukiwania przeszukuje tytuły i aktualnie zapisaną treść.

Zmiany zapisują się po 750 ms bezczynności, najpóźniej co 5 sekund podczas ciągłego pisania. **Plik → Zapisz** i **Ctrl+S** wymuszają trwały zapis i zachowują wersję, jeśli treść różni się od ostatniej w historii. Punkt okresowy powstaje po 10 minutach pracy ze zmianami. W **Historii** można porównać tekst, przywrócić wersję i wrócić do stanu sprzed przywrócenia. Przy konflikcie wybierz zapis swojego szkicu albo wczytanie wersji z dysku po porównaniu obu treści.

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
