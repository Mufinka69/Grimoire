# Raport przeglądu bezpieczeństwa i poprawek · v9.2 (R10–R13, końcowy audyt 4 dostawców, lokalny OCR Ollama)

## Status ustaleń recenzenta zewnętrznego v9.1 (`R10–R13` · 12 grudnia 2026 r.)

Zewnętrzny recenzent warunkowo zaakceptował `R05–R09` i wyniki Secret Service z `v9.1` (`fd4937f8d56b147990f903d83c0e8a3ce464394a`) oraz wskazał cztery ustalenia `R10–R13`. Wszystkie cztery zostały naprawione i zweryfikowane testami regresji:

| ID | Ustalenie | Status | Przyczyna / rozwiązanie i lokalizacja | Dowód testowy |
|---|---|---|---|---|
| **R10** | `apply_gate_settlement` mogło podnieść `grant.debited` powyżej `grant.scope.total_microusd`, co groziło niedomiarem `u64` (paniką) przy odejmowaniu w `authorize` oraz dopuszczeniem kolejnych prób. | **Naprawione** | W [chat.rs](../src-tauri/src/ai/chat.rs) zastąpiono pole `debited` parą `(actual_spent, open_reserved)` oraz bezpieczną metodą `can_admit(debit, is_remote)` bez niekontrolowanego odejmowania `u64`. Przekroczenie budżetu rozmowy bezwarunkowo odmawia kolejnych płatnych prób nawet przy wolnym budżecie sesji. | `r10_conversation_overrun_no_panic_and_r11_concurrent_refund_never_resurrects_budget`. |
| **R11** | `charge_overrun` ucinało `debited` do `budget`/`total`, przez co późniejszy zwrot z innej równoległej próby mógł sztucznie przywrócić budżet mimo faktycznego przekroczenia limitu. | **Naprawione** | Migracja v7 [0007_ai_actual_spend.sql](../src-tauri/migrations/0007_ai_actual_spend.sql) rozdziela limit autoryzacji od nieograniczonego `actual_spent` i bieżących `open_reserved` (w `ai_sessions` i `ai_consents`) oraz `actual_cost` w `ai_attempts`. `settle_ledger` w [chat.rs](../src-tauri/src/ai/chat.rs) i `recover_after_restart` w [ai/mod.rs](../src-tauri/src/ai/mod.rs) zachowują pełną księgę rzeczywistych wydatków w SQLite i w pamięci — także po restarcie i równoległych zwrotach. | `r10_conversation_overrun_no_panic_and_r11_concurrent_refund_never_resurrects_budget` + `actual_spend_migration_upgrades_v6_and_preserves_open_and_settled_ledger`. |
| **R12** | Poleganie wyłącznie na nazwie modelu lub jednorazowym `/api/tags` w Ollama, brak limitów rozmiaru `/api/tags` i `/api/show`, brak wiązania manifestu z digestem i brak technicznej propozycji izolacji sieciowej procesu Ollama. | **Naprawione** | W [ollama.rs](../src-tauri/src/ai/ollama.rs) statyczne modele katalogu nie mają digestu (`model_version: None`, `live_enabled: false`) i nie mogą wykonać inferencji; `Manifest` i `OcrManifest` ([context.rs](../src-tauri/src/ai/context.rs)) wpinają `model_version` (digest) przed SHA-256; odpowiedzi `/api/tags` (≤ 1 MiB) i `/api/show` (≤ 512 KiB) są ograniczone przez `read_bounded_body` ([http_stream.rs](../src-tauri/src/ai/http_stream.rs)); bezpośrednio przed `POST /api/chat` adapter wykonuje `verify_local_model_live` i odrzuca podmianę digestu, `remote_host`/`remote_model`/zdalne `FROM` w `modelfile` oraz błędy odczytu. Techniczną propozycję izolacji sieciowej procesu Ollama (systemd `IPAddressDeny=any` / `unshare --net`) zapisano w [OCR_EVALUATION.md](../docs/OCR_EVALUATION.md). | `r12_ollama_pre_inference_verification_blocks_remote_swap_digest_change_and_oversized_metadata` + `local_ollama_ocr_end_to_end_pipeline_manifest_approval_draft_edit_and_tex_export`. |
| **R13** | Ścieżka w `OcrWorkspace.tsx` pomijała natywne przygotowanie nieprzekształconego PNG (pozostawiając potencjalne metadane `tEXt`/`eXIf`). | **Naprawione** | W [OcrWorkspace.tsx](../src/features/ocr/OcrWorkspace.tsx) usunięto pominięcie PNG — w trybie desktopowym każdy PNG i JPEG przechodzi bezwarunkowo przez natywny Rust `ai_ocr_prepare` (a w trybie przeglądarkowym [localImage.ts](../src/features/ocr/localImage.ts) re-enkoduje każdy JPEG i każdy PNG zawierający chunki pomocnicze). Oryginał (`originalSource`) pozostaje oddzielny od oczyszczonego kadru (`source`), z którym wiązana jest zgoda. | `r13_untransformed_png_with_text_metadata_is_stripped_and_reencoded` + natywna sonda WebKitGTK [probe.js](../tests/desktop/probe.js) z PNG niosącym chunk `tEXt`. |

