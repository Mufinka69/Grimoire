# Projekt izolacji T06 na Ubuntu 24.04

## Status

To projekt po próbie technicznej, z otwartą granicą wejścia do etapu przygotowawczego. Złożona etykieta zadziałała w sondzie. Na tym samym Ubuntu zewnętrzny program statyczny uruchomił się po jawnym wyborze etykiety setup. Pierwotne założenie o wyłącznym dostępie za pośrednictwem launchera zostało odrzucone. [Wynik próby](UBUNTU_2404.md#próba-dedykowanego-profilu--10-grudnia-2026-r)

## Warunek wdrożenia i warianty

Przy domyślnych ustawieniach Noble zwykły użytkownik musi otrzymać odmowę na granicy przejścia lub wykonania programu, zanim obcy kod zacznie działać z uprawnieniami setup. Próby negatywne obejmują zmianę etykiety przez działający proces i uruchomienie obcej statycznej kontrolki z wybraną etykietą. Dziennik ma potwierdzić przyczynę odmowy. Próba pozytywna wymaga rzeczywistej etykiety zainstalowanego launchera i workera. Sam sprawdzian argumentów wewnątrz launchera dotyczy tylko wywołań przechodzących przez ten program.

1. Jeśli mechanizm Ubuntu lub wspierany backport pozwoli zawęzić faktyczne wejście do etykiety, zweryfikować go na aktualnym Noble razem ze stałym zestawem operacji i limitem zasobów. Następnie wykonać pełną procedurę obu systemów.
2. Jeśli profil pozostaje jawnie dostępny, rozważyć przygotowanie przestrzeni przez usługę zarządzaną przez system, która uruchamia proces składu jako zwykły użytkownik. Taką zmianę granicy zaufania trzeba zatwierdzić w D06/O04. Projekt musi ograniczyć aktywację i wejście usługi, odłączyć sieć i dane hosta, zachować limity i przerwanie całego drzewa oraz przejść osobny przegląd.

## Uruchomienie

Pakiet instaluje statyczny launcher i worker w katalogu pod kontrolą administratora, wraz z przypiętym Tectonic i bundlem. Ubuntu ładuje profil AppArmor w trybie enforce przypięty wyłącznie do ścieżki launchera. Aplikacja i skład działają z rzeczywistym UID zwykłego użytkownika. Instalacja polityki wymaga administratora. Pakiet pozostawia ustawienia jądra i profili systemowych Ubuntu bez zmian.

Nadzorca uruchamia launcher jako proces przejściowej usługi systemd użytkownika. Usługa obejmuje launcher, bubblewrap i wszystkie procesy składu. Zachowuje MemoryMax=512M, MemorySwapMax=0, TasksMax=32, CPUQuota=100%, RuntimeMaxSec=30s, TimeoutStopSec=1s i KillMode=control-group. Nadzorca ogranicza wejście, PDF i diagnostykę również po stronie hosta. Po anulowaniu zatrzymuje właściwą usługę i odbiera wynik dopiero po ustaniu jej procesów. Kod produkcyjnego przypadku użycia i umowa IPC pozostają zakresem T14.

Launcher sprawdza oznaczenie AppArmor na Ubuntu przed przyjęciem zadania i odrzuca argumenty od wywołującego. Przekazuje do bubblewrap wyłącznie argumenty zdefiniowane w oprogramowaniu i oczyszczone środowisko. Zamyka odziedziczone deskryptory poza kontrolowanymi potokami i własnym deskryptorem danych wejściowych. Wejście ma ograniczoną długość. Launcher tworzy migawkę danych i przekazuje ją przez deskryptor do `--ro-bind-data` pod stałą ścieżką. Wywołujący bezpośrednio launcher korzysta z tych samych ograniczeń. Dostęp do launchera zapewnia wykonanie jednego z góry określonego programu składu. Przed przekazaniem danych launcher potwierdza własne członkostwo w dedykowanej usłudze, jej ustawienia czasu i odczytuje efektywne limity z cgroup v2. Próby bezpośrednie poza usługą oraz w usłudze bez wymaganego limitu muszą skończyć się przed wykonaniem silnika. Test nie może polegać na nazwie jednostki lub parametrze przekazanym przez wywołującego.

Bubblewrap tworzy przestrzenie nazw użytkownika, montowania, PID, IPC, sieci i UTS, blokuje dalsze przestrzenie użytkownika i tworzy nową sesję. Przestrzeń składu mieści zasoby do odczytu, jeden dokument wejściowy i tmpfs 64 MiB jako katalog pracy, HOME i cache. Jeśli odczyt etykiety wykonuje worker, montuje się procfs jego przestrzeni PID i dopuszcza wyłącznie potrzebny atrybut. Podstawowe urządzenia wymagają jawnego wyliczenia. Worker uruchamia absolutną ścieżkę przypiętego Tectonic z `--untrusted`, `--only-cached` i lokalnym bundlem. Po wyjściu silnika worker sprawdza zwykły plik, rozmiar i nagłówek PDF, następnie przesyła wynik własnym potokiem. Wyjście silnika jest diagnostyką i podlega limitowi.

## Polityka Ubuntu

Profil wejściowy przyznaje `userns` oraz uprawnienia potrzebne do skonfigurowania izolowanych przestrzeni nazw. Ustalenie ostatecznego zbioru reguł wymaga audytu na Noble. Cele exec są ograniczone do stałych ścieżek pomocnika i silnika wewnątrz przestrzeni składu. Projekt wymaga dziedziczenia polityki launchera i zamkniętego zestawu argumentów. W laboratoryjnym pakiecie wbudowano kod bubblewrap w launcher, aby uniknąć reguły wykonania dla ogólnego `/usr/bin/bwrap`. Sam bubblewrap nie otrzymuje nowego profilu zezwalającego na uruchamianie dowolnych poleceń. Przy wymianie binariów profil może dotyczyć wyłącznie niepisalnych ścieżek z pakietu. Brak polityki, niezgodność oznaczenia, tryb complain lub niedostępne ograniczenia usługi powodują odmowę pełnego składu.

Przed wykonaniem Tectonic worker musi dodać etykietę z regułami ograniczającymi dostęp do zasobów i katalogu pracy. Profil workera nie przyznaje przestrzeni użytkownika, montowania, capabilities, sieci, ptrace ani zapisu pod adresami atrybutów profilu. Warstwy AppArmor działają łącznie. Sprawdzić możliwość dodania etykiety przez regułę exec w wersji parsera Noble. Drugą metodą do sprawdzenia jest `aa_stack_profile` jako pierwsza operacja statycznego workera po wejściu do sandboxa, z weryfikacją etykiety przed exec silnika. Ta metoda wymaga osobnego sprawdzenia dostępu do procfs i możliwości odebrania praw potrzebnych podczas konfiguracji.

Bubblewrap 0.9.0 ustawia `PR_SET_NO_NEW_PRIVS` już na początku. Linux 6.8 sprawdza podzbiór etykiet AppArmor podczas zmiany domeny po ustawieniu tej flagi. Dokładanie etykiety pozwala zachować dotychczasowe ograniczenia. Mechanizm `--exec-label` upstream bubblewrap korzysta z SELinux. [Bubblewrap 0.9.0](https://raw.githubusercontent.com/containers/bubblewrap/v0.9.0/bubblewrap.c) · [Implementacja etykiet bubblewrap](https://raw.githubusercontent.com/containers/bubblewrap/v0.9.0/utils.c) · [Linux 6.8, zmiana domeny AppArmor](https://raw.githubusercontent.com/torvalds/linux/v6.8/security/apparmor/domain.c)

## Próba

- Ubuntu 24.04 po instalacji z pakietu i uruchomieniu konta zwykłego użytkownika. Zapisać wersje pakietów, stan enforce, `kernel.apparmor_restrict_unprivileged_userns=1`, oznaczenie launchera i rzeczywistą etykietę workera. Sprawdzić odmowę przy braku profilu wydaniowego. Przywrócić profil przed kolejnymi próbami.
- Sprawdzić brak opcji przekazywanych do bubblewrap przez użytkownika, odporność na zmienne loadera, zamknięcie obcych deskryptorów, odcięcie plików domowych, próby dostępu do sieci oraz brak nowych przestrzeni nazw użytkownika z workera. Próby sprawdzające cały zestaw uprawnień workera wymagają testowego odpowiednika z takimi samymi regułami.
- Sprawdzić rzeczywisty cgroup i jego limity przez obserwatora poza usługą. Przed anulowaniem lub zadziałaniem limitu potwierdzić żywego potomka i zgodność identyfikatora grupy z zadaniem. Po zakończeniu warunkiem jest zniknięcie grupy albo `populated 0` w jej `cgroup.events`. Powtórzenie po anulowaniu dostaje nową usługę i pusty katalog roboczy.
- Powtórzyć na Arch z domyślną polityką środowiska. Gdy AppArmor jest aktywny, tryb uruchomienia ma jawnie uwzględniać jego politykę. Sprawdzić korpus, fonty, brak próby pobrania, błąd brakującego zasobu, limity i przerwanie. Obserwacja syscalli nie może osłabiać instalowanej polityki. Jeśli ptrace zmienia zachowanie AppArmor, użyć obserwacji spoza drzewa usług w środowisku testowym.
- Sprawdzić budowę i instalację pakietu referencyjnego offline oraz odtworzyć pełne uruchomienie z sesji graficznej. Wynik przyjąć razem z audytem redystrybucji.

## Dotychczasowa próba Arch

Istniejący nadzorca przechodzi 10 grudnia 2026 r. na aktualnym Archu z lokalnym przypiętym silnikiem i bundlem. Zaliczone zostały odmowa dostępu do pliku hosta i nasłuchu hosta, limit tmpfs, timeout, OOM, oba dokumenty poprawne, niezdefiniowane makro oraz brak `polish.ldf`. Ślady w `/tmp/mathnotes-t06a-existing-outside` potwierdzają brak wywołań IP w składzie. Wynik dotyczy istniejącego nadzorcy testowego i zasobów, bez proponowanego launchera ani polityki Ubuntu.
