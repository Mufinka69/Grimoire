# MathNotes

**An offline-first mathematical workspace for studying, teaching and writing mathematics.**

MathNotes brings mathematical notes, LaTeX editing, PDF reading and handwriting transcription into one desktop workspace. It is an ongoing engineering project with a local data model, explicit AI consent and reproducible evaluation.

![Library and LaTeX editor on the Arch Linux desktop](reports/v10.4/library-editor.png)

## Motivation

Mathematics involves moving between handwritten calculations, textbooks, reference material and formal typesetting. MathNotes aims to reduce that friction while preserving the original mathematical notation and the user's control over their work. OCR creates an editable draft for human review, including the author's mistakes and uncertain symbols.

## Current features

- Library tree with folders, search, favourites, recently opened items, drag-and-drop and reversible trash.
- UTF-8 LaTeX notes with CodeMirror, KaTeX preview, durable autosave, conflict handling and revision history.
- PDF reading, per-document positions and zoom, text selections, local indexing and page search.
- Standalone `.tex` export, plus a gated local Tectonic compilation profile on Arch.
- Single-image OCR workspace with PNG, JPEG and static WebP import, crop, rotation, side-by-side review, uncertainties and export.
- Experimental isolated Ollama OCR and consent-gated OpenAI, Anthropic and Google Gemini adapters. v10.4.1 adds native confirmation and strengthens budget settlement and crop privacy. The cloud path has reproducible mock API coverage and awaits live evaluation and acceptance.

![PDF reading with local indexing](reports/v10.4/pdf-reader.png)

## Technology stack

| Layer | Technologies |
|---|---|
| Desktop | Tauri 2, Rust, native WebKitGTK on Linux |
| UI | React 19, TypeScript, Vite, CodeMirror 6, KaTeX, PDF.js |
| Storage | SQLite, WAL, FTS5, versioned schema and SHA-256-addressed file objects |
| AI | Rust provider registry, HTTPS/SSE, system Secret Service, isolated Ollama bridge |
| Evaluation | Rust test harness, Firefox WebDriver BiDi, Python, synthetic corpora, AT-SPI |
| Typesetting | Tectonic, local resources and operating-system isolation |

## Architecture overview

The React views use application ports. Native Rust owns persistent storage, system permissions, long-running work, credentials and provider communication.

```mermaid
flowchart LR
    UI["React workspace"] --> Ports["TypeScript application ports"]
    Ports --> Desktop["Tauri adapter / restricted IPC"]
    Ports --> Memory["In-memory browser test adapter"]
    Desktop --> Rust["Rust application services"]
    Rust --> DB[("SQLite + local assets")]
    Rust --> PDF["PDF jobs and library"]
    Rust --> Latex["Isolated LaTeX compiler"]
    Rust --> AI["AI manifests, consent and budget"]
    AI --> Registry["ProviderRegistry"]
    AI --> Secrets["System secret store"]
```

[Architecture](docs/ARCHITECTURE.md) · [Requirements](docs/REQUIREMENTS.md) · [Decision record](docs/DECISIONS.md)

## AI integrations

![Cloud OCR configuration and explicit consent in an offline test with a zero API budget](reports/v10.4/cloud-ocr-zero-budget.png)

The current OCR route sends one prepared image and a fixed mathematical transcription instruction. Model selection comes from the native registry. Each approved operation binds its exact image digest, provider, model, request version, output limit and price snapshot. On Linux, cloud dispatch also requires explicit acceptance in a native GTK dialog showing the sealed crop and the recipient/cost details. A shared validation layer checks structured output and uncertainty coordinates, preserving the returned block order in an editable draft.

```mermaid
flowchart TD
    Import["Import / rotate / crop"] --> Sanitize["Decode, flatten alpha, strip metadata"]
    Sanitize --> Preview["Preview + SHA-256"]
    Preview --> Manifest["Immutable manifest + cost estimate"]
    Manifest --> Consent{"Explicit approval?"}
    Consent -->|Approved| Native["Native confirmation of sealed image (cloud)"]
    Native -->|Accepted| Gate["Credential revision + budget reservation"]
    Native -->|Declined| Stop
    Consent -->|Declined| Stop["No dispatch"]
    Gate --> Provider["Selected provider"]
    Provider --> Validate["Bounded structured response validation"]
    Validate --> Record["Persist raw result, usage and settlement"]
    Record --> Review["Human review and normalization"]
    Review --> Export["Export editable LaTeX"]
```

