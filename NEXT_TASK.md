# MathNotes · v10.4 · przekazanie do recenzji ChatGPT

**19 grudnia 2026.** Gałąź `review/v10.4` utworzona na podstawie `review/v10.3.2` (`a3fef58`). Właściciel zlecił Cloud OCR i dokumentację portfolio wraz z planem przyszłych silników ink/annotation. Budżet zewnętrznych API w sesji implementacyjnej = **0 USD**, bez przesyłania prywatnych zdjęć i bez pobierania modeli.

## Materiał do recenzji

- [Porównanie zmian](https://github.com/Mufinka69/MathNotes/compare/review/v10.3.2...review/v10.4).
- [README](README.md) · [Cloud OCR, źródła, konfiguracja i benchmark](docs/CLOUD_OCR.md) · [AI-assisted development](docs/AI_DEVELOPMENT.md).
- [Architektura](reports/ARCHITECT.md) · [Przegląd wewnętrzny](reports/REVIEWER.md) · [Wyniki wykonanych prób](reports/TEST_RESULTS.md) · [Roadmapa](docs/ROADMAP.md).
- [Zrzuty z bieżącego natywnego wydania](reports/v10.4/) (dane syntetyczne, bez kluczy i bez płatnych wywołań).
- Pełny SHA końcowy można zweryfikować przez `git rev-parse HEAD` oraz `git ls-remote origin refs/heads/review/v10.4`. Przed scaleniem porównać obydwa.

## Zakres

Natychmiastowo dostępne w trybie lokalnym pozostają notatki i biblioteka, edycja, PDF, eksport i eksperymentalny Ollama. Chmurowa ścieżka używa istniejącego ProviderRegistry, zgód, budżetu, historii i magazynu sekretów. Nowy port OCR dopuszcza wyłącznie kanoniczny PNG odpowiadający podglądowi. Budżet uruchomienia jest domyślnie zerowy. Rezerwację i koszt ostatniego żądania wyświetla UI. Klucz konfiguruje się w polu OCR, a zapis wykonuje Rust w systemowym store. Płatna próba wymaga oddzielnej zgody i odpowiednio skonfigurowanego konta API.

Benchmark importuje lokalne próby po SHA-256 z zachowaniem frozen split i właścicielskich referencji. Nie wykonano pomiaru jakości chmury. Roadmapa i wymagania obejmują v10.6 Digital Ink Engine oraz v10.7 Document Annotation Engine bez ich implementacji.

## Blokady i warunki kolejnej pracy

- Niezależna zewnętrzna recenzja ChatGPT i akceptacja właściciela pozostają otwarte. **Nie scalać do master, nie rozpoczynać v10.5.**
- Rzeczywiste integracyjne próby providerów, rachunki i jakość na rzeczywistych odręcznych notatkach wymagają osobnej zgody właściciela na dane, budżet i protokół.
- Przed wydaniem sprawdzić aktualność cenników (w tym zapowiedziane zmiany Gemini 4 w styczniu 2027), dostępność modeli na koncie, limity operatorów i politykę retencji.
- Odbiór wydaniowy LaTeX oraz środowiska Ubuntu/Windows pozostają osobne. Szczegóły niewykonanych i wykonanych prób w raporcie TEST_RESULTS.
