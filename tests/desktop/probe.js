import { Channel, invoke } from "@tauri-apps/api/core";

const report = document.querySelector("#result");
const log = (line) => { report.textContent += `\n${line}`; };
const assert = (condition, message) => { if (!condition) throw new Error(message); };

async function eventually(predicate, message) {
  const until = performance.now() + 5500;
  while (performance.now() < until) {
    if (predicate()) return;
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
  throw new Error(message);
}

async function checkT02() {
  const items = await invoke("library_list");
  assert(items.some((item) => item.title === "Granice ciągów"), "library_list");
  log("OK library_list");

  const denied = await invoke("ipc_probe_denied").then(() => "", String);
  assert(denied.includes("not allowed"), `ACL: ${denied}`);
  log("OK odmowa ipc_probe_denied");

  let blockedImage = false;
  document.addEventListener("securitypolicyviolation", (event) => {
    if (event.effectiveDirective === "img-src" && event.blockedURI.startsWith("http://127.0.0.1:19424")) {
      blockedImage = true;
    }
  });
  const remoteImage = new Image();
  remoteImage.src = "http://127.0.0.1:19424/probe.svg";
  document.body.append(remoteImage);
  await eventually(() => blockedImage, "Brak zdarzenia odmowy img-src");
  assert(remoteImage.naturalWidth === 0, "Wczytano zasób spoza paczki");
  log("OK CSP img-src odrzuciło zasób HTTP");
}

async function checkT05() {
  const firstStream = [];
  const queued = await invoke("job_start_demo", { onEvent: new Channel((state) => firstStream.push(state)) });
  await eventually(() => firstStream.some((state) => state.completedSteps > 0), "Brak postępu");

  const reconnected = [];
  const snapshot = await invoke("job_attach", { jobId: queued.jobId, onEvent: new Channel((state) => reconnected.push(state)) });
  assert(snapshot.jobId === queued.jobId && snapshot.sequence > queued.sequence, "Brak aktualnej migawki po podłączeniu");
  await eventually(() => reconnected.some((state) => state.sequence > snapshot.sequence), "Brak postępu po podłączeniu");
  const cancelled = await invoke("job_cancel", { jobId: queued.jobId });
  assert(cancelled.status === "cancelled", "Zadanie nie przyjęło anulowania");
  await eventually(() => reconnected.filter((state) => state.status === "cancelled").length > 0, "Brak końca na kanale");
  const repeated = await invoke("job_cancel", { jobId: queued.jobId });
  assert(repeated.sequence === cancelled.sequence && repeated.status === cancelled.status, "Powtórne anulowanie zmieniło wynik");
  assert(reconnected.every((state, index) => state.jobId === queued.jobId &&
    (index === 0 || state.sequence > reconnected[index - 1].sequence)), "Zdarzenia przyszły poza kolejnością");
  assert(reconnected.filter((state) => state.status === "cancelled").length === 1, "Powtórzono zdarzenie końcowe");
  log("OK kanał, migawka, anulowanie, jeden stan końcowy");
}

function crc32(bytes) {
  let crc = 0xffffffff;
  for (let i = 0; i < bytes.length; i++) {
    crc ^= bytes[i];
    for (let j = 0; j < 8; j++) {
      crc = (crc & 1) ? (0xedb88320 ^ (crc >>> 1)) : (crc >>> 1);
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function injectPngTextChunk(pngBytes, keyword, value) {
  // Insert a CRC-valid tEXt metadata chunk directly before the trailing IEND chunk (last 12 bytes).
  const enc = new TextEncoder();
  const keyBytes = enc.encode(keyword);
  const valBytes = enc.encode(value);
  const data = new Uint8Array(keyBytes.length + 1 + valBytes.length);
  data.set(keyBytes, 0);
  data[keyBytes.length] = 0;
  data.set(valBytes, keyBytes.length + 1);
  const chunk = new Uint8Array(12 + data.length);
  const view = new DataView(chunk.buffer);
  view.setUint32(0, data.length);
  chunk.set([0x74, 0x45, 0x58, 0x74], 4); // "tEXt"
  chunk.set(data, 8);
  view.setUint32(8 + data.length, crc32(chunk.subarray(4, 8 + data.length)));
  const out = new Uint8Array(pngBytes.length + chunk.length);
  out.set(pngBytes.subarray(0, pngBytes.length - 12), 0);
  out.set(chunk, pngBytes.length - 12);
  out.set(pngBytes.subarray(pngBytes.length - 12), pngBytes.length - 12 + chunk.length);
  return out;
}

function bytesToBase64(bytes) {
  let bin = "";
  for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
  return btoa(bin);
}

function base64ToBytes(b64) {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

async function checkOcrNativeIpc() {
  const catalog = await invoke("ai_ocr_catalog");
  assert(catalog.some((m) => m.providerId === "openai" && m.liveEnabled), "catalog openai");
  assert(catalog.some((m) => m.providerId === "anthropic" && m.liveEnabled), "catalog anthropic");
  assert(catalog.some((m) => m.providerId === "gemini" && m.liveEnabled), "catalog gemini");
  assert(catalog.some((m) => m.providerId === "ollama" && m.execution === "local" && !m.modelVersion), "catalog ollama unverified");

  const canvas = document.createElement("canvas");
  canvas.width = 30;
  canvas.height = 20;
  const ctx = canvas.getContext("2d");
  ctx.fillStyle = "#2244cc";
  ctx.fillRect(0, 0, 30, 20);
  const dataBase64 = canvas.toDataURL("image/png").split(",")[1];

  // R13: Untransformed PNG containing a valid tEXt metadata chunk must still be decoded,
  // stripped of metadata, and re-encoded cleanly by native ai_ocr_prepare.
  const pngWithMeta = injectPngTextChunk(base64ToBytes(dataBase64), "Author", "PrivateUserR13");
  const rawMetaLatin1 = new TextDecoder("latin1").decode(pngWithMeta);
  assert(rawMetaLatin1.includes("tEXt") && rawMetaLatin1.includes("PrivateUserR13"), "raw PNG carries tEXt metadata");
  const rawDigestBuf = await crypto.subtle.digest("SHA-256", pngWithMeta);
  const rawSha256 = Array.from(new Uint8Array(rawDigestBuf), (b) => b.toString(16).padStart(2, "0")).join("");

  const sanitizedPng = await invoke("ai_ocr_prepare", {
    input: {
      mediaType: "image/png",
      dataBase64: bytesToBase64(pngWithMeta),
      rotation: 0,
    },
  });
  assert(sanitizedPng.width === 30 && sanitizedPng.height === 20, `R13 dims: ${sanitizedPng.width}x${sanitizedPng.height}`);
  assert(sanitizedPng.sha256 !== rawSha256, "R13 prepared SHA-256 must differ from raw metadata PNG");
  const sanitizedLatin1 = new TextDecoder("latin1").decode(base64ToBytes(sanitizedPng.previewBase64));
  assert(!sanitizedLatin1.includes("tEXt") && !sanitizedLatin1.includes("PrivateUserR13"), "R13 metadata must be stripped from untransformed PNG");

  const prepared = await invoke("ai_ocr_prepare", {
    input: {
      mediaType: "image/png",
      dataBase64,
      rotation: 90,
      crop: { x: 2, y: 4, width: 16, height: 12 },
    },
  });
  assert(prepared.width === 16 && prepared.height === 12, `prepare dims: ${prepared.width}x${prepared.height}`);
  assert(prepared.sha256.length === 64, "prepare sha256");

  const budget = await invoke("ai_ocr_cloud_budget");
  assert(budget.sessionBudgetMicrousd === 0 && budget.requestBudgetMicrousd === 0, "zero cloud budget");
  const manifest = await invoke("ai_ocr_cloud_prepare_manifest", { input: {
    providerId: "openai", recipientId: "api.openai.com", modelId: "gpt-6.2-sol",
    mediaType: prepared.mediaType, width: prepared.width, height: prepared.height,
    preparedBase64: prepared.previewBase64, outputCap: 500,
  } });
  assert(manifest.imageSha256 === prepared.sha256 && manifest.reservedMicrousd > 0, "cloud sealed image");
  let blocked = false;
  try {
    await invoke("ai_ocr_cloud_run", { input: { attemptId: manifest.attemptId, manifestHash: manifest.manifestHash, confirmedByUser: true } });
  } catch (error) { blocked = error.code === "budget"; }
  assert(blocked, "cloud zero budget blocked");
  assert(await invoke("ai_ocr_cloud_cancel", { attemptId: manifest.attemptId }), "cloud pending cancelled");

  const estOpenAi = await invoke("ai_ocr_estimate", {
    input: {
      providerId: "openai",
      recipientId: "api.openai.com",
      modelId: "gpt-6.2-sol",
      mediaType: prepared.mediaType,
      width: prepared.width,
      height: prepared.height,
      preparedBase64: prepared.previewBase64,
      outputCap: 500,
    },
  });
  assert(estOpenAi.imageUnits === 2 && estOpenAi.costEstimateMicrousd > 0, "estimate openai");

  const estGemini = await invoke("ai_ocr_estimate", {
    input: {
      providerId: "gemini",
      recipientId: "generativelanguage.googleapis.com",
      modelId: "gemini-3.8-flash",
      mediaType: prepared.mediaType,
      width: prepared.width,
      height: prepared.height,
      preparedBase64: prepared.previewBase64,
      outputCap: 500,
    },
  });
  assert(estGemini.imageUnits === 1120 && estGemini.costEstimateMicrousd > 0, "estimate gemini");

  const estOllama = await invoke("ai_ocr_estimate", {
    input: {
      providerId: "ollama",
      recipientId: "127.0.0.1",
      modelId: "qwen2.5vl:7b",
      mediaType: prepared.mediaType,
      width: prepared.width,
      height: prepared.height,
      preparedBase64: prepared.previewBase64,
      outputCap: 500,
    },
  });
  assert(estOllama.costEstimateMicrousd === 0 && estOllama.budgetDebitMicrousd === 0, "estimate ollama");

  const textRejected = await invoke("ai_ocr_estimate", {
    input: {
      providerId: "deterministic",
      recipientId: "local-test-fixture",
      modelId: "scripted-text-v1",
      mediaType: prepared.mediaType,
      width: prepared.width,
      height: prepared.height,
      preparedBase64: prepared.previewBase64,
      outputCap: 500,
    },
  }).then(() => "", (err) => err?.code ?? String(err));
  assert(textRejected === "unsupportedImage", `text-only estimate: ${textRejected}`);

  const unapprovedOllama = await invoke("ai_ocr_ollama_run", {
    input: {
      attemptId: "00000000-0000-0000-0000-000000000000",
      manifestHash: "0".repeat(64),
      confirmedByUser: false,
    },
  }).then(() => "", (err) => err?.code ?? String(err));
  assert(unapprovedOllama === "unapproved", `unapproved ollama run: ${unapprovedOllama}`);

  const unverifiedManifest = await invoke("ai_ocr_ollama_prepare_manifest", {
    input: {
      modelId: "qwen2.5vl:7b",
      modelVersion: "0".repeat(64),
      mediaType: sanitizedPng.mediaType,
      width: sanitizedPng.width,
      height: sanitizedPng.height,
      preparedBase64: sanitizedPng.previewBase64,
      outputCap: 500,
    },
  }).then(() => "", (err) => err?.code ?? String(err));
  assert(unverifiedManifest === "unverifiedModel", `unverified ollama manifest: ${unverifiedManifest}`);

  log("OK natywne IPC OCR: catalog (4 dostawców), R13 PNG z tEXt oczyszczony bez obrotu, prepare (obrót+kadr+SHA-256), estimate (OpenAI/Gemini/Ollama), odmowa tekstu oraz bramy lokalnego OCR Ollama (unapproved/unverifiedModel)");
}

function formatError(error) {
  if (error instanceof Error) return error.message || error.name;
  if (error && typeof error === "object") {
    const code = "code" in error && typeof error.code === "string" ? error.code : "";
    const message = "message" in error && typeof error.message === "string" ? error.message : "";
    if (code && message) return `${code}: ${message}`;
    if (message) return message;
    try {
      return JSON.stringify(error);
    } catch {
      // fall through
    }
  }
  return String(error);
}

try {
  await checkT02();
  await checkT05();
  await checkOcrNativeIpc();
  log("PASS P1");
} catch (error) {
  log(`FAIL ${formatError(error)}`);
}
