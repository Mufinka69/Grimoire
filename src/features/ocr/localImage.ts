import type { OcrImageSource, OcrPixelRect, OcrRotation } from "../../platform/contracts/ocr";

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
  exifOrientation: number;
  hadAncillaryChunks: boolean;
}

export interface InspectedLocalImage {
  readonly source: OcrImageSource;
  readonly preview: HTMLCanvasElement;
  readonly name: string;
  readonly originalSource: OcrImageSource;
  readonly originalPreview: HTMLCanvasElement;
  readonly originalBlob: Blob;
  readonly originalBase64: string;
  readonly originalHadMetadata: boolean;
  readonly preparedBase64: string;
  readonly preparedByNative: boolean;
  readonly rotation: OcrRotation;
  readonly crop?: OcrPixelRect;
}

export function bytesToBase64(bytes: Uint8Array): string {
  let binary = "";
  const step = 0x8000;
  for (let i = 0; i < bytes.length; i += step) {
    binary += String.fromCharCode(...bytes.subarray(i, i + step));
  }
  return btoa(binary);
}

export function base64ToBytes(b64: string): Uint8Array<ArrayBuffer> {
  const binary = atob(b64);
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    out[i] = binary.charCodeAt(i);
  }
  return out;
}

export async function renderPreparedBase64Preview(
  mediaType: OcrImageSource["mediaType"],
  preparedBase64: string,
  signal: AbortSignal,
): Promise<HTMLCanvasElement> {
  signal.throwIfAborted();
  const bytes = base64ToBytes(preparedBase64);
  const bitmap = await createImageBitmap(new Blob([bytes], { type: mediaType }));
  try {
    signal.throwIfAborted();
    checkDimensions(bitmap.width, bitmap.height);
    return makePreviewCanvas(bitmap, bitmap.width, bitmap.height);
  } finally {
    bitmap.close();
  }
}

function invalidImage(): never {
  throw new Error("Nie można otworzyć obrazu. Wybierz zwykły plik PNG, WebP lub JPEG.");
}

function checkDimensions(width: number, height: number) {
  if (!width || !height || width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE || width * height > MAX_IMAGE_PIXELS) {
    throw new Error("Obraz przekracza dozwolone wymiary (8192 pikseli na bok i 16 mln pikseli łącznie).");
  }
}

async function sha256Hex(buffer: ArrayBuffer): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", buffer);
  return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function parseTiffOrientation(bytes: Uint8Array, start: number, len: number): number | undefined {
  if (len < 8 || start + len > bytes.length) return undefined;
  const little = bytes[start] === 0x49 && bytes[start + 1] === 0x49;
  const big = bytes[start] === 0x4d && bytes[start + 1] === 0x4d;
  if (!little && !big) return undefined;
  const view = new DataView(bytes.buffer, bytes.byteOffset + start, len);
  if (view.getUint16(2, little) !== 42) return undefined;
  const ifd0 = view.getUint32(4, little);
  if (ifd0 + 2 > len) return undefined;
  const count = Math.min(128, view.getUint16(ifd0, little));
  for (let idx = 0; idx < count; idx++) {
    const entry = ifd0 + 2 + idx * 12;
    if (entry + 12 > len) return undefined;
    if (view.getUint16(entry, little) === 0x0112) {
      const ty = view.getUint16(entry + 2, little);
      const valCount = view.getUint32(entry + 4, little);
      if (ty === 3 && valCount >= 1) {
        const orientation = view.getUint16(entry + 8, little);
        if (orientation >= 1 && orientation <= 8) return orientation;
      }
      return undefined;
    }
  }
  return undefined;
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
  let hadAncillaryChunks = false;
  for (let chunks = 0; chunks < 4096 && offset + 12 <= bytes.length; chunks++) {
    const length = view.getUint32(offset);
    const kind = view.getUint32(offset + 4);
    const end = offset + length + 12;
    if (end > bytes.length) break;
    if (kind === 0x49454e44) {
      if (length || !hasPixels || end !== bytes.length) break;
      parts.push(bytes.subarray(offset, end));
      return { mediaType: "image/png", width, height, parts, exifOrientation: 1, hadAncillaryChunks };
    }
    if (kind === 0x6163544c || kind === 0x6663544c || kind === 0x66644154) {
      throw new Error("Wybierz nieruchomy obraz. Animowany PNG jest niedostępny w tym widoku.");
    }
    const pixels = kind === 0x49444154;
    if (pixels || kind === 0x504c5445 || kind === 0x74524e53) parts.push(bytes.subarray(offset, end));
    else if ((bytes[offset + 4] & 32) === 0) return invalidImage();
    else hadAncillaryChunks = true;
    hasPixels ||= pixels;
    offset = end;
  }
  return invalidImage();
}

