# MathNotes · raport przekazania v6

Właściciel potwierdził wyniki T01–T05 i T08–T13. Import, odczyt binarny i wznawialny indeks PDF (T16, T17, T20) mają implementację, próby na Arch i niezależną recenzję. Czekają na odbiór właściciela. T06 i pełny P2 pozostają otwarte. [Backlog](TASKS.md) · [Decyzje](DECISIONS.md) · [Recenzja GPT-6.2 Astra](V6_REVIEW.md)

## Zestawienie zmian kodu

| Zakres | Zmiana | Pliki |
|---|---|---|
| T16 · import PDF | Natywny wybór GTK, sprawdzenie nagłówka i limit 512 MiB, SHA-256, atomowa publikacja w magazynie przed transakcją SQLite. Ponowienie jest idempotentne. Przerwany proces pozostawia spójny profil, a świeży import naprawia uszkodzony obiekt o tym samym rozmiarze. | [Magazyn i testy](../src-tauri/src/pdf.rs) · [Polecenia](../src-tauri/src/pdf_commands.rs) · [Migracja](../src-tauri/migrations/0003_pdf.sql) |
| T17 · zakresy PDF | Identyfikator niezmiennej wersji i półotwarty zakres. Odpowiedź binarna do 1 MiB, maksymalnie cztery równoległe odczyty po stronie Rust. Przypięty PDF.js korzysta z lokalnego workera i zasobów w osobnym pakiecie próbnym. | [Adapter Tauri](../src/platform/tauri/pdf.ts) · [Czytanie w PDF.js](../src/platform/pdf/document.ts) · [Scenariusz desktopowy](../tests/desktop/pdf_flow.py) |
| T20 · indeks | Jedno aktywne indeksowanie w profilu, transakcja dla FTS5 i checkpointu, przerwanie oczekiwania na worker, odrzucanie spóźnionych partii, wznowienie od zapisanej strony. Ukończony skan ma stan bez warstwy tekstowej. | [SQLite i kontrola prób](../src-tauri/src/pdf_index.rs) · [Migracja indeksu](../src-tauri/migrations/0003_pdf_index.sql) · [Ekstrakcja PDF.js](../src/platform/pdf/index.ts) |
| T06b · profil PL+EN | Zestaw 104 plików o łącznym rozmiarze 5 258 138 B, lista skrótów, mapy fontów, noty i inwentarz pochodzenia. Skrypt odtwarza profil z przypiętego materiału wejściowego. | [Skrypty i manifest](../tools/latex-pl-en/) · [Profil i otwarte licencje](LATEX_PL_EN.md) |
| T06b · Tectonic | Przepis dla przypiętej wersji 0.17.0, lockfile, spis zależności Cargo oraz manifest bibliotek dynamicznych na Arch. Skład offline działa z dokładnie wskazanymi bibliotekami zamontowanymi do odczytu. | [Skrypt i manifesty](../tools/tectonic-build/) · [Dowód i ograniczenia](TECTONIC_ARCH_BUILD.md) |
| T06a · Ubuntu | Projekt aktywacji przez systemowe gniazdo, z nadzorcą poza cgroup workera i oddzielnym nieuprzywilejowanym UID dla składu. Projekt obejmuje limity instancji, termin odebrania żądania i sprawdzenie sprzątania przed odpowiedzią. Wdrożenie wymaga decyzji właściciela. | [Projekt](LATEX_SUPERVISOR_PROPOSAL.md) · [Niezależna recenzja](V6_REVIEW.md) |

## Wyniki zakończonych prób

