# Odbiór pakietu na Ubuntu 24.04 LTS amd64

## Wynik próby izolacji

T06 pozostaje otwarte na Ubuntu. Na wznowionej maszynie QEMU z Ubuntu 24.04.5 LTS uruchomiono nadzorcę prób `python3 -B tools/latex-p1/check.py latex-profile wynik-ponowienie` jako użytkownik o UID 1000 w sesji SSH. Nadzorca zweryfikował przypięte binarium i 280 zasobów rozpakowanego profilu. Pierwsza próba izolacji zakończyła się kodem 1, zanim wystartował kompilator. Bubblewrap zgłosił `loopback: Failed RTM_NEWADDR: Operation not permitted`. Dziennik jądra odnotował odmowy uprawnień `setpcap` i `net_admin` dla `bwrap` w profilu AppArmor `unprivileged_userns`.

| Składnik | Wartość odnotowana w próbie |
|---|---|
| Jądro | `6.8.0-147-generic x86_64` |
| bubblewrap | `0.9.0-1ubuntu0.3` |
| systemd | `255.4-1ubuntu8.18`, cgroup v2 |
| strace | `6.8-0ubuntu2` |
| GCC | `4:13.2.0-7ubuntu1` |
| `kernel.apparmor_restrict_unprivileged_userns` | `1` |

Do odbioru potrzebny jest profil izolacji zgodny z domyślną polityką Ubuntu. Po jego przygotowaniu trzeba przejść pełną próbę instalacyjną pakietu offline, wykonać kontrole izolacji i składu oraz uruchomić zainstalowaną aplikację w sesji graficznej.

## Próba dedykowanego profilu · 10 grudnia 2026 r.

