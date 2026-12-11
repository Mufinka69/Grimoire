import type { OcrImageSource } from "../../platform/contracts/ocr";

export const MAX_IMAGE_BYTES = 8 * 1024 * 1024;
const MAX_IMAGE_PIXELS = 16_000_000;
const MAX_IMAGE_SIDE = 8192;
const MAX_PREVIEW_SIDE = 1440;
const PNG_SIGNATURE = [137, 80, 78, 71, 13, 10, 26, 10];

interface ImageHeader {
  mediaType: OcrImageSource["mediaType"];
  width: number;
  height: number;
  parts: Uint8Array<ArrayBuffer>[];
}

function invalidImage(): never {
  throw new Error("Nie można otworzyć obrazu. Wybierz zwykły plik PNG lub JPEG.");
}

function checkDimensions(width: number, height: number) {
  if (!width || !height || width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE || width * height > MAX_IMAGE_PIXELS) {
    throw new Error("Obraz przekracza dozwolone wymiary (8192 pikseli na bok i 16 mln pikseli łącznie).");
  }
}

function pngHeader(bytes: Uint8Array<ArrayBuffer>): ImageHeader {
  if (bytes.length < 33) return invalidImage();
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (view.getUint32(8) !== 13 || view.getUint32(12) !== 0x49484452) return invalidImage();
  const width = view.getUint32(16);
  const height = view.getUint32(20);
  checkDimensions(width, height);

  // Keep the chunks needed to decode the pixels. Compressed metadata and
  // animation never reach the decoder.
  const parts = [bytes.subarray(0, 33)];
  let offset = 33;
  let hasPixels = false;
  for (let chunks = 0; chunks < 4096 && offset + 12 <= bytes.length; chunks++) {
    const length = view.getUint32(offset);
    const kind = view.getUint32(offset + 4);
    const end = offset + length + 12;
    if (end > bytes.length) break;
    if (kind === 0x49454e44) {
      if (length || !hasPixels || end !== bytes.length) break;
      parts.push(bytes.subarray(offset, end));
      return { mediaType: "image/png", width, height, parts };
    }
    if (kind === 0x6163544c || kind === 0x6663544c || kind === 0x66644154) {
      throw new Error("Wybierz nieruchomy obraz. Animowany PNG jest niedostępny w tym widoku.");
    }
    const pixels = kind === 0x49444154;
    if (pixels || kind === 0x504c5445 || kind === 0x74524e53) parts.push(bytes.subarray(offset, end));
    else if ((bytes[offset + 4] & 32) === 0) return invalidImage();
    hasPixels ||= pixels;
    offset = end;
  }
  return invalidImage();
}

function jpegHeader(bytes: Uint8Array<ArrayBuffer>): ImageHeader {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let width = 0;
  let height = 0;
  let offset = 2;
  while (offset + 3 < bytes.length && bytes[offset] === 255) {
    do { offset++; } while (bytes[offset] === 255);
    const marker = bytes[offset++];
    if (offset + 2 > bytes.length || marker === 0 || marker === 216 || marker === 217) break;
    const length = view.getUint16(offset);
    if (length < 2 || offset + length > bytes.length) break;
    if (marker === 218 && width && height) return { mediaType: "image/jpeg", width, height, parts: [bytes] };
    if (marker === 192 || marker === 193 || marker === 194) {
      if (width || length < 8) break;
      width = view.getUint16(offset + 5);
      height = view.getUint16(offset + 3);
      checkDimensions(width, height);
    }
    offset += length;
  }
  return invalidImage();
}

export function readImageHeader(bytes: Uint8Array<ArrayBuffer>): ImageHeader {
  if (bytes.byteLength > MAX_IMAGE_BYTES) throw new Error("Plik zdjęcia przekracza limit 8 MiB.");
  if (PNG_SIGNATURE.every((byte, index) => byte === bytes[index])) return pngHeader(bytes);
  if (bytes[0] === 255 && bytes[1] === 216) return jpegHeader(bytes);
  return invalidImage();
}

export async function inspectLocalImage(file: File, signal: AbortSignal) {
  if (file.size > MAX_IMAGE_BYTES) throw new Error("Plik zdjęcia przekracza limit 8 MiB.");
  signal.throwIfAborted();
  const bytes = await file.arrayBuffer();
  signal.throwIfAborted();
  const header = readImageHeader(new Uint8Array(bytes));
  const digest = await crypto.subtle.digest("SHA-256", bytes);
  signal.throwIfAborted();
  const bitmap = await createImageBitmap(new Blob(header.parts, { type: header.mediaType }));
  try {
    signal.throwIfAborted();
    checkDimensions(bitmap.width, bitmap.height);
    const scale = Math.min(1, MAX_PREVIEW_SIDE / Math.max(bitmap.width, bitmap.height));
    const preview = document.createElement("canvas");
    preview.width = Math.max(1, Math.round(bitmap.width * scale));
    preview.height = Math.max(1, Math.round(bitmap.height * scale));
    const context = preview.getContext("2d");
    if (!context) throw new Error("Nie można wyświetlić zdjęcia w tym oknie.");
    context.drawImage(bitmap, 0, 0, preview.width, preview.height);
    const sha256 = Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
    const source: OcrImageSource = {
      sha256, mediaType: header.mediaType, width: bitmap.width, height: bitmap.height, byteLength: bytes.byteLength,
    };
    return { source, preview, name: file.name };
  } finally {
    bitmap.close();
  }
}
