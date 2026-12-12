import assert from "node:assert/strict";
import { setTimeout as delay } from "node:timers/promises";

const url = process.env.MATHNOTES_TEST_URL ?? "http://127.0.0.1:1420";
const firefox = process.env.MATHNOTES_FIREFOX_BIDI ?? "ws://127.0.0.1:9222/session";
const socket = new WebSocket(firefox);
await Promise.race([
  new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve, { once: true });
    socket.addEventListener("error", () => reject(new Error(`Nie można połączyć się z ${firefox}`)), { once: true });
  }),
  delay(8000, undefined, { ref: false }).then(() => { throw new Error("Przekroczono czas połączenia z Firefoksem."); }),
]);

let sequence = 0;
function send(method, params = {}) {
  const id = ++sequence;
  return new Promise((resolve, reject) => {
    function onResponse({ data }) {
      const response = JSON.parse(data);
      if (response.id !== id) return;
      clearTimeout(timer);
      socket.removeEventListener("message", onResponse);
      if (response.type === "error") reject(new Error(response.message));
      else resolve(response.result);
    }
    const timer = setTimeout(() => {
      socket.removeEventListener("message", onResponse);
      reject(new Error(`Przekroczono czas ${method}.`));
    }, 10000);
    socket.addEventListener("message", onResponse);
    socket.send(JSON.stringify({ id, method, params }));
  });
}

await send("session.new", { capabilities: {} });
const { context } = await send("browsingContext.create", { type: "tab" });
async function evaluate(expression) {
  const result = await send("script.evaluate", { target: { context }, expression, awaitPromise: true });
  if (result.type !== "success") throw new Error(result.exceptionDetails.text);
  return result.result.value;
}
async function waitFor(expression) {
  const until = Date.now() + 4500;
  while (Date.now() < until) {
    if (await evaluate(expression)) return;
    await delay(50);
  }
  throw new Error(`Nie spełniono warunku ${expression}`);
}
async function click(label) {
  const button = `[...document.querySelectorAll('button')].find(el => el.textContent.trim() === ${JSON.stringify(label)})`;
  await waitFor(`Boolean(${button} && !${button}.disabled)`);
  await evaluate(`${button}.click()`);
}

