# T16, T17 i T20 · import, zakresy i indeks PDF

Poniższy raport dokumentuje wydzieloną próbę v6. Właściciel odebrał ten zakres na Arch. Zmiany wspólnej warstwy i integrację czytnika z bieżącą aplikacją opisuje raport v7. [Decyzje](DECISIONS.md#decyzje-właściciela-po-raporcie-v6) · [Raport v7](V7_REPORT.md)

Wdrożenie obejmuje operacje biblioteki i odtwarzalny scenariusz techniczny w lokalnym webview. Docelowy czytnik, nawigacja do trafień, pozycja w książce i zaznaczenia pozostają zadaniami T18, T19 i T21. T18 zależy od T15. [Backlog](TASKS.md) · [Niezależna recenzja](V6_REVIEW.md)

## Wyniki

| Próba | Wynik |
|---|---|
| T16 · publikacja i trwałość | Import z natywnego selektora GTK. Profil przechował kopię pod SHA-256. Testy Rust objęły przerwanie procesu podczas zapisu tymczasowego, między publikacją pliku a zatwierdzeniem bazy oraz po zatwierdzeniu. Po restarcie zostały tylko pliki z odwołaniem. Anulowanie przed publikacją pozwoliło ponowić próbę, a po publikacji zachowało wynik. Powtórzenie z tym samym identyfikatorem nie utworzyło duplikatu. Świeży import naprawił obiekt o uszkodzonym bajcie i tym samym rozmiarze. |
| T17 · wydaniowe WebKitGTK | Z 500-stronicowej książki o wielkości 105 137 282 B załadowano pierwszą stronę w siedmiu binarnych odczytach, łącznie 410 754 B. Maksymalny odczyt wyniósł 65 536 B przy limicie IPC 1 MiB. PDF zawiera drzewo stron grupujące liście i obrazy na dalszych stronach. Sprawdzono rzeczywisty render na canvas, odczyt lokalnej CMap i typowane błędy zakresów oraz nieznanego dokumentu. Odrębna próba z płaskim drzewem stron przekroczyła dodatkowy cel 10% całego pliku. Zależnie od struktury PDF odczyty metadanych mogą wymagać większego transferu. |
| T20 · transakcja i restart | Wymuszony błąd drugiej strony wycofał tekst, FTS i checkpoint całej partii. Ponowienie tej samej partii zachowało jeden wynik. Inny identyfikator startu otrzymał `busy` zarówno przy tej samej książce, jak i innej. Restart zamknął poprzednią próbę i zachował checkpoint. Spóźniona partia i stare anulowanie otrzymały odmowę. |
| T20 · wydaniowe WebKitGTK | Pracownik PDF.js pobrał zakresy i przekazał tekst. Wyszukano trafienie podczas indeksowania, ponowiono pierwszą partię, przerwano po czwartej stronie i wznowiono od piątej. Zachowano polski tekst. Po ukończeniu skanu status pokazał brak tekstu. Przerwanie zawieszonej ekstrakcji sprawdzono na deterministycznym adapterze w tym samym webview. Spóźniony wynik nie trafił do bazy. |
| Migracja | Profil v2 zachował tekst i rewizje. Przed migracją powstała weryfikowalna kopia v2. Import dodaje obiekty w schemacie v3. Przyszłe migracje odmawiają wykonania, dopóki kopia migracyjna nie będzie obejmować referencjonowanych obiektów. |

Wydaniową próbę T17/T20 wykonano na Arch Linux x86_64, GTK 3.24.52 i WebKitGTK 2.54.4, przez Xvfb i AT-SPI na tymczasowym profilu. Przestrzeń sieciowa odcinała zewnętrzne połączenia. GTK użyło własnego selektora po niedostępności portalu dokumentów w sesji testowej. Lokalne pliki były syntetyczne. CMap sprawdzono przez odczyt pliku z pakietu. Pełne renderowanie dokumentu zewnętrznej CMap wykracza poza ten scenariusz.

## Kontrakt

- T16 sprawdza typ i nagłówek PDF oraz rozmiar do 512 MiB. Systemowy wybór pliku daje Rustowi ścieżkę bez eksportowania jej przez IPC. Zapis SQLite następuje po synchronizacji obiektu i katalogu. Pełna interpretacja formatu należy do lokalnego PDF.js.
- T17 przyjmuje wyłącznie identyfikator niezmiennej wersji i półotwarty zakres. Odpowiedź jest surowym buforem binarnym. Konkurencja odczytów jest ograniczona po stronie Rust. Pliki są czytane z magazynu profilu.
- T20 używa jednego aktywnego indeksowania w profilu, identyfikatora żądania startu i osobnego identyfikatora próby. Numer strony zaczyna się od 1. Rust przyjmuje do ośmiu stron i 256 KiB na partię oraz 64 KiB na stronę. Adapter PDF.js wysyła do czterech stron. Stan `complete` z `hasText: false` oznacza brak uzyskanego tekstu. Wynik wyszukiwania wskazuje dokument i stronę.
- PDF.js 6.5.438 pracuje w lokalnym module Worker. Próba wyłącza adnotacje renderowane, XFA, WASM, strumień pełnego dokumentu i automatyczne pobieranie zakresów. Zasoby CMap, fonty i dekodery są częścią pakietu próbnego. Przed T18 potrzebna jest integracja tych zasobów i zasad CSP ze zwykłą budową. T21 powinno używać osobnej sesji workera do ekstrakcji, żeby anulowanie indeksu umożliwiało dalsze korzystanie z czytnika.

## Odtworzenie

Próba wymaga Arch i narzędzi z testu edytora. Uruchom z katalogu repozytorium.

```bash
pdf_test=$(mktemp -d)
node tests/desktop/pdf-generate.mjs "$pdf_test/fixtures"
pnpm exec vite build --mode pdf-probe --outDir "$pdf_test/dist"
python3 - "$pdf_test" <<'PY'
import json
from pathlib import Path
import sys
root = Path(sys.argv[1])
settings = {
    "productName": "MathNotesPDFProbe",
    "build": {"frontendDist": str(root / "dist"), "beforeBuildCommand": ""},
    "app": {
        "windows": [{"title": "mathnotes", "url": "tests/desktop/pdf-probe.html",
                     "width": 1220, "height": 800}],
        "security": {"csp": {
            "default-src": "'none'", "script-src": "'self'", "worker-src": "'self'",
            "style-src": "'self' 'unsafe-inline'", "img-src": "'self'", "font-src": "'self'",
            "connect-src": "'self' ipc: http://ipc.localhost", "base-uri": "'none'",
            "form-action": "'none'", "frame-ancestors": "'none'",
        }},
    },
}
(root / "tauri.json").write_text(json.dumps(settings))
PY
pnpm tauri build --bundles deb --config "$pdf_test/tauri.json" -- --locked
mkdir "$pdf_test/unpacked"
bsdtar -xOf src-tauri/target/release/bundle/deb/MathNotesPDFProbe_0.1.0_amd64.deb data.tar.gz |
  bsdtar -xf - -C "$pdf_test/unpacked"
unshare --map-current-user --net -- xvfb-run -a -s '-screen 0 1440x960x24' dbus-run-session -- bash -c '
  export ATSPI_DBUS_IMPLEMENTATION=dbus-daemon GDK_BACKEND=x11
  dbus-update-activation-environment ATSPI_DBUS_IMPLEMENTATION
  python3 -B tests/desktop/pdf_flow.py "$1" "$2"
' -- "$pdf_test/unpacked/usr/bin/mathnotes" "$pdf_test/fixtures"
```

Oczekiwany wynik to `PASS T17 T20`. Testy transakcji i awarii profilu uruchom przez `cargo test --locked --manifest-path src-tauri/Cargo.toml`.
