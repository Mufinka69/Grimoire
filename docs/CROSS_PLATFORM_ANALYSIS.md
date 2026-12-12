# Analiza przyszłej architektury wieloplatformowej (P8–P10)

> [!NOTE]
> Niniejszy dokument dotyczy przyszłych etapów **P8–P10** i nie zmienia obecnie zatwierdzonego zakresu implementacji (v8). Nie przesądza wyboru dostawcy hostingu, silnika backendu, protokołu synchronizacji ani modelu uwierzytelniania — prezentuje warianty i ich konsekwencje pod przyszłe decyzje w [docs/DECISIONS.md](DECISIONS.md).

## 1. Cel i zasady niezmienne

Docelowo MathNotes ma działać na **Linux, Windows, Android, iOS oraz w przeglądarce (WWW)**, umożliwiając m.in. sfotografowanie kilku stron zeszytu na telefonie, uporządkowane rozpoznanie OCR do LaTeX, a następnie edycję, kompilację PDF i rozmowę z AI na komputerze lub w przeglądarce.

Obowiązujące zasady nadrzędne:
- **Lokalny tryb pracy bez konta i bez sieci** pozostaje pełnoprawnym trybem domyślnym.
- **Synchronizacja jest opcjonalna.** Aplikacja nigdy nie wymusza przesyłania lokalnych książek, zdjęć ani notatek na serwer; funkcje chmurowe są jawnie oznaczane.
- **Klucze API nie są synchronizowane jako zwykłe dane użytkownika.**
- **Oryginały zdjęć, wyniki OCR i ręczne poprawki** pozostają trwale rozróżnialne na każdym urządzeniu.
- **Kontrola kosztów i zgody AI (D09, O02)** obowiązuje niezależnie od urządzenia.

## 2. Ocena obecnej architektury pod kątem rozszerzeń

| Warstwa obecna | Stan obecny (v8) | Gotowość do rozszerzeń (Linux/Windows/Android/iOS/WWW) | Wymagane dostosowania w P8–P10 |
|---|---|---|---|
| **Frontend React + TypeScript** (`src/`) | Widoki oddzielone od Tauri za portami (`src/platform/contracts/`), adapter pamięciowy dla przeglądarki. | **Wysoka.** CodeMirror, KaTeX, PDF.js i logika widoków działają w przeglądarce i WebView. | Responsywny układ mobilny (dotyk, pojedynczy aktywny panel zamiast 3-kolumnowego desktopu), widoki wielostronicowego OCR i statusów synchronizacji. |
| **Logika domenowa Rust** (`src-tauri/src/`) | Jednolity crate z modułami domenowymi (`library`, `pdf`, `pdf_index`, `pdf_reader`, `ai`). | **Wysoka dla core**, wymaga wydzielenia czystego crate `mathnotes-core` w momencie dodania mobile/backendu/WASM. | Oddzielenie niezależnej logiki domenowej (manifest, budżet, OCR review, walidacja obrazów `png`/`zune-jpeg`, stan synchronizacji) od powłoki desktopowej Tauri/GTK. |
| **Adaptery platformowe Tauri** | Tauri 2 (desktop Linux/Windows), gotowy podział `#[cfg(target_os = ...)]`. | **Średnia–Wysoka.** Tauri 2 wspiera również Android i iOS, ale dialogi GTK, `bubblewrap` i `Secret Service` są specyficzne dla Linux desktop. | Osobne adaptery dla Windows (Credential Manager, WebView2), Android (CameraX, Keystore, SAF) oraz iOS (AVFoundation, Keychain, File Provider) lub natywna warstwa mobilna komunikująca się z `mathnotes-core`. |
| **Aparat mobilny i wielostronicowy OCR** | Pojedynczy przygotowany obraz PNG/JPEG (`Image::prepare_from_untrusted`, `OcrDraft`, `OcrReview`). | **Dobry fundament**, lecz kontrakt operuje na pojedynczym obrazie. | Rozszerzenie kontraktu o `OcrBatch` / `OcrPage` (jawna kolejność stron, powiązanie z niezmiennym `asset_hash` każdej strony, automatyczne kadrowanie/obrót przed zamrożeniem bajtów, podgląd wszystkich przygotowanych kadrów przed ręczną zgodą O02 oraz scalanie bloków do jednego dokumentu LaTeX z zachowaniem odnośników do stron źródłowych). |
| **Lokalna baza SQLite** | SQLite w trybie WAL, jeden writer, stabilne UUID (`note_id`, `rev`, `document_id`, `conversation_id`, `attempt_id`) i SHA-256 dla plików binarnych (`assets`). | **Bardzo dobra baza identyfikatorów.** UUID v4 + content-addressed `assets` (SHA-256) minimalizują kolizje między urządzeniami. | **Nie wolno synchronizować aktywnego pliku SQLite przez kopiowanie pliku** (ryzyko uszkodzenia WAL, utraty transakcji i cichego nadpisania zmian offline). Potrzebny jawny dziennik zmian / operacji (outbox + wektory wersji / HLC) oraz rozdzielenie danych lokalnych urządzenia (np. pozycja kursora, lokalny cache FTS, niezsynchronizowane sesje) od encji synchronizowanych. |
| **Wersjonowanie i konflikty edycji** | Monotoniczna `generation` dla kopii roboczej oraz niezmienne migawki `note_revisions` z `operation_id`. | **Dobra podstawa** (idempotentne `operation_id` i pełne punkty historii chronią przed utratą danych). | Przy synchronizacji wielu urządzeń pojedyncza lokalna liczba `generation` nie wystarczy — potrzebne będzie powiązanie rewizji w graf przyczynowy (`parent_rev`), detekcja rozwidleń (branch/conflict revision) oraz interfejs porównania i scalenia bez cichego nadpisania. |
| **Kontrola kosztów AI** | Lokalna księga `ai_sessions` i `ai_consents` w SQLite per urządzenie. | **Dobra dla pracy lokalnej.** | W trybie wielourządzeniowym z własnymi kluczami (BYOK) budżet lokalny działa per urządzenie; wspólny limit wielourządzeniowy wymagałby opcjonalnego rejestru po stronie backendu P8 lub wyraźnego rozróżnienia limitu lokalnego od limitu konta. |

