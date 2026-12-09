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

try {
  await checkT02();
  await checkT05();
  log("PASS P1");
} catch (error) {
  log(`FAIL ${String(error)}`);
}