function jpegHeader(bytes: Uint8Array<ArrayBuffer>): ImageHeader {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let width = 0;
  let height = 0;
  let exifOrientation = 1;
  let offset = 2;
  while (offset + 3 < bytes.length && bytes[offset] === 255) {
    do { offset++; } while (bytes[offset] === 255);
    const marker = bytes[offset++];
    if (offset + 2 > bytes.length || marker === 0 || marker === 216 || marker === 217) break;
    const length = view.getUint16(offset);
    if (length < 2 || offset + length > bytes.length) break;
    if (marker === 0xe1 && exifOrientation === 1 && length > 8) {
      if (
        bytes[offset + 2] === 0x45 && bytes[offset + 3] === 0x78 &&
        bytes[offset + 4] === 0x69 && bytes[offset + 5] === 0x66 &&
        bytes[offset + 6] === 0x00 && bytes[offset + 7] === 0x00
      ) {
        exifOrientation = parseTiffOrientation(bytes, offset + 8, length - 8) ?? 1;
      }
    }
    if (marker === 218 && width && height) {
      return { mediaType: "image/jpeg", width, height, parts: [bytes], exifOrientation, hadAncillaryChunks: true };
    }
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

function webpHeader(bytes: Uint8Array<ArrayBuffer>): ImageHeader {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const tag = (i: number) => String.fromCharCode(...bytes.subarray(i, i + 4));
  if (bytes.length < 20 || tag(8) !== "WEBP" || view.getUint32(4, true) !== bytes.length - 8) return invalidImage();
  let width = 0, height = 0, exifOrientation = 1;
  let frame = false;
  let offset = 12;
  for (let i = 0; i < 4096 && offset + 8 <= bytes.length; i++) {
    const kind = tag(offset);
    const length = view.getUint32(offset + 4, true);
    const start = offset + 8;
    offset = start + length + (length % 2);
    if (offset > bytes.length) return invalidImage();
    if (kind === "VP8X" && i === 0 && length === 10 && !(bytes[start] & 2)) {
      width = 1 + (view.getUint32(start + 4, true) & 0xffffff);
      height = 1 + (view.getUint32(start + 6, true) >>> 8);
      checkDimensions(width, height);
      continue;
    }
    if (i && ["EXIF", "XMP ", "ICCP", "ALPH"].includes(kind)) {
      if (kind === "EXIF") {
        const skip = tag(start) === "Exif" ? 6 : 0;
        exifOrientation = parseTiffOrientation(bytes, start + skip, length - skip) ?? 1;
      }
      continue;
    }
    if (frame || (!i && offset !== bytes.length)) return invalidImage();
    let w, h;
    if (kind === "VP8 " && length >= 10) {
      w = view.getUint16(start + 6, true) & 0x3fff;
      h = view.getUint16(start + 8, true) & 0x3fff;
    } else if (kind === "VP8L" && length >= 5 && bytes[start] === 47) {
      const bits = view.getUint32(start + 1, true);
      w = 1 + (bits & 0x3fff);
      h = 1 + ((bits >>> 14) & 0x3fff);
    } else return invalidImage();
    checkDimensions(w, h);
    if (width && (width !== w || height !== h)) return invalidImage();
    width = w;
    height = h;
    frame = true;
  }
  if (!frame || offset !== bytes.length) return invalidImage();
  return { mediaType: "image/webp", width, height, parts: [bytes], exifOrientation, hadAncillaryChunks: true };
}

export function readImageHeader(bytes: Uint8Array<ArrayBuffer>): ImageHeader {
  if (bytes.byteLength > MAX_IMAGE_BYTES) throw new Error("Plik zdjęcia przekracza limit 8 MiB.");
  if (String.fromCharCode(...bytes.subarray(0, 4)) === "RIFF") return webpHeader(bytes);
  if (PNG_SIGNATURE.every((byte, index) => byte === bytes[index])) return pngHeader(bytes);
  if (bytes[0] === 255 && bytes[1] === 216) return jpegHeader(bytes);
  return invalidImage();
}

function makePreviewCanvas(source: CanvasImageSource, width: number, height: number): HTMLCanvasElement {
  const scale = Math.min(1, MAX_PREVIEW_SIDE / Math.max(width, height));
  const preview = document.createElement("canvas");
  preview.width = Math.max(1, Math.round(width * scale));
  preview.height = Math.max(1, Math.round(height * scale));
  const context = preview.getContext("2d");
  if (!context) throw new Error("Nie można wyświetlić zdjęcia w tym oknie.");
  context.drawImage(source, 0, 0, preview.width, preview.height);
  return preview;
}

export async function inspectLocalImage(file: File, signal: AbortSignal): Promise<InspectedLocalImage> {
  if (file.size > MAX_IMAGE_BYTES) throw new Error("Plik zdjęcia przekracza limit 8 MiB.");
  signal.throwIfAborted();
  const bytes = await file.arrayBuffer();
  signal.throwIfAborted();
  const rawView = new Uint8Array(bytes);
  const header = readImageHeader(rawView);
  const sha256 = await sha256Hex(bytes);
  signal.throwIfAborted();
  const originalBase64 = bytesToBase64(rawView);
  const originalBlob = new Blob(header.parts, { type: header.mediaType });
  const bitmap = await createImageBitmap(originalBlob);
  try {
    signal.throwIfAborted();
    checkDimensions(bitmap.width, bitmap.height);
    const preview = makePreviewCanvas(bitmap, bitmap.width, bitmap.height);
    const source: OcrImageSource = {
      sha256,
      mediaType: header.mediaType,
      width: bitmap.width,
      height: bitmap.height,
      byteLength: bytes.byteLength,
      exifOrientationApplied: header.exifOrientation,
    };
    return {
      source,
      preview,
      name: file.name,
      originalSource: source,
      originalPreview: preview,
      originalBlob,
      originalBase64,
      originalHadMetadata: header.hadAncillaryChunks,
      preparedBase64: originalBase64,
      preparedByNative: false,
      rotation: 0,
      crop: undefined,
    };
  } finally {
    bitmap.close();
  }
}

export async function prepareLocalTransform(
  image: InspectedLocalImage,
  rotation: OcrRotation,
  crop: OcrPixelRect | undefined,
  signal: AbortSignal,
): Promise<InspectedLocalImage> {
  signal.throwIfAborted();
  // Never bypass metadata stripping for JPEGs or PNGs containing ancillary chunks.
  if (rotation === 0 && !crop && image.originalSource.mediaType === "image/png" && !image.originalHadMetadata) {
    return {
      ...image,
      source: image.originalSource,
      preview: image.originalPreview,
      preparedBase64: image.originalBase64,
      preparedByNative: false,
      rotation: 0,
      crop: undefined,
    };
  }

  const bitmap = await createImageBitmap(image.originalBlob);
  try {
    signal.throwIfAborted();
    const rotW = rotation === 90 || rotation === 270 ? bitmap.height : bitmap.width;
    const rotH = rotation === 90 || rotation === 270 ? bitmap.width : bitmap.height;
    checkDimensions(rotW, rotH);

    const rotated = document.createElement("canvas");
    rotated.width = rotW;
    rotated.height = rotH;
    const rctx = rotated.getContext("2d");
    if (!rctx) throw new Error("Nie można przetworzyć obrazu w tym oknie.");
    rctx.translate(rotW / 2, rotH / 2);
    rctx.rotate((rotation * Math.PI) / 180);
    rctx.drawImage(bitmap, -bitmap.width / 2, -bitmap.height / 2);

    let outCanvas = rotated;
    let outW = rotW;
    let outH = rotH;

    if (crop) {
      const x = Math.trunc(crop.x);
      const y = Math.trunc(crop.y);
      const w = Math.trunc(crop.width);
      const h = Math.trunc(crop.height);
      if (x < 0 || y < 0 || w <= 0 || h <= 0 || x + w > rotW || y + h > rotH) {
        throw new Error(`Kadr wykracza poza wymiary obróconego obrazu (${rotW} × ${rotH}).`);
      }
      checkDimensions(w, h);
      const cropped = document.createElement("canvas");
      cropped.width = w;
      cropped.height = h;
      const cctx = cropped.getContext("2d");
      if (!cctx) throw new Error("Nie można wykadrować obrazu w tym oknie.");
      cctx.drawImage(rotated, x, y, w, h, 0, 0, w, h);
      outCanvas = cropped;
      outW = w;
      outH = h;
    }

    signal.throwIfAborted();
    const blob = await new Promise<Blob | null>((resolve) => outCanvas.toBlob(resolve, "image/png"));
    if (!blob) throw new Error("Nie można zakodować przygotowanego obrazu PNG.");
    const pngBytes = await blob.arrayBuffer();
    if (pngBytes.byteLength === 0 || pngBytes.byteLength > MAX_IMAGE_BYTES) {
      throw new Error("Przygotowany obraz przekracza limit 8 MiB.");
    }
    signal.throwIfAborted();
    const preparedBase64 = bytesToBase64(new Uint8Array(pngBytes));
    const sha256 = await sha256Hex(pngBytes);
    const preview = makePreviewCanvas(outCanvas, outW, outH);
    const source: OcrImageSource = {
      sha256,
      mediaType: "image/png",
      width: outW,
      height: outH,
      byteLength: pngBytes.byteLength,
      exifOrientationApplied: image.originalSource.exifOrientationApplied,
    };
    return {
      ...image,
      source,
      preview,
      preparedBase64,
      preparedByNative: false,
      rotation,
      crop,
    };
  } finally {
    bitmap.close();
  }
}