## Końcowy audyt własny 4 adapterów i lokalnego przepływu OCR Ollama (12 grudnia 2026 r.)

> [!IMPORTANT]
> **Brak niezależnej recenzji cross-model w tej sesji:** Cała implementacja i audyt `v9.2` zostały wykonane na jednym modelu (**Gemini 4 Neon**) bez niezależnego modelu recenzującego innego dostawcy. Poniższe ustalenia stanowią **samodzielny przegląd autora (self-review)** i **nie zastępują niezależnej recenzji zewnętrznej** — dalsza implementacja zostaje zatrzymana, a `review/v9` przekazana do zewnętrznej recenzji.

### Ustalenie wychwycone i naprawione podczas audytu własnego v9.2
- **Jawne wyłączenie ponowień HTTP w `reqwest 0.13`:** mimo braku ręcznych pętli retry w adapterach, `reqwest 0.13` domyślnie dopuszcza ograniczone ponowienia transportowe (m.in. HTTP/2 `REFUSED_STREAM`). W [http_stream.rs](../src-tauri/src/ai/http_stream.rs) dodano jawne `.retry(reqwest::retry::never())` do wspólnego `Client::builder()`, obejmując wszystkich czterech dostawców (`OpenAI`, `Anthropic`, `Gemini`, `Ollama`).

### Podsumowanie weryfikacji 4 adapterów (OpenAI, Anthropic, Gemini, Ollama)
- Pełna macierz audytu (autoryzacja i rotacja kluczy, anulowanie i budżet, `reqwest::retry::never()`, limity zasobów/odpowiedzi, publiczne ID, cenniki, strumieniowanie/OCR i oznaczenie orientacyjności wyceny): [docs/OCR_EVALUATION.md](../docs/OCR_EVALUATION.md#5-wynik-końcowego-przeglądu-4-adapterów-openai-anthropic-gemini-ollama--v92).
- Powtórzono oba etapy rzeczywistego testu Secret Service (`bash tools/secrets/run-private-keyring-test.sh` → kod wyjścia `0`), potwierdzając brak regresji T24.

### Pozostałe ograniczenia i blokady otwarte
1. **Zewnętrzna recenzja `review/v9` (`v9.2`):** wymagana przed scaleniem do `master` lub dopuszczeniem rzeczywistych wywołań.
2. **Izolacja sieciowa procesu Ollama dla prywatnych notatek (R12):** adapter po stronie MathNotes weryfikuje loopback, digest i `/api/show`, ale przed przetwarzaniem **prywatnych** notatek konieczne jest uruchomienie procesu `ollama serve` w izolacji sieciowej OS (systemd `IPAddressDeny=any` lub `unshare --net`) według instrukcji w [OCR_EVALUATION.md](../docs/OCR_EVALUATION.md).
3. **Brak pobranych lokalnych modeli i niezmierzona jakość OCR (`T07`/`T42`/`O03`):** katalog `~/.ollama/models/manifests` jest pusty (0 modeli); budżet API pozostaje 0 USD; jakość modeli chmurowych i lokalnych na odręcznych notatkach pozostaje **niezweryfikowana**.
4. **Otwarte blokady wydaniowe sprzed v8:** izolacja i odbiór Ubuntu 24.04 (`T06a`), redystrybucja bundla LaTeX (`T06b`), natywne próby Windows.

---

## Historia wcześniejszych recenzji (v9.1 / v8.1 / v7)
- **v9.1 (`fd4937f`):** R05–R09 i testy Secret Service warunkowo zaakceptowane przez zewnętrznego recenzenta; wskazane R10–R13 zamknięte teraz w v9.2.
- **v8.1 (`e82b4f3`):** R01–R03 warunkowo zatwierdzone.
- **v7 (niezależna recenzja GPT-6.2 Astra):** [docs/V7_REVIEW.md](../docs/V7_REVIEW.md).
