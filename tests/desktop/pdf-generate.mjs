import { createWriteStream } from "node:fs";
import { mkdir } from "node:fs/promises";
import { join } from "node:path";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import { makePdf } from "./pdf-fixtures.mjs";

const directory = process.argv[2];
if (!directory) throw new Error("Podaj katalog dla próbek PDF.");
const mode = process.argv[3];
if (mode !== undefined && mode !== "--reader") throw new Error("Nieznany tryb generowania próbek PDF.");
await mkdir(directory, { recursive: true });
const fixtures = mode === "--reader" ? [
  ["Duza ksiazka.pdf", makePdf(500, { imageBytes: 210176 })],
  ["Geometria.pdf", makePdf(17, { multiline: true })],
  ["Skan.pdf", makePdf(1, { imageBytes: 65536, text: false })],
] : [
  ["ksiazka.pdf", makePdf(500, { imageBytes: 210176 })],
  ["skan.pdf", makePdf(1, { imageBytes: 65536, text: false })],
];
for (const [file, pdf] of fixtures) {
  const path = join(directory, file);
  await pipeline(Readable.fromWeb(pdf.stream()), createWriteStream(path));
  console.log(`${path} (${pdf.size} B)`);
}