```mermaid
flowchart TB
    Registry["ProviderRegistry / ModelSpec"] --> OpenAI["OpenAI Responses API"]
    Registry --> Anthropic["Anthropic Messages API"]
    Registry --> Gemini["Gemini GenerateContent API"]
    Registry --> Ollama["Isolated local Ollama"]
    Registry --> Fixture["Deterministic fixture"]
    OpenAI --> Events["Shared native Provider events"]
    Anthropic --> Events
    Gemini --> Events
    Ollama --> Events
    Fixture --> Events
    Events --> Ledger["OCR draft + usage / ledger"]
```

[Cloud OCR configuration and verified API references](docs/CLOUD_OCR.md) · [Local OCR prototype](docs/OCR_LOCAL_PROTOTYPE.md) · [Live local OCR on a synthetic sample](reports/v10.4/local-ocr.png)

## Security and privacy

- The library, editor and PDF reader operate locally without an account or internet access.
- Each cloud OCR dispatch requires explicit consent on a prepared preview and positive request/session budget limits. Cloud spending is disabled by default.
- API keys are entered once in a masked field and stored in the operating system's secret store. Rust reads them directly for authorized requests. API keys are never returned by IPC.
- Cloud endpoints are fixed in the native adapters. HTTPS, bounded streams, timeouts, cancellation, no redirects and no automatic retries constrain network access.
- OCR output is untrusted text. It cannot invoke tools or system commands. Full LaTeX compilation requires a verified isolated compiler profile.
- The private OCR dataset, credentials, local profiles and build artifacts are excluded from Git. Provider retention and billing terms apply to any deliberately submitted image.
- A cost computed from reported token usage and the bundled price snapshot is an estimate of the API charge. Interrupted or incomplete operations retain a conservative reservation.

## OCR evaluation

The original local prototype established the technical pipeline, including image preprocessing, structured transcriptions and human review. Qwen3-VL Instruct performed better on synthetic controls than the Thinking variant. The owner's real-note evaluation found local OCR accuracy insufficient for the intended use.

The private handwritten dataset has frozen development, validation and held-out splits. Reference transcriptions require independent human verification. The evaluation tracks symbol and text accuracy, omissions, hallucinations, reading order, fractions, matrices, LaTeX validity, response time, cost and repeatability. Syntax and mathematical fidelity are separate metrics.

Cloud runs can be imported from the durable native ledger and evaluated offline. No paid cloud benchmark or private-note upload was performed in v10.4.

