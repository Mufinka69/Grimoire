import assert from "node:assert/strict";
import { createDesktopOcrPreparePort } from "../../src/platform/tauri/ocr.ts";

// Synthetic IPC responses only. No desktop process, credentials or provider requests.
const calls = [];
let rejectCancel = true;
let finishRun;
globalThis.window = {
  __TAURI_INTERNALS__: {
    async invoke(command, args) {
      calls.push({ command, args });
      switch (command) {
        case "ai_ocr_cloud_prepare_manifest":
          return { attemptId: "cloud-attempt", manifestHash: "synthetic-hash" };
        case "ai_ocr_cloud_cancel":
          if (rejectCancel) {
            rejectCancel = false;
            throw new Error("synthetic IPC interruption");
          }
          return true;
        case "ai_ocr_cloud_run":
          return new Promise(resolve => { finishRun = resolve; });
        case "ai_ocr_ollama_cancel":
          return true;
        default:
          throw new Error("Unexpected IPC command: " + command);
      }
    },
  },
};

try {
  const port = createDesktopOcrPreparePort();
  await port.prepareCloudManifest({ providerId: "openai", modelId: "gpt-6.2-sol" });
  await assert.rejects(port.cancelOcr("cloud-attempt"), /synthetic IPC interruption/);
  assert.equal(await port.cancelOcr("cloud-attempt"), true);
  assert.equal(await port.cancelOcr("local-attempt"), true);
  assert.deepEqual(calls.map(({ command }) => command), [
    "ai_ocr_cloud_prepare_manifest",
    "ai_ocr_cloud_cancel",
    "ai_ocr_cloud_cancel",
    "ai_ocr_ollama_cancel",
  ]);
  assert.equal(calls[1].args.attemptId, calls[2].args.attemptId);
  calls.length = 0;
  await port.prepareCloudManifest({ providerId: "openai", modelId: "gpt-6.2-sol" });
  const running = port.runCloudOcr({ attemptId: "cloud-attempt", manifestHash: "synthetic-hash", confirmedByUser: true });
  await assert.rejects(port.runCloudOcr({ attemptId: "cloud-attempt", manifestHash: "synthetic-hash", confirmedByUser: true }), /już uruchomiona/);
  assert.equal(await port.cancelOcr("cloud-attempt"), true);
  assert.equal(await port.cancelOcr("cloud-attempt"), true);
  finishRun({ status: "cancelled" });
  assert.equal((await running).status, "cancelled");
  assert.deepEqual(calls.map(({ command }) => command), [
    "ai_ocr_cloud_prepare_manifest", "ai_ocr_cloud_run", "ai_ocr_cloud_cancel", "ai_ocr_cloud_cancel",
  ]);
  console.log("PASS cloud OCR IPC cancellation retry and local routing");
} finally {
  delete globalThis.window;
}
