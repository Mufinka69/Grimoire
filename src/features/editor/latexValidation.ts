import {
  KNOWN_UNSUPPORTED_LATEX_MACROS,
  environmentHint,
  previewBlocks,
  renderFormula,
  type FormulaErrorCategory,
} from "./latexPreview.ts";

export interface LatexDiagnostic {
  readonly severity: FormulaErrorCategory;
  readonly code: string;
  readonly line: number;
  readonly column: number;
  readonly start: number;
  readonly end: number;
  readonly message: string;
  readonly hint?: string;
  readonly snippet?: string;
}

export interface LatexValidationReport {
  readonly status: "valid" | "unsupported" | "invalid";
  readonly syntaxErrors: readonly LatexDiagnostic[];
  readonly unsupportedItems: readonly LatexDiagnostic[];
  readonly limitErrors: readonly LatexDiagnostic[];
  readonly diagnostics: readonly LatexDiagnostic[];
  readonly mathBlockCount: number;
  readonly renderedBlockCount: number;
}

export function offsetToLineCol(source: string, offset: number): { line: number; column: number } {
  const clamped = Math.max(0, Math.min(offset, source.length));
  let line = 1;
  let lineStart = 0;
  for (let i = 0; i < clamped; i++) {
    if (source.charCodeAt(i) === 10) {
      line++;
      lineStart = i + 1;
    }
  }
  return { line, column: clamped - lineStart + 1 };
}

function makeSnippet(source: string, start: number, end: number): string {
  const from = Math.max(0, start);
  const to = Math.min(source.length, Math.max(from + 1, end));
  const raw = source.slice(from, to).replace(/\s+/g, " ").trim();
  return raw.length > 72 ? `${raw.slice(0, 69)}…` : raw;
}

function isEscaped(source: string, index: number): boolean {
  let slashes = 0;
  for (let i = index - 1; i >= 0 && source[i] === "\\"; i--) slashes++;
  return slashes % 2 === 1;
}

const MAX_STRUCTURAL_DIAGNOSTICS = 200;

function scanDocumentStructure(source: string): LatexDiagnostic[] {
  const diagnostics: LatexDiagnostic[] = [];
  const braceStack: number[] = [];
  const envStack: Array<{ name: string; start: number; end: number }> = [];
  let i = 0;

  while (i < source.length) {
    // Imported or model-generated text can contain hundreds of thousands of
    // stray delimiters. The document is already invalid at this point.
    if (diagnostics.length >= MAX_STRUCTURAL_DIAGNOSTICS) return diagnostics;
    const ch = source[i];
    // Skip `%` comments up to end of line.
    if (ch === "%" && !isEscaped(source, i)) {
      const nl = source.indexOf("\n", i);
      i = nl === -1 ? source.length : nl + 1;
      continue;
    }
    if (ch === "\\" && !isEscaped(source, i)) {
      const beginMatch = source.slice(i).match(/^\\begin\{([^}\n]+)\}/);
      if (beginMatch) {
        envStack.push({ name: beginMatch[1], start: i, end: i + beginMatch[0].length });
        i += beginMatch[0].length;
        continue;
      }
      const endMatch = source.slice(i).match(/^\\end\{([^}\n]+)\}/);
      if (endMatch) {
        const envName = endMatch[1];
        const endOffset = i + endMatch[0].length;
        const top = envStack.length > 0 ? envStack[envStack.length - 1] : undefined;
        if (!top) {
          const { line, column } = offsetToLineCol(source, i);
          diagnostics.push({
            severity: "syntax",
            code: "strayEnd",
            line,
            column,
            start: i,
            end: endOffset,
            message: `Nadmiarowe zamknięcie \\end{${envName}} bez otwierającego \\begin{${envName}}.`,
            snippet: endMatch[0],
          });
        } else if (top.name !== envName) {
          const { line, column } = offsetToLineCol(source, i);
          diagnostics.push({
            severity: "syntax",
            code: "mismatchedEnvironment",
            line,
            column,
            start: i,
            end: endOffset,
            message: `Niezgodne zamknięcie środowiska: oczekiwano \\end{${top.name}}, znaleziono \\end{${envName}}.`,
            snippet: endMatch[0],
          });
          // Pop matching ancestor if present to avoid cascading false errors.
          let ancestor = -1;
          for (let k = envStack.length - 1; k >= 0; k--) {
            if (envStack[k].name === envName) {
              ancestor = k;
              break;
            }
          }
          if (ancestor >= 0) envStack.splice(ancestor);
        } else {
          envStack.pop();
        }
        i = endOffset;
        continue;
      }
      // Skip escaped punctuation (e.g. `\{`, `\}`, `\$`, `\\`, `\%`).
      if (i + 1 < source.length) {
        i += 2;
        continue;
      }
    }
    if (ch === "{" && !isEscaped(source, i)) {
      braceStack.push(i);
    } else if (ch === "}" && !isEscaped(source, i)) {
      if (braceStack.length === 0) {
        const { line, column } = offsetToLineCol(source, i);
        diagnostics.push({
          severity: "syntax",
          code: "unmatchedBrace",
          line,
          column,
          start: i,
          end: i + 1,
          message: "Nadmiarowa zamykająca klamra } bez pasującego otwarcia {.",
          snippet: makeSnippet(source, Math.max(0, i - 10), i + 10),
        });
      } else {
        braceStack.pop();
      }
    }
    i++;
  }

  for (const openIdx of braceStack) {
    if (diagnostics.length >= MAX_STRUCTURAL_DIAGNOSTICS) return diagnostics;
    const { line, column } = offsetToLineCol(source, openIdx);
    diagnostics.push({
      severity: "syntax",
      code: "unclosedBrace",
      line,
      column,
      start: openIdx,
      end: openIdx + 1,
      message: "Niedomknięta klamra otwierająca {.",
      hint: "Dodaj brakującą zamykającą klamrę }.",
      snippet: makeSnippet(source, openIdx, openIdx + 24),
    });
  }

  for (const unclosed of envStack) {
    if (diagnostics.length >= MAX_STRUCTURAL_DIAGNOSTICS) return diagnostics;
    const { line, column } = offsetToLineCol(source, unclosed.start);
    diagnostics.push({
      severity: "syntax",
      code: "unclosedEnvironment",
      line,
      column,
      start: unclosed.start,
      end: unclosed.end,
      message: `Brakuje zamknięcia \\end{${unclosed.name}}.`,
      snippet: `\\begin{${unclosed.name}}`,
    });
  }

  return diagnostics;
}

