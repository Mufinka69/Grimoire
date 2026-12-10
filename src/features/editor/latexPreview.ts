import katex from "katex";

export const formulaLengthLimit = 4096;
const mathToken = /\\\\|\\\$|(\$\$|\$|\\\[|\\\(|\\begin\{(align\*?|aligned|equation\*?|gather\*?|gathered|multline\*?)\})/g;

export type PreviewBlock =
  | { kind: "text"; source: string }
  | { kind: "math"; source: string; formula: string; display: boolean; closed: boolean };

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

export function previewBlocks(source: string): PreviewBlock[] {
  const tokens = new RegExp(mathToken);
  const blocks: PreviewBlock[] = [];
  let cursor = 0;
  for (let match = tokens.exec(source); match; match = tokens.exec(source)) {
    const [, opener, environment] = match;
    if (!opener) continue;
    if (match.index > cursor) blocks.push({ kind: "text", source: source.slice(cursor, match.index) });
    const closer = environment ? `\\end{${environment}}` : ({ "\\[": "\\]", "\\(": "\\)" }[opener] ?? opener);
    const start = tokens.lastIndex;
    const end = findCloser(source, start, closer);
    const closed = end !== -1;
    cursor = closed ? end + closer.length : source.length;
    const raw = source.slice(match.index, cursor);
    blocks.push({
      kind: "math",
      source: raw,
      formula: environment ? raw : source.slice(start, closed ? end : cursor),
      display: opener !== "$" && opener !== "\\(",
      closed,
    });
    tokens.lastIndex = cursor;
  }
  if (cursor < source.length) blocks.push({ kind: "text", source: source.slice(cursor) });
  return blocks;
}

export function renderFormula(formula: string, display: boolean, closed = true) {
  if (formula.length > formulaLengthLimit) {
    return { error: "Wzór przekracza limit podglądu (4096 znaków).", code: "limit" } as const;
  }
  if (!closed) return { error: "Brakuje zamknięcia wzoru.", code: "unclosed" } as const;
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
    } as const;
  } catch (error) {
    if (error instanceof katex.ParseError && error.message.includes("Undefined control sequence")) {
      return { error: "Nieobsługiwane makro w podglądzie.", code: "unsupportedMacro" } as const;
    }
    return { error: "Nie można wyświetlić tego wzoru.", code: "invalid" } as const;
  }
}
