import ReactDOM from "react-dom/client";
import exampleWithAuthorError from "../fixtures/ocr/v0.1.0/images/pl-04.png?inline";
import { OcrWorkspace } from "../../src/features/ocr/OcrWorkspace";
import { fixtureOcr } from "../../src/platform/memory/ocr";
import type { LocalOcrAdapter } from "../../src/platform/contracts/ocr";
import "../../src/App.css";

let exportInput: { title: string; source: string } | undefined;
let stalled: ((value?: unknown) => void) | undefined;
let lastAborted = false;
let closedCount = 0;
let pause = false;
let fetchAttempts = 0;

window.fetch = async () => {
  fetchAttempts++;
  throw new Error("Połączenia zablokowane w próbie OCR.");
};

const adapter: LocalOcrAdapter = {
  execution: "local",
  async transcribe(source, signal) {
    lastAborted = false;
    signal.addEventListener("abort", () => { lastAborted = true; }, { once: true });
    const result = await fixtureOcr.transcribe(source, signal);
    if (pause) await new Promise((resolve) => {
      pause = false;
      stalled = resolve;
      signal.addEventListener("abort", () => { stalled = undefined; resolve(undefined); }, { once: true });
    });
    return result;
  },
};

async function setFile(kind: "fixture" | "webp" | "jpeg" | "invalid") {
  const files = new DataTransfer();
  if (kind === "fixture") {
    const bytes = Uint8Array.from(atob(exampleWithAuthorError.split(",")[1]), (value) => value.charCodeAt(0));
    files.items.add(new File([bytes], "pl-04.png", { type: "image/png" }));
  } else if (kind === "webp") {
    const bytes = Uint8Array.from(atob("UklGRjoAAABXRUJQVlA4IC4AAADQAQCdASoQAAwAAUAmJaACdLoB+AADsAD+82mX/mwIGaH0wf+mkeNI8aR8poAA"), c => c.charCodeAt(0));
    files.items.add(new File([bytes], "webp.jpg", { type: "image/jpeg" }));
  } else if (kind === "jpeg") {
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 64;
    canvas.getContext("2d")!.fillRect(2, 2, 20, 20);
    const jpeg = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/jpeg"));
    files.items.add(new File([jpeg!], "własne.jpg", { type: "image/jpeg" }));
  } else {
    files.items.add(new File(["<svg/>"], "błędne.png", { type: "image/png" }));
  }
  const input = document.querySelector<HTMLInputElement>('input[type="file"]')!;
  input.files = files.files;
  input.dispatchEvent(new Event("change", { bubbles: true }));
}

Object.assign(window, { ocrScenario: {
  fetchAttempts: () => fetchAttempts,
  exportInput: () => exportInput,
  pauseNext: () => { pause = true; },
  waiting: () => Boolean(stalled),
  lastAborted: () => lastAborted,
  closedCount: () => closedCount,
  release: () => { stalled?.(); stalled = undefined; },
  setFile,
} });

ReactDOM.createRoot(document.getElementById("root")!).render(<OcrWorkspace
  adapter={adapter} onClose={() => { closedCount++; }} onExport={async (data) => {
    exportInput = data;
    return "saved";
  }} />);
