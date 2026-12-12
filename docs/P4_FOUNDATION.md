# Fundament P4 · v8

Wersja v8 udostępnia natywne przypadki użycia Rust. Rozmowa działa z adapterem deterministycznym. Integracja rzeczywistych dostawców, ustawień kluczy i panelu rozmowy ma odrębne zadania. W próbach budżet zewnętrzny wynosi zero.

| Zadanie | Zakres fundamentu |
|---|---|
| T22 | Wspólny port katalogu modeli, estymacji, zdarzeń tekstu i zużycia oraz zakończenia. Rozdziela instrukcję od pytań, historii i materiału. Adapter deterministyczny raportuje odmowę, limit, awarię po częściowej odpowiedzi i anulowanie. [Port](../src-tauri/src/ai/provider.rs) |
| T23 | Jawny wybór rewizji notatki oraz strony i wersji ekstrakcji PDF. Zakresy są półotwartymi offsetami bajtów UTF‑8. Rust odczytuje dokładne fragmenty, zapisuje ich skróty i omija wcześniejsze tury, gdy pełne pochodzenie wykracza poza bieżący wybór. Manifest przechowuje odbiorcę, model, wersję instrukcji, dokładne dane, oszacowanie i pominięcia. [Selektor](../src-tauri/src/ai/context.rs) |
| T24 | Natywny port statusu, zapisu, wymiany i usuwania klucza. Linux korzysta z Secret Service. Rotacja tworzy nową rewizję poświadczenia razem z kluczem w systemowym magazynie. Warstwa transportu będzie musiała użyć dokładnie zatwierdzonej rewizji. [Port sekretów](../src-tauri/src/ai/secrets.rs) |
| T25 i T40 | Jednorazowe zezwolenie obejmuje skrót konkretnego manifestu. Zgoda rozmowy wiąże odbiorcę, model, zakresy, limit próby i sumę rezerwacji. Zapis próby, zużycie zezwolenia i rezerwacja mają wspólną bramkę z cofnięciem. Status, częściowe delty i raportowane użycie są trwałe. Restart oznacza przerwaną próbę i wymaga świeżej zgody. [Bramka i zapis](../src-tauri/src/ai/chat.rs) · [Migracja v5](../src-tauri/migrations/0005_ai_attempts.sql) |
| OCR | Port przyjmuje przygotowane bajty PNG/JPEG, typ i rozmiary. Skrót dokładnych bajtów wiąże autoryzowane wejście z pochodzeniem odpowiedzi. Wynik zawiera oddzielne bloki tekstu i matematyki oraz obszary niepewności. Produkcyjne przygotowanie zdjęcia obejmie ograniczone dekodowanie, kadr i ograniczenie metadanych. [Kontrakt OCR](../src-tauri/src/ai/ocr.rs) |

Rezerwacja działa w mikroUSD i jest konserwatywnie odliczana do końca sesji. Raportowane jednostki użycia są osobnym zapisem. Rozliczenie według cennika faktycznego dostawcy będzie częścią integracji. Bramka v8 przyjmuje wyłącznie adapter deterministyczny. Sekrety i obraz nie trafiają do tabel prób rozmowy. UI w następnym etapie ma operować przez ograniczone komendy, z Rust jako właścicielem identyfikatorów manifestu, zezwolenia i użycia.

## Następny etap

1. T36/T37 przygotują wersjonowany wybór FTS5 i ocenę jakości na syntetycznym korpusie. T26 po tych zadaniach podłączy panel z dokładnym podglądem danych, ustawieniami odbiorcy, zgodą i strumieniem. Domyślna będzie zgoda ręczna.
2. T27/T28 podłączą OpenAI i Anthropic osobno przez wspólny port. Testy klienta użyją kontrolowanych odpowiedzi. Przed dopuszczeniem wysyłki trzeba powiązać zezwolenie z rzeczywistym odbiorcą oraz rewizją klucza, zablokować próbę przy niedostępnym magazynie i potwierdzić kontrolę anulowania przed żądaniem HTTP.
3. Gemini i modele lokalne zachowują ten sam port. Włączenie całego OCR, P5 lub wydania Windows pozostaje osobnym zakresem. [Zadania](TASKS.md) · [Założenia architektoniczne](ARCHITECTURE.md#kontrakt-dostawcy-ai)
