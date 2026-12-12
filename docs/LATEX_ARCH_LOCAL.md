# Lokalny skład LaTeX na Arch Linux

`local-latex` jest opcją dla dewelopera Arch x86_64. Zwykła budowa nie aktywuje kompilatora. Profil jest dostarczany lokalnie przez osobę uruchamiającą aplikację. Wydanie nie zawiera binarium Tectonic ani zasobów z niepotwierdzoną redystrybucją. Arch i Ubuntu mają osobne odbiory. [Decyzje v7](DECISIONS.md#decyzje-właściciela-po-raporcie-v6) · [Otwarte licencje](LATEX_PL_EN.md)

## Przygotowanie deweloperskie

Jeśli masz zweryfikowany katalog zawierający `tectonic` i `bundle/`, uruchom na Arch jako zwykły użytkownik:

```bash
bash tools/latex-pl-en/run-arch.sh "/ścieżka/do/profilu"
```

Opcja `--check` sprawdza profil bez budowy aplikacji i bez uruchamiania okna. Skrypt sprawdza przypięte sumy i buduje tylko MathNotes z lokalnie dostępnymi zależnościami. Adapter aplikacji nadal sprawdza profil, biblioteki i izolację przy składzie. Przygotowanie poniżej jest potrzebne, jeśli brakuje zweryfikowanego silnika lub bundla.

Odtwórz Tectonic 0.17.0 w przypiętym środowisku zgodnie z [procedurą budowy](TECTONIC_ARCH_BUILD.md). Dla glibc `2.44+r95+ga19add984c22-1` podaj czwarty argument `tools/tectonic-build/arch-packages-v7.txt` do `arch-build.sh`. Dwa przebiegi dały ten sam ELF co v6, SHA‑256 `8e92a7bb79095ac05c4a912b4e6ac40cb58f28521203607ea7093948d08d69f2`. Trzy skróty bibliotek glibc zmieniły się zgodnie z nową wersją. Wymagania nowych wersji są w przypiętym manifeście v7. [Pakiety v7](../tools/tectonic-build/arch-packages-v7.txt) · [Runtime v7](../tools/tectonic-build/arch-runtime-v7.json)

```bash
profile=$(mktemp -d)
python3 -B tools/latex-pl-en/prepare.py /ścieżka/do/lokalnego/bundla-v33 "$profile/bundle"
install -m 755 /ścieżka/do/zweryfikowanego/tectonic "$profile/tectonic"
pnpm tauri build --features local-latex --no-bundle -- --locked
MATHNOTES_LOCAL_LATEX_PROFILE="$profile" src-tauri/target/release/mathnotes
```

Potrzebne są stałe narzędzia systemowe `/usr/bin/bwrap`, `/usr/bin/systemd-run`, `/usr/bin/systemctl`, sesja użytkownika systemd i cgroup v2 z kontrolerami CPU, pamięci i liczby procesów. Aplikację uruchamia zwykły użytkownik Arch. Zmiana biblioteki systemowej, profilu lub silnika na niezarejestrowaną wersję blokuje skład do czasu nowej weryfikacji. W notatce **Kompiluj LaTeX** opróżnia kolejkę zapisu i składa uzgodnioną generację. Wynik pamięciowy zawiera ID notatki i generację. Zmiany źródła oznaczają wcześniejszy podgląd jako starszy.

## Granice wykonania

1. Rust kopiuje sprawdzone skrótami, konkretne pliki z pakietu i systemu do prywatnego katalogu runtime. Sprawdza pełny zestaw wymaganych wejść przy każdym uruchomieniu. Migawka jest przekazywana potokiem i materializuje się w tmpfs wewnątrz izolacji. Profil LaTeX wskazuje zasoby PL+EN, w tym domyślne angielskie wzorce i polskie definicje Babel. Domyślna preambuła notatki aktywuje polski Babel i wybiera fonty Latin Modern z profilu.
2. Przed uruchomieniem bubblewrap pomocnik sprawdza własną cgroup i jej dokładne limity 512 MiB pamięci, swap 0, 32 zadania, 100% CPU oraz limit zrzutu pamięci równy zero. Systemd ogranicza wykonanie do 30 sekund. Bubblewrap tworzy odrębne przestrzenie nazw, czyści środowisko i montuje tylko przypięte pliki do odczytu oraz roboczy tmpfs 64 MiB. Tectonic stosuje `--untrusted`, `--only-cached` i stały lokalny bundle. [Tryb Tectonic](https://tectonic-typesetting.github.io/book/latest/v2cli/compile.html)
3. Anulowanie zatrzymuje dedykowaną jednostkę i sprawdza, czy cgroup jest pusta. Niepotwierdzone sprzątanie blokuje ponowne składanie w tej sesji. Wejście notatki jest ograniczone do 1 MiB plus preambuła, wynik do 32 MiB i jeden artefakt w pamięci, komunikaty do 32 KiB. Podgląd odczytuje binarne porcje po maks. 1 MiB z identyfikatorem artefaktu. Ostrzeżenia są tekstem.

## Próby

```bash
MATHNOTES_LOCAL_LATEX_PROFILE="$profile" cargo test --locked --offline \
  --manifest-path src-tauri/Cargo.toml --features local-latex \
  arch_profile_runs_saved_source_and_cancels_the_sandbox -- --ignored --nocapture
python3 -B tools/latex-pl-en/check.py "$profile" /ścieżka/do/nowego-raportu \
  --engine-sha256 8e92a7bb79095ac05c4a912b4e6ac40cb58f28521203607ea7093948d08d69f2 \
  --arch-runtime tools/tectonic-build/arch-runtime-v7.json
```

Ubuntu 24.04 wymaga odrębnego adaptera i odbioru. Projekt nadzorcy pozostaje zatwierdzony do rozwoju. Stan v7 nie instaluje go i nie zmienia domyślnej polityki AppArmor. [Warunki próby referencyjnej](LATEX_SUPERVISOR_PROPOSAL.md)