function scanUnsupportedEnvInner(source: string, start: number, end: number, envName: string): LatexDiagnostic[] {
  const diagnostics: LatexDiagnostic[] = [];
  const inner = source.slice(start, end);
  // In standard LaTeX `tabular` cells, `$$...$$` display math is invalid (must use `$...$` or convert table to `\begin{array}`).
  if (envName.startsWith("tabular") || envName === "longtable") {
    let idx = 0;
    while (idx < inner.length) {
      if (inner[idx] === "%" && !isEscaped(inner, idx)) {
        const nl = inner.indexOf("\n", idx);
        idx = nl === -1 ? inner.length : nl + 1;
        continue;
      }
      if (inner[idx] === "$" && inner[idx + 1] === "$" && !isEscaped(inner, idx)) {
        const abs = start + idx;
        const { line, column } = offsetToLineCol(source, abs);
        diagnostics.push({
          severity: "syntax",
          code: "displayMathInTabular",
          line,
          column,
          start: abs,
          end: abs + 2,
          message: `Nieprawidłowe użycie $$ wewnątrz komórki środowiska \\begin{${envName}}.`,
          hint: "W tabeli \\begin{array} wewnątrz \\[...\\] nie używaj ani $, ani $$; w pełnym LaTeX tabular użyj co najwyżej pojedynczego $...$.",
          snippet: makeSnippet(source, abs, abs + 24),
        });
        idx += 2;
        continue;
      }
      idx++;
    }
    // Also validate inline `$...$` formulas inside tabular cells for syntax issues.
    const inlineMath = /\\\\|\\\$|\$([^$]+)\$/g;
    for (let m = inlineMath.exec(inner); m; m = inlineMath.exec(inner)) {
      if (m[1] === undefined) continue;
      // Skip matches that were actually part of `$$`.
      if (m.index > 0 && inner[m.index - 1] === "$") continue;
      if (inner[m.index + 1] === "$") continue;
      const rendered = renderFormula(m[1], false, true);
      if ("error" in rendered) {
        const abs = start + m.index + 1 + (rendered.position ?? 0);
        const { line, column } = offsetToLineCol(source, abs);
        diagnostics.push({
          severity: rendered.category,
          code: rendered.code,
          line,
          column,
          start: abs,
          end: Math.min(source.length, abs + Math.max(1, m[1].length)),
          message: rendered.error,
          hint: rendered.hint,
          snippet: makeSnippet(source, start + m.index, start + m.index + m[0].length),
        });
      }
    }
  }
  return diagnostics;
}

