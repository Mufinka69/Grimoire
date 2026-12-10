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

const conditions = new Map([
  ...["r02", "s03", "s15"].map(id => [id, "Sfotografuj pod kątem około 10°."]),
  ...["r03", "s06"].map(id => [id, "Sfotografuj z lekkim cieniem na części kartki."]),
  ...["r05", "s12"].map(id => [id, "Lekko porusz telefonem podczas robienia zdjęcia."]),
  ...["r08", "s07", "s13", "s16"].map(id => [id, "Zasłoń kropkę i dwie ostatnie litery ostatniego zdania."]),
  ["s11", "Przytnij kadrem końcówkę ostatniego zdania i kropkę."],
]);

const articles = rows.map(([, id, first, formula, last]) => {
  const math = katex.renderToString(formula, { output: "mathml", displayMode: true });
  return `<article><h2>${id}</h2><p>${escapeHtml(first)}</p>${math}<p>${escapeHtml(last)}</p><footer>${conditions.get(id) ?? "Sfotografuj równolegle przy równomiernym oświetleniu."}</footer></article>`;
});

console.log(`<!doctype html>
<html lang="pl">
<meta charset="utf-8">
<title>Karty do przepisania ręcznie</title>
<style>
  body { max-width: 48rem; margin: 2rem auto; padding: 0 1rem; font: 1.15rem/1.5 system-ui; }
  article { break-inside: avoid; border: 1px solid #aaa; padding: 1rem; margin: 0 0 1rem; }
  h2 { font-size: 1rem; margin: 0; }
  footer { margin-top: 1.5rem; border-top: 1px solid #bbb; padding-top: .5rem; font-size: .9rem; }
  math { font-size: 1.3em; }
</style>
<h1>Karty do przepisania ręcznie</h1>
<p>Na każdej kartce przepisz dwie linie tekstu i wzór pomiędzy nimi. Zachowaj wszystkie błędy i przekreślenia. Identyfikator karty wpisz w nazwie zdjęcia, poza kadrem. Instrukcja pod kreską dotyczy fotografowania.</p>
${articles.join("\n")}
</html>`);
