import { readFile } from "node:fs/promises";
import katex from "katex";

const cards = await readFile(new URL("../../docs/OCR_CARDS.md", import.meta.url), "utf8");
const rows = [...cards.matchAll(/^\| ([rs]\d\d) \| (.*?) \| `(.*?)` \| (.*?) \|$/gm)];
if (rows.length !== 24 || new Set(rows.map(([, id]) => id)).size !== 24) {
  throw new Error("Oczekiwano 24 różnych kart OCR w docs/OCR_CARDS.md.");
}

function escapeHtml(text) {
  return text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

const articles = rows.map(([, id, first, formula, last]) => {
  const math = katex.renderToString(formula, { output: "mathml", displayMode: true });
  return `<article><h2>${id}</h2><p>${escapeHtml(first)}</p>${math}<p>${escapeHtml(last)}</p></article>`;
});

console.log(`<!doctype html>
<html lang="pl">
<meta charset="utf-8">
<title>Karty do przepisania ręcznie</title>
<style>
  body { max-width: 48rem; margin: 2rem auto; padding: 0 1rem; font: 1.15rem/1.5 system-ui; }
  article { break-inside: avoid; border: 1px solid #aaa; padding: 1rem; margin: 0 0 1rem; }
  h2 { font-size: 1rem; margin: 0; }
  math { font-size: 1.3em; }
</style>
<h1>Karty do przepisania ręcznie</h1>
${articles.join("\n")}
</html>`);
