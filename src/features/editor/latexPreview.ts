import katex from "katex";

export const formulaLengthLimit = 4096;

export const KATEX_MATH_ENVIRONMENTS = new Set([
  "align",
  "align*",
  "aligned",
  "equation",
  "equation*",
  "gather",
  "gather*",
  "gathered",
  "multline",
  "multline*",
  "array",
  "cases",
  "dcases",
  "rcases",
  "matrix",
  "pmatrix",
  "bmatrix",
  "Bmatrix",
  "vmatrix",
  "Vmatrix",
  "smallmatrix",
  "split",
]);

export const KNOWN_UNSUPPORTED_LATEX_ENVIRONMENTS = new Set([
  "tabular",
  "tabular*",
  "tabularx",
  "longtable",
  "table",
  "table*",
  "itemize",
  "enumerate",
  "description",
  "figure",
  "figure*",
  "center",
  "minipage",
  "theorem",
  "proof",
  "lemma",
  "definition",
  "corollary",
  "proposition",
  "remark",
  "example",
  "tikzpicture",
  "verbatim",
  "lstlisting",
  "document",
  "abstract",
  "quote",
  "quotation",
  "flushleft",
  "flushright",
]);

export const KNOWN_UNSUPPORTED_LATEX_MACROS = new Set([
  "\\mbox",
  "\\multicolumn",
  "\\multirow",
  "\\cline",
  "\\toprule",
  "\\midrule",
  "\\bottomrule",
  "\\hdashline",
  "\\diagbox",
  "\\caption",
  "\\label",
  "\\ref",
  "\\eqref",
  "\\pageref",
  "\\cite",
  "\\footnote",
  "\\section",
  "\\subsection",
  "\\subsubsection",
  "\\paragraph",
  "\\subparagraph",
  "\\chapter",
  "\\part",
  "\\item",
  "\\centering",
  "\\raggedright",
  "\\raggedleft",
  "\\noindent",
  "\\par",
  "\\newline",
  "\\linebreak",
  "\\newpage",
  "\\clearpage",
  "\\pagebreak",
  "\\smallskip",
  "\\medskip",
  "\\bigskip",
  "\\emph",
  "\\textsc",
  "\\usepackage",
  "\\documentclass",
  "\\newcommand",
  "\\renewcommand",
  "\\DeclareMathOperator",
  "\\SI",
  "\\num",
  "\\si",
  "\\ce",
  "\\href",
  "\\url",
  "\\includegraphics",
  "\\textwidth",
  "\\linewidth",
]);

const katexEnvPattern = Array.from(KATEX_MATH_ENVIRONMENTS)
  .map((name) => name.replace("*", "\\*"))
  .join("|");

const unsupportedEnvPattern = Array.from(KNOWN_UNSUPPORTED_LATEX_ENVIRONMENTS)
  .map((name) => name.replace("*", "\\*"))
  .join("|");

// Escaped sequences (`\\`, `\$`, `\%`) and `%` line comments are skipped without
// starting a math block so commented or literal `$` never breaks preview parsing.
const previewToken = new RegExp(
  `\\\\\\\\|\\\\\\$|\\\\%|%[^\\n]*|(\\$\\$|\\$|\\\\\\[|\\\\\\(|\\\\begin\\{(${katexEnvPattern})\\}|\\\\begin\\{(${unsupportedEnvPattern})\\})`,
  "g",
);

export type PreviewBlock =
  | { kind: "text"; source: string; start: number; end: number }
  | {
      kind: "math";
      source: string;
      formula: string;
      display: boolean;
      closed: boolean;
      start: number;
      formulaStart: number;
      end: number;
    }
  | {
      kind: "unsupportedEnv";
      source: string;
      environment: string;
      closed: boolean;
      start: number;
      end: number;
    };

export type FormulaErrorCode =
  | "limit"
  | "unclosed"
  | "unsupportedMacro"
  | "unsupportedEnvironment"
  | "invalid";

export type FormulaErrorCategory = "syntax" | "unsupported" | "limit";

export type FormulaRenderResult =
  | { readonly html: string }
  | {
      readonly error: string;
      readonly code: FormulaErrorCode;
      readonly category: FormulaErrorCategory;
      readonly hint?: string;
      readonly position?: number;
      readonly isStandardLatex?: boolean;
    };

function findCloser(source: string, start: number, closer: string) {
  let index = source.indexOf(closer, start);
  while (index >= 0) {
    let slashes = 0;
    for (let before = index - 1; before >= start && source[before] === "\\"; before--) slashes++;
    if (slashes % 2 === 0) return index;
    index = source.indexOf(closer, index + closer.length);
  }
  return -1;
}

