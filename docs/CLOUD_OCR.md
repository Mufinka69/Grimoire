# Cloud OCR (v10.4)

## Native integration and API references

Official documentation checked on 18 December 2026. Enabled catalog entries use standard list-price input/output rates in USD per million tokens. Image tokens are billed inside input tokens. A catalog version is a local snapshot date, not a pinned remote model digest. Access to an alias and the exact behavior of the live API depend on the provider account.

| Provider | API and active model IDs | Standard input/output USD per 1M |
|---|---|---|
| OpenAI | Responses, `gpt-6.2-sol`, `gpt-6.1-terra`, `gpt-6-luna`, `gpt-6.3-astra` | 2/10, 1/5, 0.10/0.50, 8/40 |
| Anthropic | Messages, `claude-sonnet-5-5`, `claude-opus-5-5` | 2/10, 4/20 |
| Google | GenerateContent, `gemini-4-neon`, `gemini-3.5-flash-lite` | 3/15, 0.30/2.50 |

### Official sources

- OpenAI [models](https://developers.openai.com/api/docs/models), [GPT-6.2 Sol](https://developers.openai.com/api/docs/models/gpt-6.2-sol), [GPT-6 Luna](https://developers.openai.com/api/docs/models/gpt-6-luna), [pricing](https://developers.openai.com/api/docs/pricing), [images](https://developers.openai.com/api/docs/guides/images-vision), [structured outputs](https://developers.openai.com/api/docs/guides/structured-outputs), [prompt caching](https://developers.openai.com/api/docs/guides/prompt-caching).
- Anthropic [Sonnet 5.5](https://platform.claude.com/docs/en/models/sonnet-5-5/overview), [Opus 5.5](https://platform.claude.com/docs/en/models/opus-5-5/overview), [pricing](https://platform.claude.com/docs/en/about-claude/pricing), [vision](https://platform.claude.com/docs/en/build-with-claude/vision), [structured outputs](https://platform.claude.com/docs/en/build-with-claude/structured-outputs), [service tiers](https://platform.claude.com/docs/en/api/service-tiers).
- Google [Gemini models](https://ai.google.dev/gemini-api/docs/models), [pricing](https://ai.google.dev/gemini-api/docs/pricing), [Neon](https://aistudio.google.com/docs/models/gemini-4-neon), [Flash-Lite](https://aistudio.google.com/docs/models/gemini-3.5-flash-lite), [image understanding](https://ai.google.dev/gemini-api/docs/generate-content/image-understanding), [structured output](https://ai.google.dev/gemini-api/docs/generate-content/structured-output), [GenerateContent REST](https://ai.google.dev/api/generate-content), [caching changes](https://aistudio.google.com/docs/caching).

The adapters use only fixed official HTTPS recipients. OpenAI sends a data URL with high detail, SSE, `store: false`, standard service tier, explicit cache mode without breakpoints and strict `text.format`. Anthropic sends a base64 image block, uses Messages API version 2026-10-21 for OCR, and `output_config.format`. Gemini uses inlineData, `streamGenerateContent?alt=sse`, an application/json MIME type and `responseJsonSchema`. Every API has a bounded decoder; strict structured JSON still undergoes native validation including pixel bounds, block counts and supported types. No model tools are configured. The shared policy preserves Polish/English, order, errors, fractions, matrices, integrals, sums and indices, marking uncertain or cropped content. Provider request and response schemas are versioned through the manifest.

The historical catalog candidates Haiku 5.5, Gemini 4 Hydrogen and Gemini 3.8 Flash remain disabled for cloud OCR pending pricing/capability verification. Local Ollama discovery remains available. The catalog is extended in Rust without changing the model selector.

## Configuration and approval

1. Obtain a key separately from [OpenAI API platform](https://platform.openai.com/api-keys), [Claude Console](https://platform.claude.com/) or [Google AI Studio](https://aistudio.google.com/apikey). Verify billing and model access separately.
2. Launch native MathNotes with both positive `MATHNOTES_CLOUD_OCR_BUDGET_MICROUSD` and `MATHNOTES_CLOUD_OCR_REQUEST_MICROUSD` limits. Missing/invalid values resolve to zero. The effective request ceiling is limited by the session budget.
3. In OCR, select a provider/model and save its key via the masked field. The system Secret Service must be available and unlocked. No credential lookup transmits content.
4. Import and crop a photo. The native prepared PNG is opaque and metadata-free. Review the exact preview, recipient, model, dimensions, SHA-256, token limit, cost estimate, reservation and price version. Confirm the checkbox and start the request.
5. Review the returned draft, uncertainty regions and original structured response. Correct it or retain the previous unexported draft. The local ledger records attempts and costs. Closing or cancelling an admitted request can still incur provider charges.

Connection status reports local key availability and the outcome of the latest OCR request. No background paid health checks occur. Default timeouts are 15 s connect, 60 s between chunks, 90 s total. The prepared image is limited to 8 MiB, 8192 px edge and 16 Mpx, with stricter Claude limits of 7,500,000 raw bytes and 8000 px. The cloud UI caps output at 4096 or 6144 tokens depending on the model.

Budget admission always uses the shared native session, which is not recreated by closing the OCR modal or changing provider. Request limits and remaining session funds are evaluated in Rust. Ledger reservations include 20% headroom over the local estimate. Input estimates use byte and image patch/tiling heuristics; they are not exact provider token counts. The standard-rate calculation from final usage is a price-snapshot estimate, potentially conservative with cache discounts. Incomplete final reports, failed requests, and cancelled post-dispatch attempts keep the reservation. Reported overruns are recorded and can exhaust the local session. An external provider's bill is authoritative. Price updates, account-specific fees and unexpected usage remain external risks. Gemini 4's announced January 12, 2027 cache-write changes disable Neon dispatch from that date until the catalog receives a reviewed update.

## Offline benchmark

v10.4 establishes the cloud comparison infrastructure without creating another API client or authorizing private data transfers. After an explicit owner decision on the future benchmark budget and sample permissions, run each approved page using the normal native OCR UI. Record the attempt ID and exact prepared digest in an ignored mapping file under `private_ocr_dataset/`.

Example (synthetic placeholders, replace locally):

```json
[
  {
    "sampleId": "synthetic-page",
    "attemptId": "00000000-0000-0000-0000-000000000001",
    "preparedSha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
  }
]
```

Capture one attempt per page in each run, with the same model, prompt, schema, price and output cap. Repeat as independent runs. The import reads SQLite in read-only mode, verifies each durable manifest hash and manual authorization, requires explicit digest mapping and only accepts the selected frozen split. Artifacts remain in the private dataset runs directory.

```bash
PYTHONPATH=tools/ocr python3 -m real_benchmark.cli import-cloud \
  --database /path/to/profile.sqlite3 --mapping private_ocr_dataset/cloud-mapping.json \
  --split dev --name cloud-run-1.json
PYTHONPATH=tools/ocr python3 -m real_benchmark.cli eval-refs \
  --run private_ocr_dataset/runs/cloud-run-1.json
PYTHONPATH=tools/ocr python3 -m real_benchmark.cli compare-cloud \
  --runs private_ocr_dataset/runs/cloud-run-1.json private_ocr_dataset/runs/cloud-run-2.json
```

The existing independent reference gate controls accuracy measurement. CER/WER, symbol and sign precision/recall, omissions/hallucinations, order, matrices, fractions, uncertainty markers and syntax measure different aspects. Per-attempt costs are labelled by ledger settlement kind. Repeatability compares identical model/configuration/image digests. Held-out import, comparison and evaluation require `--allow-final`. No experiment using the final split is permitted until the protocol is frozen and the owner authorizes that experiment.

No results from real cloud providers or cloud OCR quality improvements have been measured in this stage. See [test results](../reports/TEST_RESULTS.md).
