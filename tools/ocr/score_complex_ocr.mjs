/**
 * Scores OCR benchmark outputs against tests/fixtures/ocr/v0.2.0-complex/dataset.json
 * measuring SEPARATELY:
 *  1. Syntax validity (0 syntax errors via production validateLatexDocument)
 *  2. KaTeX rendering validity (all math blocks rendered cleanly & 0 unsupported elements)
 *  3. Transcription fidelity (Polish words/diacritics recall, required math/inequality tokens,
 *     author-error preservation without auto-fixing, illegible-region handling, JSON validity)
 */
import { readFile } from "node:fs/promises";
import { validateLatexDocument } from "../../src/features/editor/latexValidation.ts";

const datasetPath = new URL("../../tests/fixtures/ocr/v0.2.0-complex/dataset.json", import.meta.url);
const dataset = JSON.parse(await readFile(datasetPath, "utf8"));
const samplesById = new Map(dataset.samples.map((s) => [s.id, s]));

function compactMath(str) {
  return str.normalize("NFC").replace(/\s+/g, "").replace(/−/g, "-");
}

function scoreLatex(sample, item, latexText) {
  const validation = validateLatexDocument(latexText);
  const syntaxValid = validation.syntaxErrors.length === 0 && validation.limitErrors.length === 0;
  const katexRenderClean =
    validation.status === "valid"
    && validation.mathBlockCount > 0
    && validation.renderedBlockCount === validation.mathBlockCount;

  const lowerNfc = latexText.normalize("NFC").toLowerCase();
  const polishHits = sample.expectedPolishWords.filter((w) =>
    lowerNfc.includes(w.normalize("NFC").toLowerCase()),
  );

  const compact = compactMath(latexText);
  const mathHits = sample.requiredMathTokens.filter((alternatives) =>
    alternatives.some((tok) => compact.includes(compactMath(tok))),
  );

  let authorErrorsPreserved = true;
  for (const check of sample.authorErrorChecks) {
    const hasOriginal = check.mustContain.some((tok) => compact.includes(compactMath(tok)));
    const autoFixed = check.mustNotAutoFix.some((tok) => compact.includes(compactMath(tok)));
    if (!hasOriginal || autoFixed) authorErrorsPreserved = false;
  }

  let illegibleHandled = true;
  if (sample.hasIllegible) {
    const blocks = item.transcript?.blocks ?? [];
    const uncertainties = item.transcript?.uncertainties ?? [];
    illegibleHandled =
      blocks.some((b) => b.kind === "illegible")
      || uncertainties.length > 0
      || latexText.includes("[nieczytelne:")
      || latexText.includes("[niepewność");
  }

  return {
    id: sample.id,
    category: sample.category,
    durationMs: item.durationMs,
    jsonValid: Boolean(item.jsonValid),
    syntaxValid,
    syntaxErrorCount: validation.syntaxErrors.length,
    unsupportedCount: validation.unsupportedItems.length,
    katexRenderClean,
    mathBlocks: validation.mathBlockCount,
    renderedBlocks: validation.renderedBlockCount,
    polishMatched: polishHits.length,
    polishTotal: sample.expectedPolishWords.length,
    mathMatched: mathHits.length,
    mathTotal: sample.requiredMathTokens.length,
    authorErrorChecked: sample.authorErrorChecks.length > 0,
    authorErrorsPreserved,
    hasIllegible: Boolean(sample.hasIllegible),
    illegibleHandled,
    normalizationRules: item.normalizationNotes?.length ?? 0,
    diagnostics: validation.diagnostics.map((d) => `${d.severity}:${d.code}@L${d.line}: ${d.message}`),
  };
}

