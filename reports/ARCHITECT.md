# Architektura v7

| Obszar | Implementacja i granice |
|---|---|
| Czytnik PDF | PDF.js pobiera ograniczone zakresy przez własny port. Czytnik i indeksacja mają osobne sesje workera. Pozycja, kotwice i indeks są trwałe w SQLite. Czytnik działa w zwykłej budowie bez składu LaTeX. [Architektura](../docs/ARCHITECTURE.md#czytanie-zaznaczenia-i-ekstrakcja-z-pdf) · [Czytnik](../src/features/pdf/PdfReader.tsx) · [Magazyn](../src-tauri/src/pdf_reader.rs) |
| Skład Arch | Opcjonalny adapter składa zapisaną migawkę z przypiętych lokalnych zasobów. Źródło przechodzi przez stdin. Kontrole cgroup poprzedzają uruchomienie bubblewrap. Weryfikacja sprzątania poprzedza publikację zakresów PDF. [Profil](../docs/LATEX_ARCH_LOCAL.md) · [Adapter](../src-tauri/src/latex/arch.rs) · [Pomocnik](../tools/latex-p1/probe.c) |
| Eksport | GTK wybiera cel. Adapter Linuksa sprawdza jego tożsamość i używa atomowej publikacji. Przy wykrytej zmianie podczas podmiany zachowuje wypartą wersję i zgłasza stan odzyskiwania. [Adapter](../src-tauri/src/tex_export/linux.rs) |
| OCR | Obraz i podgląd są lokalne. Adapter deterministyczny otrzymuje deskryptor obrazu i zwraca próbkę z pochodzeniem. Ręczna korekta przechodzi przez port eksportu. [Kontrakt](../src/platform/contracts/ocr.ts) · [Prototyp](../docs/OCR_LOCAL_PROTOTYPE.md) |

Arch Linux jest środowiskiem deweloperskim. Pozostają źródła i prawa do redystrybucji profilu oraz odbiór izolacji i instalacji na Ubuntu 24.04. Windows wymaga natywnej weryfikacji WebView2, dialogów i zapisu. [Audyt profilu](../docs/LATEX_PL_EN.md) · [Projekt Ubuntu](../docs/LATEX_SUPERVISOR_PROPOSAL.md) · [Przenośność](../docs/WINDOWS_PORTABILITY.md)