[Evaluation protocol and previous results](docs/OCR_EVALUATION.md) · [Cloud benchmark instructions](docs/CLOUD_OCR.md#offline-benchmark)

## AI-assisted development workflow

The project owner defines product requirements, authorizes work and API spending, reviews practical UX, validates results and accepts changes. AI-assisted implementation and architecture analysis use documented roles and Git history to carry context across development environments. Independent reviewers inspect critical changes and report findings separately from the implementation.

```mermaid
flowchart LR
    Owner["Owner requirements and approval"] --> Plan["Architecture and acceptance criteria"]
    Plan --> Implement["Implementation on review branch"]
    Implement --> Tests["Unit, integration and UI regression"]
    Tests --> Review["Independent review"]
    Review -->|Findings| Implement
    Review --> Evidence["Reports, screenshots and Git SHA"]
    Evidence --> Acceptance{"Owner acceptance"}
    Acceptance -->|Accepted| Merge["Master"]
    Acceptance -->|Changes requested| Implement
```

[AI model and role provenance](docs/AI_DEVELOPMENT.md) · [Team rules](AGENTS.md)

## Testing strategy

- Unit and integration tests use temporary SQLite profiles, synthetic data and local HTTP mocks.
- Browser scenarios exercise the in-memory adapter, navigation, persistence contracts, editing, PDF and OCR safeguards.
- Native Tauri tests complement browser tests with WebKitGTK, native dialogs, operating-system boundaries and restart checks.
- Compiler availability depends on the platform isolation profile. Production OCR acceptance requires reference-based quality measurements and authorized live API tests.

[Executed test results](reports/TEST_RESULTS.md) · [Review findings](reports/REVIEWER.md)

## Installation and development

The actively tested desktop development environment is Arch Linux x86_64. Ubuntu 24.04 LTS is the reference release environment, with separate release qualification documented in the project.

```bash
sudo pacman -S --needed base-devel webkit2gtk-4.1 rustup nodejs pnpm
rustup default stable
pnpm install --frozen-lockfile
pnpm tauri dev
```

Open **Nowa notatka** to create a note, **Importuj dokument** to import a PDF, or **Zdjęcie notatki** to open OCR. The UI is currently Polish. Press Ctrl+S to save a revision, Ctrl+B to toggle the library, Ctrl+P to open library search and F2 to rename an item.

The default Linux profile lives under `${XDG_DATA_HOME:-$HOME/.local/share}/com.mathnotes.app/profile/`. The browser development adapter uses sample data in memory.

For cloud OCR, after approval to incur costs, start the desktop app with explicit limits in micro-USD. For example, 1,000,000 micro-USD is $1 and 200,000 is $0.20.

```bash
MATHNOTES_CLOUD_OCR_BUDGET_MICROUSD=1000000 \
MATHNOTES_CLOUD_OCR_REQUEST_MICROUSD=200000 \
pnpm tauri dev
```

Open OCR, import a photo and select a cloud model. Enter the key issued by the provider's API console and save it into the system secret store. Review the manifest and estimate, explicitly approve that image, then start OCR. The app does not require keys for local work. Consumer ChatGPT, Claude and Gemini subscriptions and paid API accounts are separate products.

Run an existing local model through the isolated launcher once a compatible model is installed. Fixture-based tests require no model download.

```bash
bash tools/ocr/run-mathnotes-isolated.sh --binary src-tauri/target/release/mathnotes
```


```bash
pnpm dev
pnpm build
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml --features local-latex
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-features --all-targets -- -D warnings
pnpm tauri build --no-bundle -- --locked
python3 tools/ocr/rehearse.py --validate-only
```

Initial toolchain/dependency installation can require internet access. [Local LaTeX setup](docs/LATEX_ARCH_LOCAL.md) · [Ubuntu release qualification](docs/UBUNTU_2404.md)

## Planned features and roadmap

| Stage | Scope |
|---|---|
| v10.3.2 | Library UX polish and unsaved OCR protection |
| v10.4 | Cloud OCR and portfolio documentation — review branch |
| v10.4.1 | Cloud OCR security audit and folder navigation — review branch |
| v10.5 | Multi-image OCR and document creation |
| v10.6 | Digital Ink Engine |
| v10.7 | Document Annotation Engine |
| v11 | Mathematical AI Assistant |
| v12 | Retrieval-Augmented Generation |
| v12.1 | Visual redesign, branding and design system |
| v13 | Desktop stabilization and Windows |
| v14 | Optional accounts, backend and synchronization |
| v15 | Web application |
| v16 | Android and iOS/iPadOS |

Planned ink features include vector strokes, pressure and tilt, pen/touch/mouse input, lasso and editing, and OCR of selected handwriting. Planned annotation layers cover PDF, images and rendered LaTeX. Offline editing, optional backend and non-destructive conflict resolution remain requirements. [Roadmap](docs/ROADMAP.md)

## Known limitations

- Cloud provider compatibility, account availability, handwritten accuracy and billing require authorized live tests. The current mock tests cannot establish real-model accuracy.
- Local OCR remains experimental. Full LaTeX compilation depends on a verified platform profile and pinned offline resources.
- The browser is a development/test adapter. Windows, mobile, production web, accounts and sync are future stages.
- The capture workspace currently processes one image or crop at a time. Ink and annotation engines are planned.
- The bundled price snapshot can become stale, and provider limits and terms can change. Estimates and reservations cannot guarantee an invoice total.

## Project status

Active development. v10.4.1 is prepared on `review/v10.4.1`, based on `review/v10.4` (`93d0467`), for independent ChatGPT review and owner acceptance. GitHub history, reports and the handoff document are the authoritative development record.

[Current handoff](NEXT_TASK.md) · [Progress](docs/PROGRESS.md) · [Tasks](docs/TASKS.md)