## 3. Warianty architektoniczne i konsekwencje (do przyszłych decyzji O06)

### A. Synchronizacja danych i model konfliktów (P8)
1. **Wariant S1 — Dziennik niezmiennych rewizji i zdarzeń (Event/Revision Log + DAG `parent_rev`):**
   - *Mechanizm:* Urządzenia wymieniają niezmienne obiekty binarne po SHA-256 (zdjęcia, PDF) oraz podpisane/wersjonowane rekordy rewizji notatek, kotwic i metadanych. Konflikt jednoczesnej edycji offline tworzy dwie nazwane rewizje potomne (bez utraty tekstu) i wyświetla porównanie użytkownikowi.
   - *Zalety:* Spójne z obecnym modelem `note_revisions` i `assets` (SHA-256), przewidywalne dla kodu LaTeX (gdzie automatyczne scalanie znak po znaku często psuje składnię matematyczną), łatwy audyt pochodzenia OCR/AI.
   - *Wady:* Wymaga ręcznego rozstrzygnięcia przy równoczesnej edycji tej samej notatki na dwóch urządzeniach offline.
2. **Wariant S2 — Synchronizacja CRDT (np. Yjs / Automerge) dla treści notatek + obiekty binarne po SHA-256:**
   - *Mechanizm:* Automatyczne bezkonfliktowe scalanie tekstu między urządzeniami i przeglądarką.
   - *Zalety:* Płynna edycja równoczesna bez ekranów konfliktu.
   - *Wady:* Wyższa złożoność przechowywania historii i cytowań po dokładnych offsetach UTF-8 rewizji; automatyczne scalenie wzoru LaTeX może utworzyć niepoprawny składniowo dokument wymagający ręcznej weryfikacji.

### B. Opcjonalny backend API, uwierzytelnianie i prywatność danych (P8)
1. **Wariant B1 — Serwer synchronizacji i obiektów z szyfrowaniem w tranzycie i spoczynku (standardowe konto):**
   - *Zalety:* Umożliwia opcjonalne serwerowe przetwarzanie dokumentów (np. kompilacja LaTeX dla mobile/WWW, wyszukiwanie serwerowe) przy jawnym oznaczaniu przesyłanych danych.
   - *Wady:* Operator serwera ma techniczny dostęp do niezaszyfrowanych end-to-end notatek (wymaga silnej kontroli dostępu, izolacji najemców i jawnej polityki retencji).
