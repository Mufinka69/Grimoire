# Niezależna recenzja P1

**9 grudnia 2026 r.** Implementację wykonano z rolami frontend, backend i ai-engineer na GPT-6.2 Sol. Niezależny reviewer działał na GPT-6.2 Astra. Reviewer powtórzył próby przeglądarkowe, Rust, walidację OCR i lokalny skład oraz obejrzał dowody z wydaniowego webview. [Zakres i stan odbiorów](PROGRESS.md#odbiory-p1--9-grudnia-2026-r)

## Ustalenia i ponowna weryfikacja

| Waga | Ustalenie | Wynik po poprawce |
|---|---|---|
| Średnia · T42 | Dodatkowy blok tekstu nie podnosił CER, a pusta lista bloków była liczona jako poprawna odpowiedź. | Reviewer powtórzył oba przypadki na `pl-09`. Dopisek daje 24/56 błędów znaków, a pusta lista daje błąd formatu. Obie symulacje zachowały 0/903 i 117/903. [Punktacja](../tools/ocr/rehearse.py) |
| Średnia · T02/T04 | Widok biblioteki sprowadzał brak obsługi nowszej bazy i blokadę writera do jednej propozycji ponowienia. | Firefox potwierdził ponowienie po zwolnieniu aktywnego profilu, osobną wskazówkę aktualizacji dla nowszego schematu oraz zwykłe ponowienie po błędzie przejściowym. [Widok](../src/features/library/LibraryList.tsx) · [Scenariusz](../tests/browser/workspace.mjs) |
| Niska · T06 | Pusty ślad mógł pozornie potwierdzić brak połączeń IP. | Próba wymaga śladu uruchomienia Tectonic oraz otwarcia wejścia, po czym sprawdza gniazda IP. Reviewer odtworzył skład i przebieg z brakującym zasobem. [Nadzorca próby](../tools/latex-p1/check.py) |

Próba natywna ujawniła też, że WebKit tworzy nadrzędny katalog danych z prawami 0755, a magazyn odmawia otwarcia profilu w takim katalogu. Po wydzieleniu `app_data_dir/profile` świeży profil ma 0700, a okno wczytuje „Granice ciągów”. Reviewer potwierdził zmianę ścieżki, uprawnienia i zrzut z natywnego okna. [Punkt wejścia Rust](../src-tauri/src/lib.rs)

## Wyniki wykonanych prób

| Zakres | Środowisko i dowód |
|---|---|
| T01 i T03 | Firefox 161.0.1 przez WebDriver BiDi, 800 × 600 oraz 1280 × 800. Wybór pozycji, rozmiary obu paneli, zamknięcie i otwarcie, powrót fokusu, widoczność tytułu oraz zachowanie szkicu. `pnpm build` i `tsc --noEmit` przeszły. |
| T02 i T05 | WebKitGTK 2.54.4 w Xvfb na Arch. Z typowego `.deb` i w `pnpm tauri dev` można było wybrać pozycję klawiaturą. W trybie dev uruchomiono zadanie i zaobserwowano postęp. Pakiet odbiorowy z tym samym manifestem ACL i CSP pokazał `PASS P1`. Strona odbiorowa otrzymała listę, odmowę `ipc_probe_denied` i zdarzenie naruszenia `img-src`. Serwer odnotował jedno wcześniejsze, kontrolne żądanie z `curl` i zero żądań z webview. Po wymianie kanału odebrano aktualną migawkę i dalszy postęp. Ponowienie anulowania zachowało ten sam numer stanu końcowego. |
| T04 i T05 | `cargo test --locked --manifest-path src-tauri/Cargo.toml` dał 8 zaliczeń. Reviewer odtworzył 5 prób profilu i 3 próby kolejki w trybie `--offline`. Przeszły też `cargo fmt --check` i Clippy z `-D warnings`. |
| T06 | Reviewer niezależnie wykonał próbę Arch na przypiętym profilu i sprawdził ślady z zasobów rozpakowanej paczki próbnej. Kontrole pliku hosta, sieci, czasu, pamięci i tmpfs przeszły. Artefakt badawczy nie obejmuje czystej instalacji Ubuntu 24.04 LTS. [Raport](LATEX_P1.md) |
| T07 i T42 | Reviewer sprawdził 24 kontrolne obrazy, 24 strony PDF, wybrane oznaczenia, pięć pytań i klucz oraz stawki obu modeli. Lokalny test fikcyjnych odpowiedzi przeszedł, a jakość modeli pozostaje niezmierzona. Do właściwego odbioru T07 potrzebne są zdjęcia odręcznych notatek, niezależne oznaczenia i akceptacja progów. [Protokół i wyniki](OCR_EVALUATION.md) |

## Powtórzenie scenariuszy UI

Uruchom `pnpm dev` i Firefoksa z tymczasowym profilem w osobnych terminalach. Poniższe polecenie BiDi korzysta domyślnie z lokalnych portów 1420 i 9222.

```bash
firefox --headless --profile "$(mktemp -d)" --remote-debugging-port 9222
```

```bash
node tests/browser/workspace.mjs
```

Próba desktopowa używa osobnego pakietu ze stroną `tests/desktop` w miejscu zwykłych zasobów Vite. Wyjściowy `.deb` ma tę samą nazwę co zwykły pakiet. Zachowaj jego kopię przed zbudowaniem próby, jeśli potrzebujesz obu.

```bash
desktop_test=$(mktemp -d)
pnpm exec vite build tests/desktop --outDir "$desktop_test/dist"
desktop_config=$(python3 -c 'import json,sys; print(json.dumps({"build":{"frontendDist":sys.argv[1],"beforeBuildCommand":""}}))' "$desktop_test/dist")
pnpm tauri build --bundles deb --config "$desktop_config" -- --locked
mkdir "$desktop_test/unpacked" "$desktop_test/http"
bsdtar -xOf src-tauri/target/release/bundle/deb/mathnotes_0.1.0_amd64.deb data.tar.gz | bsdtar -xf - -C "$desktop_test/unpacked"
printf '<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" />\n' > "$desktop_test/http/probe.svg"
python3 -m http.server 19424 --bind 127.0.0.1 --directory "$desktop_test/http"
```

Gdy serwer działa, wykonaj kontrolny `curl -f http://127.0.0.1:19424/probe.svg`. Uruchom `$desktop_test/unpacked/usr/bin/mathnotes` w sesji graficznej z nowym `XDG_DATA_HOME`. Oczekiwane są `PASS P1` w oknie i jedno żądanie GET na serwerze. Zakończ kontrolny serwer po próbie. W Xvfb potrzebne są Xvfb i `xauth`. [Kod próby](../tests/desktop/probe.js)

W automatycznej powtórce użyj świeżej sesji Xvfb i D-Bus. Sterownik sam uruchamia lokalny serwer kontrolny i odczytuje widoczny wynik z AT-SPI. Wykonaj próbę po wypakowaniu pakietu ze stroną IPC i przy wolnym porcie 19424.

```bash
xvfb-run -a -s '-screen 0 1440x960x24' dbus-run-session -- bash -c '
  export ATSPI_DBUS_IMPLEMENTATION=dbus-daemon GDK_BACKEND=x11
  dbus-update-activation-environment ATSPI_DBUS_IMPLEMENTATION
  python3 -B tests/desktop/run-probe.py "$1"
' -- "$desktop_test/unpacked/usr/bin/mathnotes"
```