function scanTextBlock(source: string, start: number, end: number): LatexDiagnostic[] {
  const diagnostics: LatexDiagnostic[] = [];
  const text = source.slice(start, end);
  let i = 0;
  while (i < text.length) {
    if (text[i] === "%" && !isEscaped(text, i)) {
      const nl = text.indexOf("\n", i);
      i = nl === -1 ? text.length : nl + 1;
      continue;
    }
    if (text[i] === "\\" && !isEscaped(text, i)) {
      const next = text[i + 1];
      if (next === "]" || next === ")") {
        const abs = start + i;
        const { line, column } = offsetToLineCol(source, abs);
        diagnostics.push({
          severity: "syntax",
          code: "strayMathCloser",
          line,
          column,
          start: abs,
          end: abs + 2,
          message: `Nadmiarowe zamknięcie trybu matematycznego \\${next} bez pasującego otwarcia.`,
          snippet: `\\${next}`,
        });
        i += 2;
        continue;
      }
      const cmdMatch = text.slice(i).match(/^(\\[A-Za-z@]+)/);
      if (cmdMatch) {
        const macro = cmdMatch[1];
        if (KNOWN_UNSUPPORTED_LATEX_MACROS.has(macro)) {
          const abs = start + i;
          const { line, column } = offsetToLineCol(source, abs);
          diagnostics.push({
            severity: "unsupported",
            code: "unsupportedMacro",
            line,
            column,
            start: abs,
            end: abs + macro.length,
            message: `Poprawne polecenie LaTeX ${macro} nie jest renderowane przez podgląd KaTeX.`,
            hint: "Zostanie zachowane w eksporcie .tex / pełnym składzie LaTeX.",
            snippet: macro,
          });
        }
        i += macro.length;
        continue;
      }
    }
    i++;
  }
  return diagnostics;
}

export function validateLatexDocument(source: string): LatexValidationReport {
  if (!source.trim()) {
    return {
      status: "valid",
      syntaxErrors: [],
      unsupportedItems: [],
      limitErrors: [],
      diagnostics: [],
      mathBlockCount: 0,
      renderedBlockCount: 0,
    };
  }

  const blocks = previewBlocks(source);
  const blockDiagnostics: LatexDiagnostic[] = [];
  let mathBlockCount = 0;
  let renderedBlockCount = 0;
  const coveredErrorRanges: Array<{ start: number; end: number }> = [];

  for (const block of blocks) {
    if (block.kind === "math") {
      mathBlockCount++;
      const rendered = renderFormula(block.formula, block.display, block.closed);
      if ("html" in rendered) {
        renderedBlockCount++;
      } else {
        const offset = block.closed
          ? block.formulaStart + (rendered.position ?? 0)
          : block.start;
        const { line, column } = offsetToLineCol(source, offset);
        blockDiagnostics.push({
          severity: rendered.category,
          code: rendered.code,
          line,
          column,
          start: offset,
          end: block.end,
          message: rendered.error,
          hint: rendered.hint,
          snippet: makeSnippet(source, block.start, block.end),
        });
        coveredErrorRanges.push({ start: block.start, end: block.end });
      }
    } else if (block.kind === "unsupportedEnv") {
      const { line, column } = offsetToLineCol(source, block.start);
      if (!block.closed) {
        blockDiagnostics.push({
          severity: "syntax",
          code: "unclosedEnvironment",
          line,
          column,
          start: block.start,
          end: block.end,
          message: `Brakuje zamknięcia \\end{${block.environment}}.`,
          snippet: `\\begin{${block.environment}}`,
        });
      }
      blockDiagnostics.push({
        severity: "unsupported",
        code: "unsupportedEnvironment",
        line,
        column,
        start: block.start,
        end: block.end,
        message: `Poprawne środowisko LaTeX \\begin{${block.environment}} nie jest obsługiwane przez podgląd KaTeX.`,
        hint: environmentHint(block.environment),
        snippet: makeSnippet(source, block.start, Math.min(block.end, block.start + 64)),
      });
      blockDiagnostics.push(...scanUnsupportedEnvInner(source, block.start, block.end, block.environment));
      coveredErrorRanges.push({ start: block.start, end: block.end });
    } else {
      blockDiagnostics.push(...scanTextBlock(source, block.start, block.end));
    }
  }

  // Merge document-level structural diagnostics (braces & env nesting), avoiding duplicate
  // reports when KaTeX or unsupportedEnv already reported a syntax error in the same span.
  const structural = scanDocumentStructure(source);
  const all: LatexDiagnostic[] = [...blockDiagnostics];
  for (const diag of structural) {
    const duplicate = blockDiagnostics.some(
      (existing) =>
        existing.severity === "syntax" &&
        ((existing.line === diag.line && existing.code === diag.code) ||
          coveredErrorRanges.some(
            (range) => diag.start >= range.start && diag.start <= range.end && existing.start >= range.start && existing.end <= range.end,
          )),
    );
    if (!duplicate) {
      all.push(diag);
    }
  }

  all.sort((a, b) => a.start - b.start || (a.severity === "syntax" ? -1 : 1));

  const syntaxErrors = all.filter((d) => d.severity === "syntax");
  const unsupportedItems = all.filter((d) => d.severity === "unsupported");
  const limitErrors = all.filter((d) => d.severity === "limit");
  const status: LatexValidationReport["status"] =
    syntaxErrors.length > 0 || limitErrors.length > 0
      ? "invalid"
      : unsupportedItems.length > 0
        ? "unsupported"
        : "valid";

  return {
    status,
    syntaxErrors,
    unsupportedItems,
    limitErrors,
    diagnostics: all,
    mathBlockCount,
    renderedBlockCount,
  };
}
