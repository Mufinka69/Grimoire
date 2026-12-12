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

async function checkOcrNativeIpc() {
  const catalog = await invoke("ai_ocr_catalog");
  assert(catalog.some((m) => m.providerId === "openai" && !m.liveEnabled), "catalog openai");
  assert(catalog.some((m) => m.providerId === "anthropic" && !m.liveEnabled), "catalog anthropic");
  assert(catalog.some((m) => m.providerId === "gemini" && !m.liveEnabled), "catalog gemini");
  assert(catalog.some((m) => m.providerId === "ollama" && m.execution === "local"), "catalog ollama");

  const canvas = document.createElement("canvas");
  canvas.width = 30;
  canvas.height = 20;
  const ctx = canvas.getContext("2d");
  ctx.fillStyle = "#2244cc";
  ctx.fillRect(0, 0, 30, 20);
  const dataBase64 = canvas.toDataURL("image/png").split(",")[1];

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
  assert(estOpenAi.imageUnits === 255 && estOpenAi.costEstimateMicrousd > 0, "estimate openai");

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
  assert(estGemini.imageUnits === 258 && estGemini.costEstimateMicrousd > 0, "estimate gemini");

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
  log("OK natywne IPC OCR: catalog (4 dostawców), prepare (obrót+kadr+SHA-256), estimate (OpenAI/Gemini/Ollama) i odrzucenie modelu tekstowego");
}

try {
  await checkT02();
  await checkT05();
  await checkOcrNativeIpc();
  log("PASS P1");
} catch (error) {
  log(`FAIL ${String(error)}`);
}
