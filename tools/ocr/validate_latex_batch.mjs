/**
 * Batch LaTeX / KaTeX syntax validator using production `validateLatexDocument`.
 * Reads JSON array `[{ id, latex }]` from stdin and writes privacy-safe
 * structural validation summaries (zero document text leaked) to stdout.
 */
import { validateLatexDocument } from "../../src/features/editor/latexValidation.ts";

const chunks = [];
for await (const chunk of process.stdin) {
  chunks.push(chunk);
}
const rawInput = Buffer.concat(chunks).toString("utf8").trim();
const items = rawInput ? JSON.parse(rawInput) : [];

const out = items.map((item) => {
  const latex = typeof item.latex === "string" ? item.latex : "";
  const v = validateLatexDocument(latex);
  return {
    id: item.id,
    status: v.status,
    syntaxValid: v.syntaxErrors.length === 0 && v.limitErrors.length === 0,
    katexRenderClean:
      v.status === "valid"
      && v.mathBlockCount > 0
      && v.renderedBlockCount === v.mathBlockCount,
    syntaxErrorCount: v.syntaxErrors.length,
    limitErrorCount: v.limitErrors.length,
    unsupportedCount: v.unsupportedItems.length,
    mathBlockCount: v.mathBlockCount,
    renderedBlockCount: v.renderedBlockCount,
    diagnosticCodes: v.diagnostics.map((d) => `${d.severity}:${d.code}`),
  };
});

process.stdout.write(JSON.stringify(out, null, 2) + "\n");
