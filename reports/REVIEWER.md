# Raport przeglądu bezpieczeństwa i poprawek · v10 (UTF-8, SHA-256, `CostKind`, izolacja i lokalny OCR `qwen3-vl:8b`)

## Status poprawek wskazanych przy warunkowym odbiorze v9.2 (13 grudnia 2026 r.)

| Ustalenie (v10 sekcja 2) | Status | Rozwiązanie i lokalizacja | Dowód testowy |
|---|---|---|---|
| Ryzyko paniki przy indeksowaniu nieprawidłowych granic UTF-8 w `is_remote_or_cloud_model`. | **Naprawione** | W [ollama.rs](../src-tauri/src/ai/ollama.rs) zastąpiono `trimmed[..5]` bezpiecznym `trimmed.split_once(char::is_whitespace)` + `directive.eq_ignore_ascii_case("FROM")`, działającym na dowolnym UTF-8 bez indeksowania bajtów. | `r12_ollama_pre_inference_verification_blocks_remote_swap_digest_change_and_oversized_metadata` (wielobajtowy `modelfile` `"ąb🔥\nżółć\nFROM\t..."` bez paniki + wykrycie zdalnego `FROM\thttps://...`). |
| Weryfikacja pełnego 64-znakowego digestu SHA-256 modeli Ollama. | **Naprawione** | W [ollama.rs](../src-tauri/src/ai/ollama.rs) `valid_digest` wymaga dokładnie `hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())` (po opcjonalnym `sha256:`), odrzucając skrócone i za długie skróty. | `r12_ollama_pre_inference_verification_blocks_remote_swap_digest_change_and_oversized_metadata` (16-znakowe i 65-znakowe digesty odrzucone) + live discovery `qwen3-vl:8b` (`9cf69da2b16d...`, dokładnie 64 znaki hex). |
| Rozróżnienie potwierdzonych rzeczywistych kosztów od konserwatywnie rozliczanych rezerwacji. | **Naprawione** | Migracja v8 [0008_ai_cost_kind.sql](../src-tauri/migrations/0008_ai_cost_kind.sql) + `CostKind::{Confirmed, Conservative}` w [chat.rs](../src-tauri/src/ai/chat.rs) i [ai/mod.rs](../src-tauri/src/ai/mod.rs): potwierdzone rozliczenia z autorytatywnym `Usage` (oraz anulowanie przed startem = `0`) trafiają do `confirmed_spent`, a zatrzymane konserwatywnie rezerwacje (błąd, anulowanie po starcie, panika, restart) trafiają do `conservative_spent`, z zachowaniem `actual_spent = confirmed_spent + conservative_spent` dla twardej kontroli limitu budżetu R10/R11. | `v10_distinguishes_confirmed_costs_from_conservatively_retained_reservations` + `actual_spend_migration_upgrades_v6_and_preserves_open_and_settled_ledger`. |

## Przegląd własny izolacji Ollama i rzeczywistych prób OCR v10 (13 grudnia 2026 r.)

> [!IMPORTANT]
> **Brak niezależnej recenzji cross-model w tej sesji:** Cała implementacja, diagnostyka i audyt `v10` zostały wykonane na jednym modelu (**Gemini 4 Neon**) bez niezależnego modelu recenzującego innego dostawcy. Poniższe ustalenia stanowią **samodzielny przegląd autora (self-review)** i **nie zastępują zewnętrznej recenzji** — dalsza implementacja zostaje zatrzymana, a `review/v10` przekazana do zewnętrznej recenzji.

### Zweryfikowane gwarancje bezpieczeństwa v10
- **Faktyczna izolacja sieciowa i RO wag (`bwrap --unshare-net`):** [run-ollama-isolated.sh](../tools/ocr/run-ollama-isolated.sh) bez uprawnień roota izoluje `ollama serve` w przestrzeni sieciowej bez routingu zewnętrznego (`ENETUNREACH` dla IPv4/IPv6), montuje `~/.ollama/models` tylko do odczytu (`EROFS`), ustawia `OLLAMA_NO_CLOUD=1` i mostkuje wyłącznie `127.0.0.1` przez prywatny Unix socket `0600`.
- **Brak regresji R01–R13:** wszystkie zabezpieczenia (walidacja PNG/JPEG, `ActiveGuard`, Secret Service oba etapy `rc=0`, `Event::Started` przed `.send()`, `ImageBilling`, `DEFAULT_TOTAL_TIMEOUT` + `.no_proxy()` + `reqwest::retry::never()`, limity SSE/OCR, trwała księga R10/R11, live digest R12, bezwarunkowe przygotowanie PNG/JPEG R13) zachowane i zweryfikowane testami regresji.
- **Konserwatywna obsługa `status=limited` na żywym modelu:** na próbce `pl-03`, gdy `qwen3-vl:8b` wyczerpał `6144` tokenów na `thinking`, adapter nie opublikował niekompletnego `OcrDraft` (`status=limited`, `latex=None`).

### Ograniczenia ujawnione w rzeczywistej próbie `qwen3-vl:8b`
1. **Charakterystyka modelu `qwen3-vl:8b` w Ollama 0.40 (`-thinking`):** pobrany tag to wariant thinking (`dhiltgen/qwen3-vl:8b-thinking-q4_K_M-llamacpp`), który nie daje się przełączyć na tryb non-thinking przez `"think": false`. Daje to długi czas odpowiedzi (`37–68 s` na prostą stronę, a na `pl-03` z nieczytelnym znakiem przekroczenie `6144` tokenów i `status=limited`). W kolejnym etapie (po zgodzie właściciela) warto rozważyć porównanie z lokalnym modelem non-thinking/instruct (np. `qwen2.5vl:7b`) lub krótszym limitem dla `bounds`.
2. **Drobne błędy polskich końcówek/diakrytyków** na 2 z 3 ukończonych próbek (`podkreślę`→`podkreśl`, `Zapiszę`→`Zapisz`, `błędną`→`błędna`) przy **100% wierności wzorów** i **0 samowolnych poprawek** celowo błędnej matematyki w `pl-04`.
3. **Syntetyczne próbki ≠ pełny odbiór T07/T42:** jakość na rzeczywistym piśmie odręcznym pozostaje niezweryfikowana.

---

## Historia wcześniejszych recenzji (v9.2 / v9.1 / v8.1 / v7)
- **v9.2 (`d39c3d8`):** warunkowo zatwierdzone do lokalnych prób OCR na nieprywatnych danych; 3 uwagi (UTF-8, 64-hex SHA-256, `CostKind`) zamknięte teraz w v10.
- **v7 (niezależna recenzja GPT-6.2 Astra):** [docs/V7_REVIEW.md](../docs/V7_REVIEW.md).
