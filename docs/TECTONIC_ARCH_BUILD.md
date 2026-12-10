# Tectonic 0.17.0 · odtwarzalna próba na Arch

Dwie czyste budowy według tego samego przepisu na Arch dały identyczne ELF o rozmiarze 17 637 160 B i sumie SHA-256 `8e92a7bb79095ac05c4a912b4e6ac40cb58f28521203607ea7093948d08d69f2`. Osobne katalogi wynikowe rozpoczęły bez skompilowanych zależności. Skład był uruchamiany bez backendu pobierania HTTP Tectonic. Binarium łączy biblioteki systemowe Arch dynamicznie. Stanowi wynik odtwarzalności dla tego środowiska. Wydaniowy kandydat Ubuntu wymaga własnego zgodnego zestawu wejść i osobnej powtórki. [Graf Cargo i deklaracje](../tools/tectonic-build/arch-cargo-licenses.tsv) · [Wersje systemowe](../tools/tectonic-build/arch-packages.txt)

## Odtworzenie

Pobierz archiwum kodu commita `8c0126a9653239a2e6e0a5274af9b8510f643030`. SHA-256 tej postaci archiwum wynosi `980f2862937cc084eae921ade500c0390c9ae196e973636e0e1b13f5c9479f01`. Suma `Cargo.lock` wynosi `4a6e5c44fdb10188005cba9ae6a253fe60d79676b1cef999da669ec71c3850e9`. Przepis używa systemowego HarfBuzz i funkcji `serialization`, a źródłowy submoduł HarfBuzz pozostaje poza tym przebiegiem. Użyj archiwów pakietów Arch o wersjach z manifestu oraz toolchainu Rust 1.100.1. Przygotowanie źródeł Cargo wykonaj przez `cargo vendor --locked` z katalogu źródłowego. Zachowaj pobrane archiwa zgodne z lockfile dla późniejszej weryfikacji. [Przypięte archiwum kodu](https://codeload.github.com/tectonic-typesetting/tectonic/tar.gz/8c0126a9653239a2e6e0a5274af9b8510f643030)

```bash
bash tools/tectonic-build/arch-build.sh /ścieżka/source.tar.gz /ścieżka/vendor /ścieżka/do/nowego-katalogu
```

Skrypt sprawdza sumy wejść, wersje systemowe i toolchain. Uruchamia `cargo build --frozen` dwa razy z tym samym mapowaniem ścieżek źródłowych i niezależnym stanem kompilacji. Na końcu porównuje wynik. Próba wykazała powtarzalność w jednej konfiguracji Arch. Odbiór wydania nadal wymaga potwierdzenia pochodzenia pakietów systemowych i wykonania odpowiednika na czystym środowisku referencyjnym.

## Korpus i granice dystrybucji

Umieść ELF pod nazwą `tectonic` obok katalogu `bundle` z manifestem PL+EN. Na Arch z usługą systemd użytkownika wykonaj poniższą próbę. Montaż 19 bibliotek ELF odbywa się pojedynczo, do odczytu, po sprawdzeniu ich sum. Program nie dostaje katalogu bibliotek hosta jako całości. Ślad z Tectonic wykazał brak wywołań IP, odczyt dokumentu i wczytanie obu wzorców językowych z lokalnego profilu przy pustym cache.

```bash
python3 -B tools/latex-pl-en/check.py /ścieżka/do/profilu /ścieżka/do/nowego-raportu \
  --engine-sha256 8e92a7bb79095ac05c4a912b4e6ac40cb58f28521203607ea7093948d08d69f2 \
  --arch-runtime tools/tectonic-build/arch-runtime.json
```

Obie podstawowe próbki dały identyczny tekst z `pdftotext -layout` jak profil PL+EN z historycznym ELF. PDF matematyczny osadził dziewięć fontów. Działały też próba angielskiego i polskiego dzielenia, brak `polish.ldf`, błąd makra i kontrole izolacji. Kandydat pozostał poza instalatorem.

Inwentarz 287 paczek opisuje graf Cargo dla tego celu, z deklaracjami i nazwami dostępnych not. Graf zalicza jednostki budowy, dlatego sam nie ustala zbioru kodu linkowanego do dystrybuowanego ELF. Odbiór wymaga osobnego przypisania kombinacji licencji Tectonic do mapy linkera, licencji i odpowiadających źródeł bibliotek, pełnych not i praw do zachowanych zasobów. Projekt odtworzenia statycznego wydania pozostaje oddzielną ścieżką. [Audyt](LATEX_LICENSES.md) · [Projekt wydania statycznego](TECTONIC_BUILD_PROVENANCE.md) · [Pozostałe zasoby PL+EN](LATEX_PL_EN.md)
