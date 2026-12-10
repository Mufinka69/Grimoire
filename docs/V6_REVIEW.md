# Niezależna recenzja v6

Reviewer GPT-6.2 Astra sprawdził zmiany T16, T17, T20, inwentarz PL+EN i projekt granicy zaufania T06a. Koordynator przeprowadził próby wydaniowe i zapisał wyniki. [Próby PDF](PDF_P3_TESTS.md) · [Próby i decyzje LaTeX](V6_REPORT.md)

| Waga | Ustalenie | Wynik po poprawce |
|---|---|---|
| Wysoka · T16 | Deduplikacja uznawała istniejący obiekt o właściwej długości za poprawny. Mogła utrwalić drugi odsyłacz do uszkodzonych danych. | Zweryfikowany plik atomowo zastępuje obiekt przed synchronizacją katalogu i transakcją SQLite. Test z uszkodzeniem jednego bajtu potwierdził naprawę i wspólny obiekt dla obu pozycji. Reviewer potwierdził kolejność zapisu. [Implementacja](../src-tauri/src/pdf.rs) |
| Średnia · T20 | Dwa żądania mogły otrzymać wspólny identyfikator aktywnej próby, a różne dokumenty mogły indeksować równolegle. | Sprawdzenie właściciela, ponowienie i globalny limit są w jednej transakcji. Rust potwierdził odmowę przy innym żądaniu oraz zwolnienie miejsca po anulowaniu. [Implementacja](../src-tauri/src/pdf_index.rs) |
| Średnia · T20 | Przerwanie czekało na zakończenie oczekującej ekstrakcji. Zawieszony worker mógł utrzymywać stan `running`. | Oczekiwanie reaguje na sygnał, zamyka przekazaną sesję oraz anuluje aktywny run. Scenariusz w webview potwierdził zastopowanie oczekiwania i odrzucenie spóźnionej strony. T21 wymaga osobnego workera indeksacji i próby działania czytnika po jej przerwaniu. [Implementacja](../src/platform/pdf/index.ts) |
| Pokrycie · T17 | Sam render nie dowodził dostępności spakowanych zasobów przez CSP. | Wydaniowy webview pobrał CMap z pakietu próbnego przy odciętej sieci. W zwykłej budowie PDF.js i zasoby pozostają zależnością T18. |
| Blokująca · T06a | Projekt instancji wymagał wspólnego limitu dla UID, terminów odczytu i jednoznacznego nadawcy wyniku. | Projekt opisuje limit gniazda, atomową blokadę UID i weryfikację wyniku tylko po stronie nadzorcy. Po ostatniej uwadze dodano odrębną cgroup workera obserwowaną przez nadzorcę z zewnątrz. To wciąż projekt do zatwierdzenia, wdrożenia i prób. [Projekt](LATEX_SUPERVISOR_PROPOSAL.md) |

Reviewer niezależnie porównał 104 sumy plików, rozmiar 5 258 138 B, identyfikator bundla i inwentarz licencji. Wnioski dotyczące praw do źródeł i zgodności na Ubuntu pozostają otwarte. [Profil PL+EN](LATEX_PL_EN.md)
