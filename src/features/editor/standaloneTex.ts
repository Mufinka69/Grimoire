import preamble from "./note-preamble.tex?raw";

function activeSource(source: string) {
  return source.split(/\r?\n/).map((line) => {
    let escaped = false;
    for (let index = 0; index < line.length; index += 1) {
      const character = line[index];
      if (character === "%" && !escaped) return line.slice(0, index);
      escaped = character === "\\" && !escaped;
    }
    return line;
  }).join("\n");
}

export function standaloneTex(source: string): string {
  const active = activeSource(source);
  if (/^[ \t]*\\documentclass\s*(?:\[|\{)/m.test(active) ||
    (/^[ \t]*\\begin\s*\{document\}/m.test(active) && /\\end\s*\{document\}/.test(active))) return source;

  return `${preamble}${source}\n\\end{document}\n`;
}

export function sourceLineFromTex(source: string, texLine: number) {
  const offset = standaloneTex(source) === source ? 0 : preamble.split("\n").length - 1;
  const line = texLine - offset;
  return line >= 1 && line <= source.split("\n").length ? line : undefined;
}
