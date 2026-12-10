import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { formulaLengthLimit, previewBlocks, renderFormula } from "../../src/features/editor/latexPreview.ts";

const corpus = JSON.parse(await readFile(new URL("../fixtures/ocr/t10-preview.json", import.meta.url), "utf8"));

for (const sample of corpus.cases) {
  const source = sample.repeat ? `$${sample.source.repeat(sample.repeat)}$` : sample.source;
  const blocks = previewBlocks(source);
  assert.equal(blocks.map((block) => block.source).join(""), source, sample.id);
  const math = blocks.filter((block) => block.kind === "math");
  const results = math.map((block) => renderFormula(block.formula, block.display, block.closed));
  assert.equal(results.filter((result) => result.html).length, sample.expectedKatexBlocks, sample.id);
  if (sample.expected !== "rendered") {
    const index = sample.expected === "unsupportedMacro" ? 1 : 0;
    assert.equal(results[index].code, sample.expected, sample.id);
  }
  console.log(`T10 ${sample.id}`);
}

assert.equal(renderFormula("x".repeat(formulaLengthLimit + 1), false).code, "limit");
assert.equal(previewBlocks(String.raw`Koszt \$5 oraz \(x+1\)`).filter(({ kind }) => kind === "math").length, 1);
const unsafe = renderFormula(String.raw`\href{https://example.test/}{x}`, false);
assert.ok(!unsafe.html?.includes('href="https://example.test/'));
