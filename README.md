# MathNotes

Lokalna aplikacja desktopowa do pracy z notatkami i materiałami matematycznymi. Fundament P1 udostępnia przykładową bibliotekę, obszar dokumentu i szkic czatu, prywatny profil SQLite oraz lokalną próbę uruchamiania i anulowania zadań. [Stan projektu](docs/PROGRESS.md)

## Uruchomienie na Arch Linux x86_64

Na aktualnym Arch z graficzną sesją użytkownika zainstaluj narzędzia systemowe. Jeśli masz już Rust z działającym `cargo`, możesz użyć istniejącego toolchainu. Na świeżej instalacji `rustup` wybierz toolchain `stable`. Sprawdzone środowisko to Node 26.14.0, pnpm 12.27.0, Rust 1.100.1, GTK 3.24.52 i WebKitGTK 2.54.4. [Wymagania Tauri dla Linuksa](https://v2.tauri.app/start/prerequisites/#linux)

```bash
sudo pacman -S --needed base-devel webkit2gtk-4.1 rustup nodejs pnpm
rustup default stable
pnpm install --frozen-lockfile
pnpm tauri dev
```

Otwórz **Bibliotekę** i wybierz **Granice ciągów**. **Czat** otwiera pole szkicu. Aby zmienić szerokość panelu, przejdź klawiszem `Tab` na separator i użyj strzałek. Szufladę zamkniesz klawiszem `Escape`. W części środkowej **Uruchom zadanie próbne** pozwala sprawdzić postęp, wstrzymanie i wznowienie podglądu oraz anulowanie.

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

Pakiet próbny `.deb` znajduje się w `src-tauri/target/release/bundle/deb/`. Na Arch można sprawdzić plik wykonywalny wypakowany przez `bsdtar`; system referencyjny wydania to Ubuntu 24.04 LTS. [Scenariusze odbiorowe i środowisko](docs/P1_REVIEW.md) · [Próba składu LaTeX](docs/LATEX_P1.md)
