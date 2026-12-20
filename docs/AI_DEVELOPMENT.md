# AI-assisted development

This document records model provenance from repository evidence. Names identify the reported development or inference model. A tool name, a catalog entry or a configured default alone cannot establish that a specific model executed a task.

Historical attribution distinguishes the owner's confirmation, the model and effort selected in an agent invocation or configuration, and an identifier independently reported by the runtime. The first two are recorded with their respective evidence even when the third is unavailable. The exact coordinating runtime model for v10.4.1 is unavailable in the recorded session.

## Implementation models

| Model | Environment and stage | Work | Limitations and verification |
|---|---|---|---|
| GPT-6.2 Sol | Codex, P1 (9 December 2026) | Frontend, backend and AI-engineer roles for the initial local foundation, application ports, prototype OCR and storage. | Verified by an independent GPT-6.2 Astra reviewer who repeated Rust, browser and local typesetting tests. [P1 review](P1_REVIEW.md) |
| Gemini 4 Neon | Gemini/AGY development sessions, v10.1–v10.3.2 where explicitly recorded | Local OCR fixes and benchmark development, WebKitGTK diagnostics, v10.3.1 library ergonomics and v10.3.2 streamlined header and unsaved OCR protection. | The corresponding reviewer reports explicitly describe self-review. Evidence includes local Rust, Firefox, WebKitGTK and synthetic evaluation runs. [Review history](../reports/REVIEWER.md) · [Test history](../reports/TEST_RESULTS.md) |
| GPT-6.2 Sol (`xhigh`) | Codex, v10.4 | Cloud OCR IPC integration, UI, budget and credential wiring, structured responses, benchmark import and documentation. | The owner explicitly confirmed the implementation model and reasoning effort when commissioning v10.4.1. This is owner-reported provenance. The v10.4 session did not expose an independent runtime model identifier. Tested with local mocks and native/browser regressions. An independent reviewer was separately selected as GPT-6.3 Astra (`high`). [v10.4 review](../reports/REVIEWER.md) |

## Architecture models

The P0 project record describes three specialist analyses and an architecture synthesis covering frontend portability, mathematics and AI, security and performance. It does not consistently identify the executing model for every architecture analysis. Specific architecture work by GPT-6.2 Sol or GPT-6.2 Astra beyond the documented implementation and review roles is therefore unverified. Gemini 4 Neon authored architecture/report changes accompanying the v10.1–v10.3.2 implementation sessions as recorded in their review handoffs. The v10.4 design uses the existing Rust provider registry and ledger and was assessed by a separate reviewer.

[Architecture history](ARCHITECTURE.md) · [Progress](PROGRESS.md) · [Architecture reports](../reports/ARCHITECT.md)

## Review models

| Model | Environment and stage | Review scope | Verification and limitations |
|---|---|---|---|
| GPT-6.2 Astra | Codex reviewer, P1/P2, v6/v7 and T06 | Requirements, data durability, editor conflict handling, PDF, compiler isolation and release tests. | Independent review reports and repeated tests. [P1](P1_REVIEW.md) · [P2](P2_REVIEW.md) · [v6](V6_REVIEW.md) · [v7](V7_REVIEW.md) · [T06](T06_REVIEW.md) |
| GPT-6.3 Astra | Codex reviewer, v10.3 and v10.4 (high) | v10.3 SQLite/IPC/tree regressions, v10.4 manifest, cloud dispatch, budget, cancellation, credentials and image privacy. | Separate agent from implementer. The model was selected from the available catalog; the runtime identifier was unavailable in the v10.4 review result. Findings are recorded with fixes and tests. External ChatGPT review and owner acceptance remain open. [Reviewer report](../reports/REVIEWER.md) |
| GPT-6.3 Astra (`xhigh`) | Codex independent reviewer, v10.4.1 | Reviewed base commit `93d0467`, official API documentation, native consent, usage settlement, privacy, OCR drafting and benchmark integrity. Reproduced defects with synthetic local tests and reviewed selected corrections. | Model and effort explicitly selected through the current agent catalog. The runtime result did not report an independent executing-model identifier. The reviewer delivered findings and interim verification before reaching a usage limit. Final-candidate review by ChatGPT remains pending. [Reviewer report](../reports/REVIEWER.md) |
| Gemini 4 Neon | Gemini/AGY, v10.1, v10.2, v10.3.1 and v10.3.2 | Review of its own implementation, diagnostics and regression. | Self-review as explicitly recorded in reports. The owner and external reviewer provide separate acceptance. [Reviewer history](../reports/REVIEWER.md) |

## Models used inside MathNotes

| Model | Runtime and stage | Role | Results and limitations |
|---|---|---|---|
| Qwen3-VL 8B Thinking (`qwen3-vl:8b`) | Local Ollama, v10–v10.1, pinned model digest | Handwritten math OCR | Real inference on synthetic controls. Extended reasoning could exhaust output limits. [Evaluation](OCR_EVALUATION.md#aktualizacja-v10-13-grudnia-2026-r--pierwsze-rzeczywiste-lokalne-ocr-na-qwen3-vl8b-izolacja-sieciowa-bwrap---unshare-net) |
| Qwen3-VL 8B Instruct (`qwen3-vl:8b-instruct`) | Isolated local Ollama, v10.1–v10.2 | Structured OCR, preprocessing and accuracy experiments | Compared against Thinking on six controls, then more complex synthetic and real handwritten pages. Owner determined real-note quality insufficient. [Tests and evaluation](../reports/TEST_RESULTS.md) · [Evaluation protocol](OCR_EVALUATION.md) |

The deterministic provider is a fixture engine with predefined responses, not a learned model.

## Catalogued or unverified models

The v10.4 cloud catalog includes documented OpenAI GPT-6.2 Sol, GPT-6.1 Terra, GPT-6 Luna and GPT-6.3 Astra, Anthropic Claude Sonnet 5.5 and Opus 5.5, and Gemini 4 Neon and 3.5 Flash-Lite. These are native application integration targets with mock API coverage. No live cloud inference or OCR quality result is claimed for any of them. Other existing candidates (Haiku 5.5, Gemini 4 Hydrogen and Gemini 3.8 Flash, Qwen2.5-VL and Llama 3.2 Vision) remain candidates or require local discovery. Their presence does not establish actual OCR execution. [Cloud provider documentation](CLOUD_OCR.md)

The repository has handoff conventions for Codex, Claude, Gemini and AGY. Where an exact model or contribution cannot be reconstructed, it remains unverified. Model defaults in AGENTS.md describe selection policy, not historical execution.

## Owner and verification

The owner sets the mathematical workflows, acceptance criteria, platform priorities, privacy boundaries and budgets. The owner reviews the running application, identifies UX defects, assesses real OCR quality and decides when a review branch may enter master. Agents implement within that scope, test on synthetic data, document limitations and preserve reproducible evidence in Git. Reviewers assess changes independently where documented. No external API spending or private-note transfer is authorized merely by using an AI to develop the application.
