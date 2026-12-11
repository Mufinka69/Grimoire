# Lokalny prototyp transkrypcji zdjęcia

**Zdjęcie notatki** otwiera widok oryginału i roboczego LaTeX. Import obejmuje PNG i JPEG. Wybrany obraz jest dekodowany lokalnie do podglądu. Można go przepisać ręcznie, poprawić tekst oraz zapisać go przez natywny eksport `.tex`. Widok chroni korektę przy zmianie zdjęcia, wyjściu i zamknięciu. Korekta pozostaje w pamięci do eksportu. [Widok](../src/features/ocr/OcrWorkspace.tsx)

## Kontrakt adaptera

`LocalOcrAdapter.transcribe(source, signal)` przyjmuje deskryptor z SHA‑256, typem, rozmiarami i liczbą bajtów. Zwraca `null` lub LaTeX UTF-8 z rekordem pochodzenia i listą niepewności. Niepewność zawiera opis oraz opcjonalny prostokąt znormalizowany względem obrazu. LaTeX i opisy trafiają do elementów tekstowych. `AbortSignal` chroni przed zastosowaniem przerwanej odpowiedzi. Porównanie skrótu obrazu chroni przed przypisaniem go do innego oryginału. [Kontrakt](../src/platform/contracts/ocr.ts)

Adapter testowy dobiera transkrypcje wyłącznie po skrótach dwóch syntetycznych zdjęć `pl-03` i `pl-04`. `pl-03` ma oznaczenie nieczytelnego miejsca, a `pl-04` zachowuje celowo błędną równość autora. Inne obrazy mogą służyć do ręcznego przepisywania. Dane obrazu pozostają w procesie widoku i nie trafiają do adaptera ani IPC. Jedyna operacja zapisu przyjmuje treść `.tex` po poleceniu użytkownika. [Adapter](../src/platform/memory/ocr.ts) · [Eksport natywny](../src-tauri/src/tex_export.rs)

Import sprawdza typ z nagłówka i stosuje limity 8 MiB, 8192 pikseli na bok i 16 mln pikseli przed dekodowaniem. Podgląd redukuje dłuższy bok do 1440 pikseli, przyjmuje statyczny PNG z potrzebnymi fragmentami strumienia obrazu i zwalnia bitmapę po przerysowaniu. JPEG może korzystać z lokalnych informacji o orientacji. [Walidacja](../src/features/ocr/localImage.ts)

## Próba i droga do wydania

Scenariusz Firefoksa `node tests/ocr/check.mjs` korzysta z tych samych zmiennych `MATHNOTES_TEST_URL` oraz `MATHNOTES_FIREFOX_BIDI` co próby edytora. Sprawdza obraz z pliku i próbkę, odrzucenie niepoprawnego obrazu z zachowaniem tekstu, niepewność, anulowanie, błędną równość autora, ręczne wpisywanie z polskimi znakami i przekazanie poprawionego tekstu do portu eksportu. Licznik wywołań `fetch` w samym prototypie ma wynieść zero. [Scenariusz](../tests/ocr/check.mjs)

Do podłączenia rzeczywistego rozpoznawania potrzebne są odręczne próbki i zatwierdzenie modelu, wyniku jakościowego oraz kosztu. Przyszły adapter musi przyjmować tylko jawnie autoryzowany, lokalnie przygotowany obraz i zachować D08–D12, O02 i O03. Obecne wyniki mierzą funkcje interfejsu i kontraktu deterministycznego. Jakość OCR pozostaje niezweryfikowana. [Instrukcja próbek](OCR_CAPTURE.md) · [Protokół oceny](OCR_EVALUATION.md)
