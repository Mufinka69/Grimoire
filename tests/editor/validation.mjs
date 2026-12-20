import assert from "node:assert/strict";
import { previewBlocks, renderFormula } from "../../src/features/editor/latexPreview.ts";
import { validateLatexDocument } from "../../src/features/editor/latexValidation.ts";

// 1. Valid KaTeX complex constructs: array table, matrix, cases with Polish \text, integral, indices.
{
  const validDoc = [
    "Tabela znaków pochodnej:",
    "\\[",
    "\\begin{array}{|c|c|c|}",
    "\\hline",
    "\\text{Przedział} & x < 0 & x \\ge 0 \\\\",
    "\\hline",
    "f'(x) & - & + \\\\",
    "\\hline",
    "\\end{array}",
    "\\]",
    "",
    "Funkcja przedziałowa:",
    "\\[",
    "f(x) = \\begin{cases} -x, & \\text{dla } x < 0 \\\\ x^2, & \\text{dla } x \\ge 0 \\end{cases}",
    "\\]",
    "Całka: $\\int_0^1 \\frac{x^2+1}{x+1}\\,dx$ oraz macierz $\\begin{pmatrix}1&-2\\\\0&3\\end{pmatrix}$.",
    "% Komentarz z symbolem $ i \\begin{tabular} jest ignorowany.",
  ].join("\n");

  const report = validateLatexDocument(validDoc);
  assert.equal(report.status, "valid", JSON.stringify(report.diagnostics));
  assert.equal(report.syntaxErrors.length, 0);
  assert.equal(report.unsupportedItems.length, 0);
  assert.equal(report.mathBlockCount, 4);
  assert.equal(report.renderedBlockCount, 4);
  console.log("OK validation: complex valid KaTeX document (array, cases, integral, matrix, Polish \\text)");
}

// 2. Standalone \begin{array} outside \[...\] renders directly in KaTeX.
{
  const standaloneArray = "\\begin{array}{|c|c|}\\hline x & y\\\\\\hline 1 & 2\\\\\\hline\\end{array}";
  const blocks = previewBlocks(standaloneArray);
  assert.equal(blocks.length, 1);
  assert.equal(blocks[0].kind, "math");
  const report = validateLatexDocument(standaloneArray);
  assert.equal(report.status, "valid");
  assert.equal(report.renderedBlockCount, 1);
  console.log("OK validation: standalone \\begin{array} recognized & rendered");
}

// 3. Valid standard LaTeX NOT supported by KaTeX (tabular, mbox, itemize, multicolumn) -> "unsupported", NOT "invalid"!
{
  const validTabular = [
    "Tabela w standardowym LaTeX:",
    "\\begin{tabular}{|c|c|}",
    "\\hline",
    "Przedział & Wartość \\\\",
    "\\hline",
    "$x < 0$ & $-1$ \\\\",
    "\\hline",
    "\\end{tabular}",
  ].join("\n");

  const report = validateLatexDocument(validTabular);
  assert.equal(report.status, "unsupported", JSON.stringify(report.diagnostics));
  assert.equal(report.syntaxErrors.length, 0);
  assert.equal(report.unsupportedItems.length, 1);
  assert.equal(report.unsupportedItems[0].code, "unsupportedEnvironment");
  assert.equal(report.unsupportedItems[0].line, 2);
  assert.match(report.unsupportedItems[0].hint ?? "", /\\begin\{array\}/);
  console.log("OK validation: valid \\begin{tabular} classified as unsupported (not syntax error) with array hint");
}

{
  const validMbox = "\\[ f(x) = \\begin{cases} -x, & \\mbox{dla } x < 0 \\\\ x^2, & \\mbox{dla } x \\ge 0 \\end{cases} \\]";
  const report = validateLatexDocument(validMbox);
  assert.equal(report.status, "unsupported", JSON.stringify(report.diagnostics));
  assert.equal(report.syntaxErrors.length, 0);
  assert.equal(report.unsupportedItems.length, 1);
  assert.equal(report.unsupportedItems[0].code, "unsupportedMacro");
  assert.match(report.unsupportedItems[0].message, /Poprawne makro LaTeX \\mbox/);
  assert.match(report.unsupportedItems[0].hint ?? "", /\\text/);
  console.log("OK validation: \\mbox classified as valid LaTeX unsupported by KaTeX with \\text hint");
}

// 4. Exact owner-reported bug: tabular + invalid $$ inside cell -> reports BOTH unsupported env AND syntax error!
{
  const brokenTabular = [
    "\\begin{tabular}{|c|c|}",
    "\\hline",
    "Nagłówek & $$x < 0$$ \\\\",
    "\\hline",
    "\\end{tabular}",
  ].join("\n");

  const report = validateLatexDocument(brokenTabular);
  assert.equal(report.status, "invalid");
  assert.ok(report.unsupportedItems.some((d) => d.code === "unsupportedEnvironment"));
  assert.ok(report.syntaxErrors.some((d) => d.code === "displayMathInTabular" && d.line === 3));
  console.log("OK validation: tabular + $$ inside cell flags both unsupportedEnvironment and displayMathInTabular");
}

// 5. Genuine syntax errors: nested $$ inside \[...\], unclosed brace, mismatched env, raw Polish in math, unclosed $.
{
  const nestedDollar = "\\[\n\\begin{array}{|c|c|}\n$x$ & $$y$$\n\\end{array}\n\\]";
  const r1 = validateLatexDocument(nestedDollar);
  assert.equal(r1.status, "invalid");
  assert.equal(r1.syntaxErrors.length, 1);
  assert.match(r1.syntaxErrors[0].message, /\$ lub \$\$/);

  const unclosedBrace = "Wiersz 1\n$\\frac{1}{2$";
  const r2 = validateLatexDocument(unclosedBrace);
  assert.equal(r2.status, "invalid");
  assert.ok(r2.syntaxErrors.length >= 1);
  assert.equal(r2.syntaxErrors[0].line, 2);

  const mismatchEnv = "\\[\n\\begin{aligned}\nx &= 1\n\\end{array}\n\\]";
  const r3 = validateLatexDocument(mismatchEnv);
  assert.equal(r3.status, "invalid");
  assert.ok(r3.syntaxErrors.length >= 1);

  const rawPolishInMath = "$żółć + x = 1$";
  const r4 = validateLatexDocument(rawPolishInMath);
  assert.equal(r4.status, "invalid");
  assert.match(r4.syntaxErrors[0].message, /Unicode|Polskie/);

  const unclosedMath = "Tekst\n\\[ x + 1";
  const r5 = validateLatexDocument(unclosedMath);
  assert.equal(r5.status, "invalid");
  assert.equal(r5.syntaxErrors[0].code, "unclosed");
  assert.equal(r5.syntaxErrors[0].line, 2);

  const typoEnv = "\\[\\begin{aligend}x&=1\\end{aligend}\\]";
  const r6 = renderFormula("\\begin{aligend}x&=1\\end{aligend}", true, true);
  assert.ok("error" in r6 && r6.category === "syntax" && r6.code === "invalid");

  console.log("OK validation: nested $, unclosed brace, mismatched env, Polish in math, unclosed delimiter, env typo");
}

// An invalid model response at the OCR length limit has bounded diagnostics.
{
  const report = validateLatexDocument("}".repeat(256 * 1024));
  assert.equal(report.status, "invalid");
  assert.equal(report.syntaxErrors.length, 200);
  assert.equal(report.syntaxErrors[0].code, "unmatchedBrace");
  console.log("OK validation: bounded diagnostics for oversized invalid structure");
}

console.log("PASS LATEX VALIDATION SUITE");
