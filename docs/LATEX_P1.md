# T06 · Próba pełnego składu offline

Próba na Arch Linux x86_64 przeszła z zasobami wypakowanymi z pakietu próbnego `.deb`. Profil obejmuje Tectonic 0.17.0 w statycznym wydaniu musl oraz 280 plików o łącznym rozmiarze 13 745 850 bajtów, wybranych z bundla `v33 / tlextras-2022.0r0`. Pakiet próbny z aplikacją i profilem zajmuje 16 741 990 bajtów. Kompilację uruchamia narzędzie odbiorowe dla plików testowych. Przypadek użycia w aplikacji przewiduje T14. [Manifest plików i sum](../tools/latex-p1/profile.json) · [Wydanie Tectonic](https://github.com/tectonic-typesetting/tectonic/releases/tag/tectonic%400.17.0)

| Przypadek | Zasoby bezpośrednie i pośrednie | Wynik na Arch |
|---|---|---|
| `polski.tex` | Format XeLaTeX, `article`, `babel` z `polish.ldf` i wzorcami dzielenia, `fontspec`, `expl3` oraz Latin Modern Roman | 1 strona, 5 454 B, osadzony Latin Modern. `pdftotext` odczytał m.in. „Zażółć gęślą jaźń” i „Żółć, źdźbło, ławka, rękopis.” |
| `matematyka.tex` | `amsmath`, `amssymb`, `amsthm`, mapy i metryki fontów, Computer Modern, AMS i Latin Modern | 1 strona, 14 583 B, osadzone fonty. Macierz, funkcja przedziałowa, całka i wielowierszowy dowód. |
| `errors/undefined.tex` | Bazowy format i klasa `article` | Diagnostyka niezdefiniowanego makra, bez PDF. |
| Brak `polish.ldf` | Kopia profilu bez pliku językowego, nowy katalog roboczy i cache | Błąd `babel` z nazwą języka, bez PDF. |
| Brak lub zmiana przypiętego zasobu | Kontrola binarium i dokładnej listy zasobów przed wejściem do kompilatora | Odmowa profilu przed uruchomieniem. |
| Plik poza zadaniem, kontrolny nasłuch hosta, zapis ponad limit | Bubblewrap 0.13.1 z przestrzeniami PID, użytkownika i sieci, bez montowania katalogów hosta, tmpfs 64 MiB | Brak dostępu do pliku i gniazda kontrolnego, `ENOSPC` po 64 MiB. |
| Przekroczenie czasu lub pamięci | `systemd --user` 262, `MemoryMax=512M`, `MemorySwapMax=0`, `TasksMax=32`, `CPUQuota=100%`, `RuntimeMaxSec=30s` | Kontrola z czasem skróconym do 2 s kończy się jako `timeout`. Próba zaalokowania 600 MiB kończy się jako `oom-kill`. |

`strace` potwierdził uruchomienie Tectonic, odczyt dokumentu i brak wywołań `AF_INET` oraz `AF_INET6` w czterech przebiegach składu. Każdy przebieg miał nowy tmpfs z pustym cache. Skład poprawnych dokumentów zajmował 1,69–1,83 s pod `strace`, z pamięcią szczytową cgroup 212,6–213,6 MiB. Fontconfig zgłaszał brak domyślnej konfiguracji systemu. Potrzebne fonty odczytano z bundla i osadzono w PDF. [Próbki](../tests/fixtures/latex/) · [Nadzorca próby](../tools/latex-p1/check.py)

## Odtworzenie

Potrzebne są `bubblewrap`, aktywny systemd użytkownika z cgroup v2, `strace`, Python 3, kompilator C z biblioteką statyczną i opcjonalnie Poppler do odczytu wyników. Uruchom kroki z głównego katalogu repozytorium. Pobranie służy wyłącznie przygotowaniu zasobów. Sprawdzenie odczytuje pliki lokalnie i odłącza sieć dla kompilatora.

```bash
latex_test=$(mktemp -d)
curl --proto '=https' -fL 'https://github.com/tectonic-typesetting/tectonic/releases/download/tectonic%400.17.0/tectonic-0.17.0-x86_64-unknown-linux-musl.tar.gz' -o "$latex_test/engine.tar.gz"
curl --proto '=https' -fL 'https://relay.fullyjustified.net/default_bundle_v33.tar' -o "$latex_test/bundle.tar"
python3 -B tools/latex-p1/prepare.py "$latex_test/engine.tar.gz" "$latex_test/bundle.tar" "$latex_test/profile"
```

Drugie archiwum ma 2,88 GB. Skrypt weryfikuje sumy obu archiwów przed wyborem zasobów i sumy poszczególnych plików przed opublikowaniem profilu. Konfiguracja pakietu testowego dodaje pliki przez Tauri `bundle.resources`.

```bash
latex_config=$(python3 -c 'import json,sys; p=sys.argv[1]; print(json.dumps({"bundle":{"resources":{p+"/tectonic":"latex-profile/tectonic",p+"/bundle":"latex-profile/bundle"}}}))' "$latex_test/profile")
pnpm tauri build --bundles deb --config "$latex_config" -- --locked
mkdir "$latex_test/unpacked"
bsdtar -xOf src-tauri/target/release/bundle/deb/mathnotes_0.1.0_amd64.deb data.tar.gz | bsdtar -xf - -C "$latex_test/unpacked"
python3 -B tools/latex-p1/check.py "$latex_test/unpacked/usr/lib/mathnotes/latex-profile" "$latex_test/results"
pdftotext "$latex_test/results/polski.pdf" -
pdffonts "$latex_test/results/matematyka.pdf"
```

## O04 · Propozycja pakietu

Przyjąć ten zestaw jako kandydata profilu PL do ponownej próby na czystym Ubuntu 24.04 LTS. Jako pierwszy kandydat dystrybucji służy `.deb` zbudowany na platformie referencyjnej. W tej sesji brakowało uruchomionej instalacji referencyjnej Ubuntu. Pozostają do sprawdzenia instalacja, zgodność bubblewrap i cgroup oraz domyślne ograniczenia przestrzeni użytkownika przez AppArmor. Audyt dystrybucji musi objąć źródła i teksty licencji poszczególnych zasobów, zależności pośrednie, silnik z dołączonymi bibliotekami i wzorce językowe. Wstępnie zidentyfikowano LPPL dla `babel-polish`, GUST Font License dla Latin Modern i SIL OFL dla AMS Fonts. [Ubuntu 24.04](https://documentation.ubuntu.com/release-notes/24.04/#unprivileged-user-namespace-restrictions) · [babel-polish](https://ctan.org/pkg/babel-polish) · [Latin Modern](https://ctan.org/pkg/lm) · [AMS Fonts](https://ctan.org/pkg/amsfonts)
