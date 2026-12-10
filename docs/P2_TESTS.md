# Próby edytora MathNotes

**10 grudnia 2026 r.** Próby edytora obejmują SQLite z migracją profilu P1, port pamięciowy w Firefoksie i wydaniowe okno Tauri z WebKitGTK na Arch Linux x86_64. Materiał testowy jest fikcyjny. [Niezależna recenzja](P2_REVIEW.md)

| Zakres | Próba i wynik |
|---|---|
| T08, T11, T12 · Rust | 13/13 testów. Utworzenie i blokada profilu, migracja z kopią, odrzucenie nowszego schematu, ponowienie zapisu z tym samym identyfikatorem, konflikt generacji, symulowane `SQLITE_FULL` i błąd indeksu w trakcie przywracania. Potwierdzono ponowny odczyt profilu, brak zbędnych rewizji, odrzucenie cyklu folderów i aktualny wynik wyszukiwania po zmianie treści, tytułu i folderu. |
| T09, T11 · Firefox | Przeszły zapis po bezczynności i deadline ciągłej edycji, Ctrl+S i Plik → Zapisz, przełączenie notatki po zapisie oraz zatrzymanie przełączenia po błędzie. Próba utraty odpowiedzi po zatwierdzeniu operacji jest symulowana w porcie pamięciowym i sprawdza ponowienie z tym samym ID. Konflikt pokazuje obie treści. Po błędzie zamknięcia można wznowić edycję i zapis. |
| O01 · zegar kontrolowany | Przeniesienie aktywnego czasu między wizytami w tej samej notatce, osobny licznik drugiej notatki, 596 s zmian i 600 s przerwy bez punktu historii. Po dalszych 4 s pracy pojawiła się wersja. Aktywną pracę liczono jako odstępy do 5 s między zmianami tej samej treści. |
| T10 · KaTeX | 6/6 offline. Zachowanie polskiego tekstu, piętrowych ułamków, macierzy, funkcji przedziałowej, przekreśleń i błędu autora. Obce makro zgłasza błąd we właściwym bloku, zbyt długi wzór przekracza limit, odsyłacz zdalny pozostaje nieaktywny. |
| T13 i regresje P1 · Firefox | Widoki 800 × 600 i 1280 × 800. Klawiatura, fokus, zmiana rozmiarów paneli, zachowanie szkicu czatu, odzyskanie biblioteki i folderu po błędzie odczytu. |
| T08–T13 · rzeczywiste okno | Zaliczone na binarium wypakowanym z `.deb`, WebKitGTK 2.54.4 i GTK 3.24.52 w Xvfb. Nowy folder i notatka, automatyczny zapis dokładnej polskiej treści, Ctrl+S i Plik → Zapisz bez dodatkowej rewizji, przeniesienie, wymuszone zakończenie procesu po potwierdzeniu zapisu, ponowne otwarcie wyniku po fragmencie tekstu i przywrócenie wersji. Na końcu aplikacja zapisała zmianę oczekującą na autosave przy zamknięciu okna. [Edytor](screenshots/edytor.png) · [Historia i wynik wyszukiwania](screenshots/historia.png) |
| T06 · skład | Ponowna próba Arch zaliczyła ograniczenie plików, sieci, czasu, pamięci i tmpfs, oba poprawne PDF-y, nieznane makro i brak zasobu. Domyślna polityka Ubuntu 24.04.5 zatrzymała bubblewrap przed uruchomieniem Tectonic. [Arch](LATEX_P1.md) · [Ubuntu](UBUNTU_2404.md) · [Audyt dystrybucji](LATEX_LICENSES.md) |
| T07 i T42 · OCR | Walidacja 24 lokalnych kontroli, 24 stron i 5 pytań. Fikcyjna punktacja 0/903 dla wzorca i 117/903 dla wariantu z błędami. Wywołania, transfer do dostawców i koszt wyniosły zero. [Próba OCR](OCR_EVALUATION.md) |

Pakiet edytora zbudowany na Arch ważył 4,17 MiB. CodeMirror dostarcza pole edycji z przewijaniem, historią cofania i dostępem klawiaturą. KaTeX dostarcza częściowy skład i lokalne fonty, a Lucide ikony akcji. Edytor i renderer są ładowane z pakietu po otwarciu notatki. Vite i menedżery zależności są potrzebne do budowy. Gotowa aplikacja używa systemowego WebKitGTK i nie pobiera zasobów podglądu.

## Odtworzenie

```bash
pnpm install --frozen-lockfile
pnpm build
cargo test --locked --manifest-path src-tauri/Cargo.toml
node tests/editor/preview.mjs
python3 tools/ocr/rehearse.py --validate-only
python3 tools/ocr/rehearse.py
```

Dla Firefoksa uruchom `pnpm dev` i BiDi w osobnych terminalach według instrukcji P1. Po starcie wykonaj `node tests/browser/workspace.mjs`, a potem `node tests/browser/workspace.mjs --editor`. Próby aktywnego czasu przyspieszają zegar symulowanych edycji. Próba 750 ms i 5 s korzysta z rzeczywistych zegarów przeglądarki. [Konfiguracja Firefoksa](P1_REVIEW.md#powtórzenie-scenariuszy-ui)

W Arch do próby okna potrzebne są Xvfb, xauth, D-Bus, xdotool, ImageMagick, Python z PyGObject, GTK 3 i AT-SPI. Budowa korzysta z tego samego źródła i CSP co zwykły pakiet. Test tworzy tymczasowy `XDG_DATA_HOME`, uruchamia lokalne okno, wysyła zdarzenia klawiatury i sprawdza zatwierdzoną treść w SQLite na połączeniu tylko do odczytu. Operacje oraz zrzuty dotyczą testowego okna.

```bash
pnpm tauri build --bundles deb -- --locked
package=src-tauri/target/release/bundle/deb/mathnotes_0.1.0_amd64.deb
unpacked=$(mktemp -d)
bsdtar -xOf "$package" data.tar.gz | bsdtar -xf - -C "$unpacked"
xvfb-run -a -s '-screen 0 1440x960x24' dbus-run-session -- bash tests/desktop/run-flow.sh "$unpacked/usr/bin/mathnotes" docs/screenshots
```

Pierwszy start sterownika kończył się kodem 1, ponieważ PyGObject wybrał GDK 4 przed zaimportowaniem GTK 3. Sterownik przypina GDK 3. Osobny błąd automatyzacji wywołał wybór sesji Wayland przez GTK przy sterowaniu Xvfb. Próba wymusza X11 dla sterownika i aplikacji. Sterownik wybiera pozycję historii jako przełącznik AT-SPI i wysyła `WM_DELETE_WINDOW` bezpośrednio, ponieważ testowy Xvfb działa bez menedżera okien.
