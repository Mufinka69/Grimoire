# Raport odbioru P2 · stan do T06

Właściciel odebrał T08–T13 10 grudnia 2026 r. Edytor, trwały zapis, historia, wyszukiwanie i szybki podgląd są dostępne. Pełny skład i podgląd PDF czekają na odbiór T06. [Decyzja właściciela](DECISIONS.md) · [Testy funkcji edytora](P2_TESTS.md) · [Recenzja edytora](P2_REVIEW.md)

Wyniki poniżej pochodzą z przekazania v5. Aktualne dowody i otwarte kryteria opisuje [raport v6](V6_REPORT.md).

## Regresja P1 i P2

| Przebieg | Wynik |
|---|---|
| Rust offline | 13/13. Przeszły też `cargo fmt --check` i Clippy z `-D warnings`. Próby obejmują migrację i kopię SQLite, brak miejsca, konflikt, idempotencję, wycofanie przywracania, wyszukiwanie i wyścig zakończenia z anulowaniem zadania. |
| Frontend | `pnpm build` i 6/6 przypadków KaTeX przeszły. Cały korpus otrzymał oczekiwane wyniki, w tym niedozwolony odsyłacz, nieznane makro i limit długości. |
| Firefox 161.0.1 | Dwa rozmiary okna, fokus, klawiatura i obsługa błędów biblioteki. Zapis po 744 ms bezczynności i 5002 ms ciągłej edycji. Przeszły ręczny zapis, przełączanie, zachowanie szkicu po awarii, konflikt, przywracanie i zamknięcie. Osobny scenariusz z zegarem kontrolowanym potwierdził 10 min pracy ze zmianami. |
| Wydaniowy WebKitGTK · T02 i T05 | `PASS P1`. Z obrazu testowego było jedno żądanie kontrolne HTTP i zero z webview. IPC odrzuciło niedozwolone polecenie. Przeszły postęp, ponowne podłączenie i dokładnie jeden wynik anulowania. [Test wydania](../tests/desktop/run-probe.py) |
| Wydaniowy WebKitGTK · T08–T13 | `PASS native` na Arch z binarium z nowo zbudowanego `.deb`. Test przez AT-SPI i Xvfb w osobnej przestrzeni sieciowej z samym nieaktywnym interfejsem loopback. Przeszły zapis polskiego źródła, oba polecenia ręcznego zapisu bez duplikatu, przeniesienie, wymuszony restart, wyszukiwanie, przywrócenie i zapis oczekującej zmiany przy zamknięciu. |
| Lokalny OCR | Walidacja 24 obrazów, 24 przypisanych stron i 5 pytań. Przeszła fikcyjna punktacja 0/903 i 117/903 dla dwóch wariantów. Wywołania, transfer do dostawców i koszt wyniosły zero. T07 i T42 pozostają częściowe. |
| T06 · Arch | Przeszły izolacja pliku i sieci, limit tmpfs 64 MiB, timeout, OOM oraz anulowanie żywego procesu. Obserwator potwierdził limity CPU, pamięci, swapu i liczby procesów, a po zatrzymaniu usunięcie cgroup. Oba poprawne PDF-y, nieznane makro i brak zasobu dały spodziewane wyniki. Ślady potwierdzają uruchomienie Tectonic i brak wywołań IP, odczytano polskie znaki i potwierdzono dziewięć osadzonych fontów. Odrzucono testowy symlink binarium. |

Środowisko desktopowe to Arch Linux x86_64, GTK 3.24.52, WebKitGTK 2.54.4, Node 26.14.0, pnpm 12.27.0 i Rust 1.100.1. Próby uruchomiono na syntetycznych danych. Wydaniowy pakiet edytora z przebiegu regresji ma SHA-256 `f2f3e41c1151aec7467f8ed2ae972d96adc9c5a194e9dbd3b3ff8fc55eeed09f`. [Instrukcje prób edytora](P2_TESTS.md#odtworzenie) · [Instrukcje wydaniowej próby P1](P1_REVIEW.md#powtórzenie-scenariuszy-ui)

## Pozostałe warunki odbioru

- **T06a pozostaje otwarte.** Poprawiono dowody badań na Arch. Na Ubuntu sonda złożonej etykiety zaliczyła kontrole ograniczonego workera. Osobny test wykazał dostępność etykiety przygotowawczej dla statycznego programu spoza pakietu. Politykę wycofano, a pełny korpus w produkcyjnym profilu na Ubuntu pozostaje do sprawdzenia. [Wynik Ubuntu](UBUNTU_2404.md) · [Projekt i możliwe rozwiązania](UBUNTU_2404_ISOLATION_PROPOSAL.md)
- **T06b pozostaje otwarte.** Potwierdzono zgodność 280 pozycji inwentarza z przypiętym profilem, zidentyfikowano zadanie wydania Tectonic oraz przypięto kandydacki obraz do odtworzenia. Nadal trzeba potwierdzić odpowiadające źródła i warunki redystrybucji silnika oraz spornych zasobów. Zachowanie profilu 280 plików wymaga potwierdzenia ich praw. Wariant ograniczony do PL i własna przypięta budowa silnika wymagają rozstrzygnięcia O04 oraz powtórzenia prób. [Audyt](LATEX_LICENSES.md) · [Odtworzenie](TECTONIC_BUILD_PROVENANCE.md)
- **T14 i T15 pozostają zablokowane.** Zakres obecnej recenzji obejmuje T06 i testy regresji, a aplikacja nadal udostępnia szybki podgląd KaTeX. [Niezależna recenzja T06](T06_REVIEW.md)

## Zestawienie zmian

- Nadzorca prób T06 odrzuca dowiązania zasobów, wiąże anulowanie z obserwowaną cgroup i zapisuje dowód faktycznych limitów i zakończenia procesów. Skrypt Ubuntu wymaga aktywnego AppArmor i domyślnej restrykcji przestrzeni użytkownika. [Nadzorca](../tools/latex-p1/check.py) · [Skrypt próby instalacyjnej](../tools/latex-p1/ubuntu-check.sh)
- Wydaniowy test ACL, CSP i kolejki ma sterownik AT-SPI, który sprawdza widoczny wynik i kontrolne żądanie HTTP. [Test P1](../tests/desktop/run-probe.py)
- Uzupełniono inwentarz pochodzenia zasobów i propozycję odtwarzalnej budowy Tectonic z przypiętych źródeł. [Audyt](LATEX_LICENSES.md) · [Odtworzenie](TECTONIC_BUILD_PROVENANCE.md)