2. **Wariant B2 — Synchronizacja szyfrowana end-to-end (E2EE po stronie klienta):**
   - *Zalety:* Maksymalna prywatność notatek, zdjęć i książek użytkownika.
   - *Wady:* Wyklucza przetwarzanie po stronie serwera bez jawnego przekazania pojedynczego zadania (np. składu LaTeX lub OCR) oraz wymaga zaprojektowania odzyskiwania klucza użytkownika.
3. **Uwierzytelnianie i autoryzacja:** Otwarte warianty (OAuth2/OIDC, Passkeys/WebAuthn, sesje tokenowe z rotacją refresh tokenów). Niezależnie od wariantu: każda operacja API wymaga ścisłej autoryzacji zasobów per użytkownik, limitów rozmiaru/szybkości oraz możliwości pełnego eksportu i usunięcia konta.

### C. Przechowywanie sekretów (kluczy API) na platformach
| Platforma | Mechanizm natywny | Ograniczenia i polityka |
|---|---|---|
| **Linux desktop** | Secret Service (D-Bus, szyfrowanie DH) — już zaimplementowany za portem `CredentialStore` (T24). | Wymaga dostępnego, odblokowanego demona Secret Service; brak kluczy w SQLite. |
| **Windows desktop** | Windows Credential Manager (`CredWriteW`/`CredReadW` lub DPAPI w profilu użytkownika). | Wymaga natywnych testów P7 (T24 Windows). |
| **Android** | Android Keystore + EncryptedSharedPreferences / zaszyfrowany blob sprzętowo chroniony. | Klucz nie opuszcza urządzenia; brak kopii w chmurze (`allowBackup=false` dla sekretów). |
| **iOS** | iOS Keychain z klasą dostępności `kSecAttrAccessibleWhenUnlockedThisDeviceOnly`. | Flaga `ThisDeviceOnly` gwarantuje brak automatycznej synchronizacji przez iCloud Keychain. |
| **WWW (przeglądarka)** | Brak bezpiecznego, trwałego magazynu kluczy API równoważnego systemowemu keychainowi. | Warianty do decyzji w P9: (1) klucz wyłącznie w pamięci sesji przeglądarki (utracony po odświeżeniu/zamknięciu) albo (2) opcjonalne proxy/sejf w backendzie P8 z odrębnym audytem bezpieczeństwa i jawną zgodą użytkownika. **Zakaz przechowywania kluczy API w `localStorage` i w synchronizowanej bazie notatek.** |

### D. Kompilacja LaTeX na urządzeniach mobilnych i w przeglądarce (P9–P10)
1. **Wariant L1 — Podgląd lokalny KaTeX offline + pełny skład delegowany do izolowanej usługi backendu (P8):**
   - *Zalety:* Niski rozmiar aplikacji mobilnej/WWW, brak konieczności dystrybucji setek MB bundla TeX na telefonie, ten sam izolowany profil kompilatora po stronie serwera (w kontenerze/piaskownicy bez sieci).
   - *Wady:* Pełny skład PDF na telefonie/WWW wymaga sieci i jawnego przesłania źródła `.tex` na serwer; edycja i podgląd KaTeX nadal działają offline.
2. **Wariant L2 — Lokalny skład w przeglądarce / na mobile przez WebAssembly (np. silnik TeX w WASM z leniwie pobieranym pakietem zasobów):**
   - *Zalety:* Pełny skład offline bez przesyłania treści `.tex` na serwer.
   - *Wady:* Duży rozmiar paczki zasobów (kilkadziesiąt–kilkaset MB pamięci RAM/cache), ograniczenia pamięciowe WebView na iOS/Android i długi czas kompilacji na urządzeniach mobilnych.
3. **Wariant hybrydowy (rekomendowany do rozważenia w O06):** Zawsze lokalny szybki podgląd KaTeX offline na wszystkich platformach; pełny skład offline natywnie na desktopie (Linux/Windows), a na mobile i WWW wybór między opcjonalną izolowaną usługą składu (za jawną zgodą) lub lokalnym bundlem WASM w późniejszym etapie.