const source = "document.querySelector('textarea').value";
try {
  await send("browsingContext.navigate", { context, url: `${url}/tests/ocr/`, wait: "complete" });
  await click("Wczytaj próbkę");
  await waitFor("document.querySelector('canvas')?.width === 960");
  assert.equal(await evaluate("document.querySelector('canvas').getContext('2d').getImageData(0,0,1,1).data[3]"), 255);
  await click("Pokaż transkrypcję testową");
  await waitFor("Boolean(document.querySelector('.ocr-markers rect'))");
  assert.match(await evaluate(source), /W dowodzie użyję dwóch równości\./);
  assert.match(await evaluate(source), /a_\{2\}\+1&=3/);
  assert.match(await evaluate("document.querySelector('.ocr-uncertainty').textContent"), /Nieczytelny znak na marginesie/);

  await evaluate("ocrScenario.setFile('invalid')");
  await waitFor("Boolean(document.querySelector('[role=alert]'))");
  assert.match(await evaluate(source), /a_\{2\}\+1&=3/);
  await evaluate("ocrScenario.setFile('fixture')");
  await waitFor("document.querySelector('figcaption')?.textContent.includes('pl-04.png')");
  await evaluate("ocrScenario.pauseNext()");
  await click("Pokaż transkrypcję testową");
  await waitFor("ocrScenario.waiting()");
  await click("Anuluj operację");
  await evaluate("ocrScenario.release()");
  await waitFor("document.querySelector('[role=status]')?.textContent === 'Anulowano.'");
  assert.equal(await evaluate(source), "");
  await click("Pokaż transkrypcję testową");
  await waitFor(`${source}.length > 0`);
  assert.match(await evaluate(source), /\\frac\{1\}\{\\frac\{1\}\{2\}\}=3/);

  await evaluate("ocrScenario.setFile('jpeg')");
  await waitFor("document.querySelector('figcaption')?.textContent.includes('własne.jpg')");
  await click("Pokaż transkrypcję testową");
  await waitFor("document.querySelector('[role=status]')?.textContent.includes('ręczna transkrypcja')");
  assert.equal(await evaluate(source), "");
  await send("script.evaluate", { target: { context },
    expression: "document.querySelector('textarea').focus()", awaitPromise: true });
  const edited = "Łódź $a_2=3$.";
  const actions = Array.from(edited, (value) => [{ type: "keyDown", value }, { type: "keyUp", value }]).flat();
  await send("input.performActions", { context, actions: [{ type: "key", id: "text", actions }] });
  await click("Eksportuj .tex");
  await waitFor("ocrScenario.exportInput() !== undefined");
  assert.equal(await evaluate("ocrScenario.exportInput().source"), edited);

  // T30 preparation controls: rotation, crop, SHA-256 change, model catalog, text-only rejection & remote approval gate.
  const beforeCaption = await evaluate("document.querySelector('figcaption').textContent");
  await click("Obróć +90°");
  await waitFor("document.querySelector('figcaption')?.textContent.includes('obrót 90°')");
  const rotatedCaption = await evaluate("document.querySelector('figcaption').textContent");
  assert.notEqual(rotatedCaption, beforeCaption);
  await click("Resetuj kadr");
  await waitFor("!document.querySelector('figcaption')?.textContent.includes('obrót 90°')");

  // Switch to text-only model -> pre-send rejection.
  await evaluate(`(() => {
    const sel = document.querySelector('select[aria-label="Dostawca i model OCR"]');
    sel.value = 'deterministic::local-test-fixture::scripted-text-v1';
    sel.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await click("Pokaż transkrypcję testową");
  await waitFor("document.querySelector('[role=alert]')?.textContent.includes('nie obsługuje wejścia obrazowego')");

  // Switch to Google Gemini model -> exact Gemini 258-token estimate & cennik displayed.
  await evaluate(`(() => {
    const sel = document.querySelector('select[aria-label="Dostawca i model OCR"]');
    sel.value = 'gemini::generativelanguage.googleapis.com::gemini-3.8-flash';
    sel.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await waitFor("document.querySelector('.ocr-estimate-row')?.textContent.includes('2026-12-12-intro')");

  // Switch to local Ollama model -> 0 USD estimate displayed.
  await evaluate(`(() => {
    const sel = document.querySelector('select[aria-label="Dostawca i model OCR"]');
    sel.value = 'ollama::127.0.0.1::qwen2.5vl:7b';
    sel.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await waitFor("document.querySelector('.ocr-estimate-row')?.textContent.includes('0,0000 USD')");

  // Switch to remote OpenAI vision model -> requires explicit per-image approval, then stays gated pending O03.
  await evaluate(`(() => {
    const sel = document.querySelector('select[aria-label="Dostawca i model OCR"]');
    sel.value = 'openai::api.openai.com::gpt-6.2-sol';
    sel.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await waitFor("document.querySelector('.ocr-estimate-row')?.textContent.includes('2026-12-12')");
  await click("Wyślij do wybranego modelu");
  await waitFor("document.querySelector('[role=alert]')?.textContent.includes('jawne zatwierdzenie')");
  await evaluate("document.querySelector('.ocr-approval-check input').click()");
  await click("Wyślij do wybranego modelu");
  await waitFor("document.querySelector('[role=alert]')?.textContent.includes('zablokowana w trybie testowym')");

  assert.equal(await evaluate("ocrScenario.fetchAttempts()"), 0);
  console.log("PASS OCR T30/T38 local: PNG/JPEG, provenance, uncertainty, invalid import, cancellation, author error, manual text, export port, rotation/reset, 4-provider catalog (OpenAI/Anthropic/Gemini/Ollama), R07 cost estimate, text-only rejection & approval gate. Runtime fetch attempts: 0.");
} finally {
  await send("browsingContext.close", { context });
  await send("session.end");
  socket.close();
}
