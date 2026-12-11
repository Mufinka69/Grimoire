import { createWriteStream } from "node:fs";
import { mkdir } from "node:fs/promises";
import { join } from "node:path";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import { makePdf } from "../desktop/pdf-fixtures.mjs";

const directory = process.argv[2];
if (!directory) throw new Error("Podaj katalog dla próbek czytnika PDF.");
await mkdir(directory, { recursive: true });
for (const [file, pdf] of [
  ["Geometria.pdf", makePdf(17, { multiline: true })],
  ["Duza ksiazka.pdf", makePdf(500, { imageBytes: 210176 })],
  ["Skan.pdf", makePdf(1, { imageBytes: 65536, text: false })],
]) {
  const path = join(directory, file);
  await pipeline(Readable.fromWeb(pdf.stream()), createWriteStream(path));
  console.log(`${file}: ${pdf.size} B`);
}