function findMatchingEnvCloser(source: string, start: number, environment: string) {
  const opener = `\\begin{${environment}}`;
  const closer = `\\end{${environment}}`;
  let depth = 1;
  let pos = start;
  while (pos < source.length) {
    const nextOpen = findCloser(source, pos, opener);
    const nextClose = findCloser(source, pos, closer);
    if (nextClose === -1) return -1;
    if (nextOpen !== -1 && nextOpen < nextClose) {
      depth++;
      pos = nextOpen + opener.length;
    } else {
      depth--;
      if (depth === 0) return nextClose;
      pos = nextClose + closer.length;
    }
  }
  return -1;
}

export function previewBlocks(source: string): PreviewBlock[] {
  const tokens = new RegExp(previewToken);
  const blocks: PreviewBlock[] = [];
  let cursor = 0;
  for (let match = tokens.exec(source); match; match = tokens.exec(source)) {
    const [, opener, mathEnv, unsupportedEnv] = match;
    if (!opener) continue;
    if (match.index > cursor) {
      blocks.push({ kind: "text", source: source.slice(cursor, match.index), start: cursor, end: match.index });
    }
    const start = tokens.lastIndex;
    if (unsupportedEnv) {
      const closer = `\\end{${unsupportedEnv}}`;
      const end = findMatchingEnvCloser(source, start, unsupportedEnv);
      const closed = end !== -1;
      cursor = closed ? end + closer.length : source.length;
      blocks.push({
        kind: "unsupportedEnv",
        source: source.slice(match.index, cursor),
        environment: unsupportedEnv,
        closed,
        start: match.index,
        end: cursor,
      });
      tokens.lastIndex = cursor;
      continue;
    }
    const closer = mathEnv ? `\\end{${mathEnv}}` : ({ "\\[": "\\]", "\\(": "\\)" }[opener] ?? opener);
    const end = mathEnv ? findMatchingEnvCloser(source, start, mathEnv) : findCloser(source, start, closer);
    const closed = end !== -1;
    cursor = closed ? end + closer.length : source.length;
    const raw = source.slice(match.index, cursor);
    blocks.push({
      kind: "math",
      source: raw,
      formula: mathEnv ? raw : source.slice(start, closed ? end : cursor),
      display: opener !== "$" && opener !== "\\(",
      closed,
      start: match.index,
      formulaStart: mathEnv ? match.index : start,
      end: cursor,
    });
    tokens.lastIndex = cursor;
  }
  if (cursor < source.length) {
    blocks.push({ kind: "text", source: source.slice(cursor), start: cursor, end: source.length });
  }
  return blocks;
}

export function environmentHint(env: string): string {
  if (env.startsWith("tabular") || env.startsWith("table") || env === "longtable") {
    return "Dla tabel matematycznych w podglądzie KaTeX użyj \\begin{array}{|c|c|} ... \\end{array} wewnątrz \\[...\\] bez znaków $ w komórkach.";
  }
  return "To standardowe środowisko LaTeX zadziała w pełnym składzie PDF / eksporcie .tex, ale nie jest obsługiwane przez podgląd KaTeX.";
}