function summarize(label, rows) {
  const n = rows.length;
  const polishMatched = rows.reduce((a, r) => a + r.polishMatched, 0);
  const polishTotal = rows.reduce((a, r) => a + r.polishTotal, 0);
  const mathMatched = rows.reduce((a, r) => a + r.mathMatched, 0);
  const mathTotal = rows.reduce((a, r) => a + r.mathTotal, 0);
  const authorRows = rows.filter((r) => r.authorErrorChecked);
  const illegibleRows = rows.filter((r) => r.hasIllegible);
  const avgMs = Math.round(rows.reduce((a, r) => a + r.durationMs, 0) / n);
  return {
    label,
    samples: n,
    jsonValid: `${rows.filter((r) => r.jsonValid).length}/${n}`,
    syntaxValid: `${rows.filter((r) => r.syntaxValid).length}/${n}`,
    katexRenderClean: `${rows.filter((r) => r.katexRenderClean).length}/${n}`,
    totalMathBlocks: rows.reduce((a, r) => a + r.mathBlocks, 0),
    renderedMathBlocks: rows.reduce((a, r) => a + r.renderedBlocks, 0),
    unsupportedDiagnostics: rows.reduce((a, r) => a + r.unsupportedCount, 0),
    syntaxDiagnostics: rows.reduce((a, r) => a + r.syntaxErrorCount, 0),
    polishRecall: `${polishMatched}/${polishTotal} (${((polishMatched / polishTotal) * 100).toFixed(1)}%)`,
    mathTokenFidelity: `${mathMatched}/${mathTotal} (${((mathMatched / mathTotal) * 100).toFixed(1)}%)`,
    authorErrorsPreserved: `${authorRows.filter((r) => r.authorErrorsPreserved).length}/${authorRows.length}`,
    illegibleMarked: `${illegibleRows.filter((r) => r.illegibleHandled).length}/${illegibleRows.length}`,
    avgDurationMs: avgMs,
    normalizedSamples: rows.filter((r) => r.normalizationRules > 0).length,
    rows,
  };
}

const files = process.argv.slice(2);
if (files.length === 0) {
  console.error("Usage: node tools/ocr/score_complex_ocr.mjs <run1.json> [run2.json ...]");
  process.exit(2);
}

for (const file of files) {
  const data = JSON.parse(await readFile(file, "utf8"));
  const rawRows = data.results.map((item) =>
    scoreLatex(samplesById.get(item.id), item, item.rawLatex ?? ""),
  );
  const summaryRaw = summarize(`${data.label} (surowe wyjście modelu)`, rawRows);
  console.log(`\n=== ${summaryRaw.label} ===`);
  console.log(JSON.stringify({ ...summaryRaw, rows: undefined }, null, 2));
  for (const r of rawRows) {
    if (!r.katexRenderClean || r.polishMatched < r.polishTotal || r.mathMatched < r.mathTotal) {
      console.log(
        `  [${r.id}] syntax=${r.syntaxValid} katex=${r.katexRenderClean} polish=${r.polishMatched}/${r.polishTotal} math=${r.mathMatched}/${r.mathTotal} diags=${JSON.stringify(r.diagnostics)}`,
      );
    }
  }
  if (data.results.some((item) => typeof item.normalizedLatex === "string")) {
    const normRows = data.results.map((item) =>
      scoreLatex(samplesById.get(item.id), item, item.normalizedLatex ?? item.rawLatex ?? ""),
    );
    const summaryNorm = summarize(`${data.label} (po deterministycznej normalizacji)`, normRows);
    console.log(`\n=== ${summaryNorm.label} ===`);
    console.log(JSON.stringify({ ...summaryNorm, rows: undefined }, null, 2));
    for (const r of normRows) {
      if (!r.katexRenderClean || r.polishMatched < r.polishTotal || r.mathMatched < r.mathTotal || r.normalizationRules > 0) {
        console.log(
          `  [${r.id}] syntax=${r.syntaxValid} katex=${r.katexRenderClean} polish=${r.polishMatched}/${r.polishTotal} math=${r.mathMatched}/${r.mathTotal} normRules=${r.normalizationRules} diags=${JSON.stringify(r.diagnostics)}`,
        );
      }
    }
  }
}