| Próba | Wynik |
|---|---|
| Arch · Rust offline | 24/24. Przeszły `cargo fmt --check` i Clippy z `-D warnings`. Zestaw obejmuje zapis i przywracanie po błędzie, migrację z kopią, przerwanie importu przed i po publikacji, naprawę uszkodzonego obiektu, wycofanie partii indeksu, restart i ponowienie. |
| Arch · Vite, TypeScript, Firefox 161.0.1 | `pnpm build`, 6/6 prób KaTeX i scenariusze przeglądarkowe zakończone powodzeniem. Przeszły nawigacja, fokus, odzyskanie po błędzie biblioteki, autosave po ok. 741 ms i przy ciągłej edycji po ok. 5 s oraz kontrolowany punkt historii po 10 min pracy ze zmianami. |
| Arch · wydaniowy WebKitGTK 2.54.4 | `PASS T17 T20` w pakiecie próbnym `.deb`, z odłączoną siecią i z natywnym selektorem GTK. Odczyt pierwszej strony 500-stronicowego PDF pobrał 410 754 B z 105 137 282 B w siedmiu odczytach, po maks. 65 536 B. Sprawdzono rzeczywisty render, lokalną CMap, typowane błędy IPC, ponowienie partii, wynik podczas indeksacji, przerwanie, wznowienie od strony 5 i skan bez tekstu. Płaskie drzewo stron w osobnej próbce przekroczyło dodatkowy cel 10% transferu. [Dokładne wyniki](PDF_P3_TESTS.md) |
| Arch · wydanie edytora | Zwykły `.deb` zbudowany. Dowody natywnego przepływu edytora i kontroli IPC odebrane w v5. Ich osobnych przebiegów v6 nie domknięto. [Wyniki v5](P2_ACCEPTANCE.md) |
| Arch · LaTeX | Dwie czyste budowy Tectonic dały identyczny ELF o SHA-256 `8e92a7bb79095ac05c4a912b4e6ac40cb58f28521203607ea7093948d08d69f2`. Profil PL+EN z tym silnikiem przeszedł zimny skład offline: trzy poprawne źródła, dzielenie polskie i angielskie, błąd makra i brak `polish.ldf`. Przeszły kontrole dostępu do plików i sieci, limit tmpfs, czas, pamięć, anulowanie i sprzątanie cgroup. PDF matematyczny osadził dziewięć fontów. [Próba](TECTONIC_ARCH_BUILD.md) |
| Lokalny OCR | Walidacja 24 obrazów i przypisanych stron oraz pięciu pytań. Lokalna punktacja 0/903 dla wzorca i 117/903 dla wariantu z błędami. Zero wywołań, przesłanych próbek i kosztów. Jakość modeli OCR pozostaje niezweryfikowana. [Protokół](OCR_EVALUATION.md) |

Niezależny reviewer potwierdził poprawki atomowej naprawy obiektu, wyłączności indeksowania i przerwania zawieszonej ekstrakcji. Próba wydaniowa dodatkowo zweryfikowała dostęp do lokalnej CMap przy rzeczywistej polityce CSP. Uwagi o granicy zaufania włączono do projektu Ubuntu. [Ustalenia i poprawki](V6_REVIEW.md)

## Otwarte kryteria i zależności

- **T06a.** W v5 AppArmor na Ubuntu 24.04 dopuścił nieautoryzowane wejście do etykiety przygotowawczej. Projekt v6 usuwa publiczny punkt wejścia i przenosi przygotowanie do ograniczonej usługi systemowej. Czeka na decyzję właściciela, implementację i pełne próby po instalacji na Arch i Ubuntu z domyślnymi zabezpieczeniami. [Dowód v5](UBUNTU_2404.md) · [Projekt v6](LATEX_SUPERVISOR_PROPOSAL.md)
- **T06b.** Budowy potwierdzają odtwarzalność dla dynamicznego ELF w jednej konfiguracji Arch. Odbiór wymaga zgodnego kandydata Ubuntu, odpowiadających źródeł i not faktycznie linkowanych składników, dostępu do pełnych prac LPPL i potwierdzenia pochodzenia metryk oraz mapy `tex-text.tec`. Otwarte pozostają test przygotowania z pełnego archiwum v33, próba aktualizacji z istniejącym cache oraz instalacja i offline na czystym Ubuntu. [Szczegóły audytu](LATEX_PL_EN.md) · [Zależności silnika](TECTONIC_ARCH_BUILD.md)
- **P2 i dalsze P3.** T14 wymaga całego T06, a T15 wymaga T14. T18 czeka na T15, a T19 i T21 na T18. Działający webview próbny stanowi dowód dla T17 i T20. Produkcyjny czytnik i nawigacja z wyników pozostają w T18 i T21. P4 wymaga osobnego zatwierdzenia. [Backlog](TASKS.md)
- **T07 i T42.** Odbiór wymaga odręcznych zdjęć, dwóch adnotacji i osobnej decyzji budżetowej dla porównania modeli. [Instrukcja zebrania próbek](OCR_CAPTURE.md)

Zmiany PDF są w commicie `074d599` (32 pliki, 2696 dodanych i 39 usuniętych linii). Zmiany LaTeX są w `410df41` (24 pliki, 2293 dodane i 1 usunięta linia, łącznie z notami i dokumentacją).

Archiwum `mathnotes-review-v6.tar.gz` zawiera dokumentację, konfigurację agentów, źródła, manifesty i testy wraz z materiałami syntetycznymi. Dowody historyczne, w tym zrzuty P2, są w katalogu `docs/`.
