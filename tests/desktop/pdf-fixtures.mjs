const ascii = new TextEncoder();

// Write valid byte offsets directly so offsets remain exact for binary streams.
export function makePdf(pageCount, { imageBytes = 0, text = true, multiline = false } = {}) {
  const pieces = [];
  const offsets = [0];
  let length = 0;
  function bytes(piece) {
    pieces.push(piece);
    length += piece.byteLength;
  }
  function line(text) {
    bytes(ascii.encode(`${text}\n`));
  }
  function object(id, value, stream) {
    offsets[id] = length;
    line(`${id} 0 obj`);
    line(value);
    if (stream) {
      line("stream");
      bytes(stream);
      line("\nendstream");
    }
    line("endobj");
  }

  line("%PDF-1.7");
  bytes(Uint8Array.of(37, 226, 227, 207, 211, 10));
  object(1, "<< /Type /Catalog /Pages 2 0 R >>");
  // Group leaves so resolving the last page does not have to inspect all
  // 500 page dictionaries interleaved with large images.
  const groupSize = 16;
  const groupCount = Math.ceil(pageCount / groupSize);
  const groupId = (index) => 4 + index;
  const pageId = (index) => 4 + groupCount + index * 3;
  const rootKids = Array.from({ length: groupCount }, (_, index) => `${groupId(index)} 0 R`);
  object(2, `<< /Type /Pages /Count ${pageCount} /Kids [${rootKids.join(" ")}] >>`);
  for (let group = 0; group < groupCount; group++) {
    const first = group * groupSize;
    const count = Math.min(groupSize, pageCount - first);
    const leaves = Array.from({ length: count }, (_, index) => `${pageId(first + index)} 0 R`);
    object(groupId(group), `<< /Type /Pages /Parent 2 0 R /Count ${count} /Kids [${leaves.join(" ")}] >>`);
  }
  object(3, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [128 /lslash 129 /cacute] >> >>");

  const image = new Uint8Array(imageBytes).fill(160);
  for (let index = 0; index < pageCount; index++) {
    const id = pageId(index);
    const hasImage = imageBytes > 0 && (index > 0 || !text);
    const resources = `/Font << /F1 3 0 R >> ${hasImage ? `/XObject << /Im1 ${id + 2} 0 R >>` : ""}`;
    object(id, `<< /Type /Page /Parent ${groupId(Math.floor(index / groupSize))} 0 R /MediaBox [0 0 300 400] /Resources << ${resources} >> /Contents ${id + 1} 0 R >>`);
    const pageText = index === 0 ? "ca\\200ka wzorcowa" : "matematyka";
    const content = ascii.encode([
      text ? `BT /F1 20 Tf 25 300 Td (${pageText} ${index + 1}) Tj ET` : "",
      text && multiline ? "BT /F1 18 Tf 25 267 Td (Drugi wiersz zaznaczenia) Tj ET" : "",
      text && multiline ? [
        "0.13 0.32 0.25 rg BT /F1 23 Tf 25 347 Td (Geometria analityczna) Tj ET",
        "0.74 0.81 0.76 RG 1 w 25 332 m 275 332 l S",
        "0.15 0.19 0.17 rg BT /F1 15 Tf 25 218 Td (Parabola i pole pod wykresem) Tj ET",
        "0.24 0.46 0.35 RG 0.67 0.81 0.71 rg 45 67 m 237 67 l 173 69 102 73 58 160 c h B",
        "0.30 0.41 0.35 RG 45 58 m 45 177 l 42 173 m 45 177 l 48 173 l S",
        "45 67 m 247 67 l 243 70 m 247 67 l 243 64 l S",
        "0.15 0.19 0.17 rg BT /F1 10 Tf 250 64 Td (x) Tj ET BT /F1 10 Tf 43 184 Td (y) Tj ET",
        "BT /F1 10 Tf 25 30 Td (MathNotes / Korpus testowy PDF) Tj ET",
      ].join("\n") : "",
      hasImage ? "q 200 0 0 200 25 25 cm /Im1 Do Q" : "",
    ].filter(Boolean).join("\n"));
    object(id + 1, `<< /Length ${content.length} >>`, content);
    if (hasImage) {
      object(id + 2, `<< /Type /XObject /Subtype /Image /Width 256 /Height ${imageBytes / 256} /ColorSpace /DeviceGray /BitsPerComponent 8 /Length ${imageBytes} >>`, image);
    }
  }

  const xref = length;
  line(`xref\n0 ${offsets.length}\n0000000000 65535 f `);
  for (let id = 1; id < offsets.length; id++) {
    const at = offsets[id];
    line(at === undefined ? "0000000000 00000 f " : `${String(at).padStart(10, "0")} 00000 n `);
  }
  line(`trailer\n<< /Size ${offsets.length} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF`);
  return new Blob(pieces, { type: "application/pdf" });
}