Na świeżym obrazie Ubuntu 24.04.5 amd64 ponownie potwierdzono odmowę systemowego bubblewrap przed uruchomieniem Tectonic. Gość QEMU miał jądro `6.8.0-147-generic`, AppArmor `4.0.1really4.0.1-0ubuntu0.24.04.9`, bubblewrap `0.9.0-1ubuntu0.3` i systemd `255.4-1ubuntu8.18`. Nadzorca porównał sumy silnika i 280 plików. Powtórka zakończyła się błędem `bwrap: loopback: Failed RTM_NEWADDR: Operation not permitted`. [Obrazy Ubuntu Noble](https://cloud-images.ubuntu.com/noble/current/)

W tej samej jednorazowej VM zainstalowano osobny diagnostyczny pakiet `mathnotes-t06a-test 0.1.1` i załadowano jego politykę. Sonda używała statycznego launchera z zamkniętym zestawem argumentów bubblewrap z przypiętych źródeł i poprawek Ubuntu. Działała jako zwykły użytkownik wewnątrz usługi systemd z limitami. Administrator wykonał instalację i załadował politykę. Przed próbą i po niej AppArmor był aktywny, `kernel.apparmor_restrict_unprivileged_userns=1`, a globalne `user.max_user_namespaces=9717`. W laboratoryjnym wariancie z `--disable-userns` launcher zatrzymał się na odmowie otwarcia lokalnego atrybutu procfs. W odrębnym wariancie diagnostycznym reguła workera jawnie zabraniała utworzenia dalszej przestrzeni użytkownika. Próba dotyczyła wyłącznie statycznego programu kontrolnego. [Model nakładania profili AppArmor](https://manpages.ubuntu.com/manpages/resolute/man2/aa_stack_profile.2.html)

| Próba diagnostyczna | Wynik |
|---|---|
| Launcher zainstalowany pod ścieżką administratora | Kod 0. Worker odczytał etykietę `mathnotes-t06-setup//&mathnotes-t06-worker (enforce)`. `/etc/passwd` było niedostępne. Dziennik jądra potwierdził odmowę `userns_create` i odmowę gniazd IPv4 UDP i TCP. |
| Kopia launchera poza ścieżką z polityki lub dodatkowy argument | Kod 125 przed uruchomieniem workera. |
| Jawny wybór etykiety przygotowawczej dla innego programu dynamicznego | Program nie zakończył rozruchu, ponieważ profil odmówił odczytu libc. |
| Jawny wybór etykiety przygotowawczej dla innego, nieszkodliwego programu statycznego | **Próba bezpieczeństwa niezaliczona.** Program spoza pakietu wykonał zaplanowany komunikat i zakończył się kodem 0. Reguła ścieżki na launcherze nie zapewnia wyłączności użycia etykiety. |

Ostatni wynik dyskwalifikuje politykę sondy. Usunięto ją z VM przed wyłączeniem gościa. T06a nadal wymaga potwierdzonego ograniczenia wejścia do etykiety przygotowawczej, instalacji właściwego pakietu i pełnej próby korpusu na Ubuntu. [Projekt i warianty](UBUNTU_2404_ISOLATION_PROPOSAL.md) · [Niezależna recenzja](T06_REVIEW.md)

## Procedura pełnego odbioru

Zbuduj pakiet na referencyjnej wersji Ubuntu i sprawdź jego instalację przy odłączonej sieci ze świeżej instalacji albo czystej migawki tej samej wersji i architektury. Zachowaj domyślne ustawienia AppArmor i przestrzeni użytkownika. Próby prowadź jako zwykły użytkownik w jego sesji graficznej z działającym `systemd --user`. Administracja pakietami wymaga uprawnień administratora. [Ograniczenia przestrzeni nazw Ubuntu](https://documentation.ubuntu.com/release-notes/24.04/#unprivileged-user-namespace-restrictions)

1. Na maszynie budującej przygotuj środowisko Tauri 2 dla Ubuntu, narzędzia Rust, Node i pnpm w wersjach z raportu. Zainstaluj m.in. `build-essential libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev libgtk-3-dev pkg-config`. Zainstaluj zależności projektu przez `pnpm install --frozen-lockfile` i `cargo fetch --locked --manifest-path src-tauri/Cargo.toml`. Przygotuj profil z dwóch archiwów według instrukcji P1. Skrypt porównuje skróty archiwów, silnika i każdego z 280 zasobów. [Budowa profilu i konfiguracja bundle.resources](LATEX_P1.md#odtworzenie)
2. Uruchom opisane tam `pnpm tauri build --bundles deb --config "$latex_config" -- --locked` na Ubuntu. Skopiuj paczkę na nośnik, zapisz wynik `sha256sum`, `dpkg-deb -I` i `dpkg-deb -c`. Potwierdź obecność zasobów pod `/usr/lib/mathnotes/latex-profile`. Kandydat zawierający silnik i zasoby służy próbie wewnętrznej do rozstrzygnięcia audytu licencji.
3. Na świeżej docelowej instalacji przygotuj przed odłączeniem sieci narzędzia odbiorowe i zależności. Z katalogu z paczką wykonaj `sudo apt-get update` oraz `sudo apt-get --download-only install ./mathnotes_0.1.0_amd64.deb bubblewrap gcc libc6-dev strace poppler-utils python3`. Zrób migawkę VM przed instalacją. Odłącz wirtualny interfejs sieciowy. Zainstaluj z dysku przez `sudo apt-get --no-download install ./mathnotes_0.1.0_amd64.deb bubblewrap gcc libc6-dev strace poppler-utils python3`. Użyj świeżego konta bez cache TeX.
4. Przenieś na maszynę katalogi `tools/latex-p1` i `tests/fixtures/latex` z zachowaniem ich położenia. Uruchom z sesji użytkownika `bash tools/latex-p1/ubuntu-check.sh "$PWD/wynik-ubuntu"`. Zapisz sumę paczki, dziennik instalacji i wygenerowany katalog. Skrypt sprawdza pakiet, izolację od plików i sieci, limity, brak pobrań, poprawne PDF-y, polskie znaki, osadzenie fontów, diagnostykę nieznanego makra oraz brakującego zasobu.
5. Uruchom zainstalowany program poleceniem `/usr/bin/mathnotes`. Utwórz notatkę, zapisz Ctrl+S, zamknij, uruchom ponownie i wyszukaj jej treść. Dołącz zrzut rzeczywistego okna. Próby kompilatora na tym etapie uruchamia wyłącznie nadzorca dla dostarczonych fixture.
6. Przy odmowie bubblewrap, niedostępnym kontrolerze cgroup, błędzie instalacji, PDF lub śladu zachowaj pierwszą odmowę i wersje pakietów. Dla AppArmor zapisz zdarzenia jądra z czasu próby. Wynik otwiera ponowną weryfikację T06 po zmianie profilu lub pakietu. Warunkiem T14 są zaliczone próby na obu systemach i rozwiązane kwestie dystrybucyjne.