function classifyKatexError(error: unknown): Exclude<FormulaRenderResult, { html: string }> {
  if (!(error instanceof katex.ParseError)) {
    return {
      error: "Nie można wyświetlić tego wzoru.",
      code: "invalid",
      category: "syntax",
    };
  }
  const msg = error.message;
  const position = typeof error.position === "number" ? error.position : undefined;

  const undefMacro = msg.match(/Undefined control sequence:\s*(\\[A-Za-z@]+|\\.)/);
  if (undefMacro) {
    const macro = undefMacro[1];
    if (KNOWN_UNSUPPORTED_LATEX_MACROS.has(macro)) {
      const hint = macro === "\\mbox"
        ? "W podglądzie KaTeX użyj \\text{...} zamiast \\mbox{...}."
        : "Eksport .tex zachowa to polecenie; dla podglądu KaTeX zastąp je obsługiwanym odpowiednikiem.";
      return {
        error: `Poprawne makro LaTeX ${macro} nie jest obsługiwane przez podgląd KaTeX.`,
        code: "unsupportedMacro",
        category: "unsupported",
        hint,
        position,
        isStandardLatex: true,
      };
    }
    return {
      error: `Nieobsługiwane lub nierozpoznane makro ${macro} w podglądzie KaTeX.`,
      code: "unsupportedMacro",
      category: "unsupported",
      hint: "Sprawdź pisownię polecenia albo zweryfikuj je w pełnym składzie LaTeX/PDF.",
      position,
      isStandardLatex: false,
    };
  }

  const noEnv = msg.match(/No such environment:\s*([^\s:]+)/);
  if (noEnv) {
    const env = noEnv[1];
    if (KNOWN_UNSUPPORTED_LATEX_ENVIRONMENTS.has(env)) {
      return {
        error: `Poprawne środowisko LaTeX \\begin{${env}} nie jest obsługiwane przez podgląd KaTeX.`,
        code: "unsupportedEnvironment",
        category: "unsupported",
        hint: environmentHint(env),
        position,
        isStandardLatex: true,
      };
    }
    return {
      error: `Nieznane środowisko \\begin{${env}} — sprawdź pisownię nazwy środowiska.`,
      code: "invalid",
      category: "syntax",
      hint: "Obsługiwane środowiska matematyczne to m.in. array, aligned, cases, pmatrix, bmatrix.",
      position,
    };
  }

  if (msg.includes("Can't use function '$' in math mode")) {
    return {
      error: "Nieprawidłowe użycie znaku $ lub $$ wewnątrz trybu matematycznego.",
      code: "invalid",
      category: "syntax",
      hint: "Usuń zagnieżdżone znaki $ / $$ z wnętrza bloku matematycznego lub tabeli \\begin{array}.",
      position,
    };
  }

  if (msg.includes("unicodeTextInMathMode")) {
    return {
      error: "Polskie znaki lub tekst Unicode bezpośrednio w trybie matematycznym.",
      code: "invalid",
      category: "syntax",
      hint: "Otocz polskie słowa w trybie matematycznym poleceniem \\text{...}.",
      position,
    };
  }

  const mismatchEnv = msg.match(/Mismatch: \\begin\{([^}]+)\} matched by \\end\{([^}]+)\}/);
  if (mismatchEnv) {
    return {
      error: `Niezgodne zamknięcie środowiska: \\begin{${mismatchEnv[1]}} zakończono przez \\end{${mismatchEnv[2]}}.`,
      code: "invalid",
      category: "syntax",
      position,
    };
  }

  if (msg.includes("Unexpected end of input") || msg.includes("Expected '}'")) {
    return {
      error: "Niekompletna składnia wzoru (brakuje zamykającej klamry } lub argumentu makra).",
      code: "invalid",
      category: "syntax",
      hint: "Sprawdź domknięcie nawiasów klamrowych { } oraz argumentów poleceń typu \\frac{a}{b}.",
      position,
    };
  }

  if (msg.includes("Extra }") || msg.includes("Expected 'EOF', got '}'")) {
    return {
      error: "Nadmiarowa zamykająca klamra } bez pasującego otwarcia {.",
      code: "invalid",
      category: "syntax",
      position,
    };
  }

  if (msg.includes("Double superscript") || msg.includes("Double subscript")) {
    return {
      error: "Podwójny indeks górny (^) lub dolny (_) bez zgrupowania w nawiasach { }.",
      code: "invalid",
      category: "syntax",
      hint: "Zapisz złożone potęgi i indeksy w nawiasach klamrowych, np. x^{2n} lub a_{i,j}.",
      position,
    };
  }

  if (msg.includes("Missing \\right") || msg.includes("Extra \\right")) {
    return {
      error: "Niedomknięta para nawiasów skalowanych \\left ... \\right.",
      code: "invalid",
      category: "syntax",
      hint: "Każde \\left wymaga pasującego \\right (lub \\right. dla pustego domknięcia).",
      position,
    };
  }

  if (msg.includes("Expected 'EOF', got '&'") || msg.includes("Misplaced &")) {
    return {
      error: "Separator kolumn & użyty poza środowiskiem tabelarycznym lub wielowierszowym.",
      code: "invalid",
      category: "syntax",
      hint: "Znak & jest poprawny wewnątrz \\begin{array}, \\begin{aligned}, \\begin{cases} lub macierzy; jako zwykły tekst zapisz \\&.",
      position,
    };
  }

  if (msg.includes("Expected 'EOF', got '\\end'")) {
    return {
      error: "Nadmiarowe zamknięcie \\end{...} bez otwierającego \\begin{...}.",
      code: "invalid",
      category: "syntax",
      position,
    };
  }

  return {
    error: `Niepoprawna składnia LaTeX: ${msg.replace(/^KaTeX parse error:\s*/, "")}`,
    code: "invalid",
    category: "syntax",
    position,
  };
}

export function renderFormula(formula: string, display: boolean, closed = true): FormulaRenderResult {
  if (formula.length > formulaLengthLimit) {
    return {
      error: "Wzór przekracza limit podglądu (4096 znaków).",
      code: "limit",
      category: "limit",
    };
  }
  if (!closed) {
    return {
      error: "Brakuje zamknięcia wzoru.",
      code: "unclosed",
      category: "syntax",
      hint: "Domknij blok matematyczny odpowiednim znacznikiem ($, $$, \\], \\) lub \\end{...}).",
    };
  }
  try {
    return {
      html: katex.renderToString(formula, {
        displayMode: display,
        trust: false,
        throwOnError: true,
        strict: "error",
        maxExpand: 200,
        maxSize: 12,
      }),
    };
  } catch (error) {
    return classifyKatexError(error);
  }
}
