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
  await send("browsingContext.setViewport", { context, viewport: { width: 1280, height: 900 } });
  await send("browsingContext.navigate", { context, url: `${url}/tests/ocr/`, wait: "complete" });
  await click("Wczytaj próbkę");
  await waitFor("document.querySelector('canvas')?.width === 960");
  assert.equal(await evaluate("document.querySelector('canvas').getContext('2d').getImageData(0,0,1,1).data[3]"), 255);
  // The fit view must show the entire portrait image, including its bottom edge.
  await click("Obróć +90°");
  await waitFor("document.querySelector('figcaption')?.textContent.includes('obrót 90°')");
  assert.equal(await evaluate(`(() => {
    const canvas = document.querySelector('.ocr-raster canvas').getBoundingClientRect();
    const viewport = document.querySelector('.ocr-viewport').getBoundingClientRect();
    return canvas.top >= viewport.top && canvas.bottom <= viewport.bottom + 1;
  })()`), true);
  await click("Resetuj kadr");
  await waitFor("document.querySelector('canvas')?.width === 960");
  await click("Pokaż transkrypcję testową");
  await waitFor("Boolean(document.querySelector('.ocr-markers rect'))");
  assert.match(await evaluate(source), /W dowodzie użyję dwóch równości\./);
  assert.match(await evaluate(source), /a_\{2\}\+1&=3/);
  assert.match(await evaluate("document.querySelector('.ocr-uncertainty').textContent"), /Nieczytelny znak na marginesie/);

  // v10.3.2 regression: untouched unexported OCR result is protected against accidental replacement
  // when importing a new photo, loading sample, failing import, or re-running OCR!
  await evaluate(`(() => {
    window.__v1032Confirms = [];
    window.__v1032Allow = false;
    window.confirm = (msg) => { window.__v1032Confirms.push(msg); return window.__v1032Allow; };
  })()`);
  // 1) Importing another photo and cancelling confirm must preserve previous photo & untouched OCR result.
  await evaluate("ocrScenario.setFile('fixture')");
  await waitFor("window.__v1032Confirms.length === 1");
  assert.match(await evaluate("window.__v1032Confirms[0]"), /niezapisany wynik/i);
  assert.match(await evaluate("document.querySelector('figcaption').textContent"), /pl-03\.png/);
  assert.match(await evaluate(source), /a_\{2\}\+1&=3/);
  // 2) Clicking "Wczytaj próbkę" and cancelling confirm must also preserve previous state.
  await click("Wczytaj próbkę");
  assert.equal(await evaluate("window.__v1032Confirms.length"), 2);
  assert.match(await evaluate(source), /a_\{2\}\+1&=3/);
  // 3) Re-running OCR while untouched unexported result exists must NOT silently overwrite editor (shows pending banner).
  await click("Pokaż transkrypcję testową");
  await waitFor("Boolean(document.querySelector('.ocr-pending-run-banner'))");
  assert.match(await evaluate(source), /a_\{2\}\+1&=3/);
  // 4) Even after confirming replacement, an invalid image import must keep existing photo & transcription intact.
  await evaluate("window.__v1032Allow = true");
  await evaluate("ocrScenario.setFile('invalid')");
  await waitFor("Boolean(document.querySelector('[role=alert]'))");
  assert.match(await evaluate("document.querySelector('figcaption').textContent"), /pl-03\.png/);
  assert.match(await evaluate(source), /a_\{2\}\+1&=3/);
  // 5) Confirmed valid photo import replaces photo cleanly.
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

  const confirmsBeforeWebp = await evaluate("window.__v1032Confirms.length");
  await evaluate("ocrScenario.setFile('webp')");
  await waitFor("document.querySelector('figcaption')?.textContent.includes('webp.jpg')");
  assert.equal(await evaluate("window.__v1032Confirms.length"), confirmsBeforeWebp + 1);
  // No transcription exists for webp.jpg (source is empty) -> importing jpeg requires NO confirmation prompt.
  const confirmsBeforeJpeg = await evaluate("window.__v1032Confirms.length");
  await evaluate("ocrScenario.setFile('jpeg')");
  await waitFor("document.querySelector('figcaption')?.textContent.includes('własne.jpg')");
  assert.equal(await evaluate("window.__v1032Confirms.length"), confirmsBeforeJpeg);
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

  // T30 preparation controls: rotation, mouse crop, zoom/pan, Zaawansowane, LaTeX validation, model catalog & approval gate.
  const beforeCaption = await evaluate("document.querySelector('figcaption').textContent");
  assert.equal(await evaluate("document.querySelector('.ocr-advanced').open"), false);
  await click("Obróć +90°");
  await waitFor("document.querySelector('figcaption')?.textContent.includes('obrót 90°')");
  const rotatedCaption = await evaluate("document.querySelector('figcaption').textContent");
  assert.notEqual(rotatedCaption, beforeCaption);
  await click("Resetuj kadr");
  await waitFor("!document.querySelector('figcaption')?.textContent.includes('obrót 90°')");

  // v10.2 UX: zoom controls, graphical mouse crop, Zaawansowane toggle, and live LaTeX validation distinction.
  await evaluate(`document.querySelector('button[aria-label="Przybliż podgląd zdjęcia"]').click()`);
  await waitFor("document.querySelector('.ocr-zoom-readout')?.textContent.trim() === '125%'");
  await evaluate(`document.querySelector('button[aria-label="Dopasuj widok zdjęcia"]').click()`);
  await waitFor("document.querySelector('.ocr-zoom-readout')?.textContent.trim() === '100%'");

  await click("Kadruj myszą");
  await waitFor("Boolean(document.querySelector('.ocr-crop-hint'))");
  const cropRect = await evaluate(`(() => {
    const vp = document.querySelector('.ocr-viewport');
    vp.scrollIntoView({ block: 'center' });
    const r = vp.getBoundingClientRect();
    return JSON.stringify({
      x1: Math.round(r.left + r.width * 0.2),
      y1: Math.round(r.top + r.height * 0.2),
      x2: Math.round(r.left + r.width * 0.7),
      y2: Math.round(r.top + r.height * 0.7),
    });
  })()`);
  const { x1, y1, x2, y2 } = JSON.parse(cropRect);
  await send("input.performActions", {
    context,
    actions: [{
      type: "pointer",
      id: "mouse",
      parameters: { pointerType: "mouse" },
      actions: [
        { type: "pointerMove", x: x1, y: y1 },
        { type: "pointerDown", button: 0 },
        { type: "pointerMove", x: x2, y: y2, duration: 50 },
        { type: "pointerUp", button: 0 },
      ],
    }],
  });
  await waitFor("Boolean(document.querySelector('.ocr-crop-confirm'))");
  await click("Pokaż transkrypcję testową");
  await waitFor("document.querySelector('[role=alert]')?.textContent.includes('niezastosowany kadr')");
  await click("Zastosuj zaznaczony kadr");
  await waitFor("document.querySelector('figcaption')?.textContent.includes('kadr ')");
  await click("Resetuj kadr");
  await waitFor("!document.querySelector('figcaption')?.textContent.includes('kadr ')");

  // Live LaTeX validation: valid KaTeX vs valid LaTeX unsupported by KaTeX (tabular) vs syntax error (tabular + $$).
  const setEditorValue = (val) => evaluate(`(() => {
    const ta = document.querySelector('textarea[aria-label="Roboczy LaTeX"]');
    const setter = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set;
    setter.call(ta, ${JSON.stringify(val)});
    ta.dispatchEvent(new Event('input', { bubbles: true }));
  })()`);
  await setEditorValue("\\[\\begin{array}{|c|c|}\\hline \\text{Przedział} & x < 0 \\\\\\hline\\end{array}\\]");
  await waitFor("Boolean(document.querySelector('.ocr-validation-valid'))");
  await setEditorValue("\\begin{tabular}{|c|c|}\\hline Przedział & $x < 0$ \\\\\\hline\\end{tabular}");
  await waitFor("Boolean(document.querySelector('.ocr-validation-unsupported'))");
  assert.match(await evaluate("document.querySelector('.ocr-validation-panel').textContent"), /Nieobsługiwane przez KaTeX/);
  await setEditorValue("\\begin{tabular}{|c|c|}\\hline Przedział & $$x < 0$$ \\\\\\hline\\end{tabular}");
  await waitFor("Boolean(document.querySelector('.ocr-validation-invalid'))");
  assert.match(await evaluate("document.querySelector('.ocr-validation-panel').textContent"), /Błąd składni LaTeX/);
  await setEditorValue(edited);

  // Switch to text-only model -> pre-send rejection.
  await evaluate(`(() => {
    const sel = document.querySelector('select[aria-label="Dostawca i model OCR"]');
    sel.value = 'deterministic::local-test-fixture::scripted-text-v1';
    sel.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await click("Pokaż transkrypcję testową");
  await waitFor("document.querySelector('[role=alert]')?.textContent.includes('nie obsługuje wejścia obrazowego')");

  // Gemini 3/4 high-resolution image estimate and price version.
  await evaluate(`(() => {
    const sel = document.querySelector('select[aria-label="Dostawca i model OCR"]');
    sel.value = 'gemini::generativelanguage.googleapis.com::gemini-3.8-flash';
    sel.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await waitFor("document.querySelector('.ocr-estimate-row')?.textContent.includes('2026-12-12-intro')");
  assert.match(await evaluate("document.querySelector('.ocr-estimate-row').textContent"), /1120 tok\. obrazu/);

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
  await evaluate(`(() => {
    document.querySelector('.ocr-advanced').open = true;
    const width = document.querySelectorAll('.ocr-crop-row input')[2];
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(width, '500');
    width.dispatchEvent(new Event('input', { bubbles: true }));
  })()`);
  await waitFor("document.querySelector('.ocr-approval-check input').disabled && !document.querySelector('.ocr-approval-check input').checked");
  await click("Wyślij do wybranego modelu");
  await waitFor("document.querySelector('[role=alert]')?.textContent.includes('niezastosowany kadr')");
  await click("Zastosuj kadr");
  await waitFor("document.querySelector('[role=alert]')?.textContent.includes('wykracza poza wymiary')");
  assert.equal(await evaluate("document.querySelector('.ocr-approval-check input').checked"), false);
  await click("Anuluj zmiany kadru");
  await waitFor("!document.querySelector('.ocr-approval-check input').disabled");
  assert.equal(await evaluate("document.querySelector('.ocr-approval-check input').checked"), false);
  await evaluate("document.querySelector('.ocr-approval-check input').click()");
  await click("Wyślij do wybranego modelu");
  await waitFor("document.querySelector('[role=alert]')?.textContent.includes('zablokowana w trybie testowym')");

  // v10.2 Section 10 UI: strategy selector, uncertain fragment marking, history preservation & non-destructive manual edit guard.
  // First load pl-03 (current source equals exported `edited`, so hasUnsavedWork === false -> zero confirm prompt!).
  const confirmsBeforeExportedLoad = await evaluate("window.__v1032Confirms.length");
  await click("Wczytaj próbkę");
  await waitFor("document.querySelector('canvas')?.width === 960");
  assert.equal(await evaluate("window.__v1032Confirms.length"), confirmsBeforeExportedLoad);
  await evaluate(`(() => {
    const sel = document.querySelector('select[aria-label="Dostawca i model OCR"]');
    sel.value = 'deterministic::local-test-fixture::scripted-reference-v1';
    sel.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await evaluate(`(() => {
    const sel = document.querySelector('select[aria-label="Strategia rozpoznawania OCR"]');
    sel.value = 'block_segmented';
    sel.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await waitFor("Boolean([...document.querySelectorAll('button')].find(el => el.textContent.trim() === 'Górny blok (1/3)'))");
  await evaluate(`(() => {
    const sel = document.querySelector('select[aria-label="Strategia rozpoznawania OCR"]');
    sel.value = 'hybrid_refine';
    sel.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await click("Pokaż transkrypcję testową");
  await waitFor("Boolean(document.querySelector('.ocr-history-panel'))");
  await click("Oznacz niepewny fragment");
  const editorVal = "document.querySelector('textarea[aria-label=\"Roboczy LaTeX\"]').value";
  await waitFor(`${editorVal}.includes('[niepewny fragment:')`);
  assert.match(await evaluate("document.querySelector('.ocr-uncertainty').textContent"), /Oznaczono w edytorze:/);
  const manualWithFlag = await evaluate(editorVal);
  await click("Pokaż transkrypcję testową");
  await waitFor("Boolean(document.querySelector('.ocr-pending-run-banner'))");
  assert.equal(await evaluate(editorVal), manualWithFlag);
  await waitFor("document.querySelector('.ocr-history-panel summary')?.textContent.includes('(2)')");
  await evaluate("document.querySelector('.ocr-history-panel summary').click()");
  await waitFor("Boolean(document.querySelector('.ocr-compare-grid'))");

  // Oversized annotations and appending another OCR result must preserve the entire draft.
  const atLimit = "a".repeat(262138) + "😀TAIL";
  await setEditorValue(atLimit);
  await evaluate("document.querySelector('textarea').setSelectionRange(2, 5)");
  await click("Oznacz niepewny fragment");
  await waitFor("document.querySelector('[role=alert]')?.textContent.includes('limit długości')");
  assert.equal(await evaluate(`${editorVal}.slice(-6)`), "😀TAIL");
  assert.equal(await evaluate(`${editorVal}.length`), atLimit.length);
  await click("Dołącz na końcu");
  assert.equal(await evaluate(`${editorVal}.length`), atLimit.length);
  assert.equal(await evaluate("Boolean(document.querySelector('.ocr-pending-run-banner'))"), true);
  await setEditorValue("$x+y$");
  await evaluate("document.querySelector('textarea').setSelectionRange(1, 2)");
  await click("Oznacz niepewny fragment");
  assert.match(await evaluate(editorVal), /^\$x\+y\$\n% \[niepewny fragment:/);
  await setEditorValue(manualWithFlag);

  // v10.3.1 OCR ergonomic close, Escape, unsaved transcription guard & abort on close.
  assert.equal(await evaluate("[...document.querySelectorAll('button')].some(b => b.textContent.trim() === 'Powrót')"), false);
  assert.equal(await evaluate("[...document.querySelectorAll('button')].some(b => b.textContent.trim() === 'Anuluj')"), true);
  // Currently `source` has unexported transcription + manual edit -> Escape / Anuluj must prompt before closing.
  await evaluate(`(() => {
    window.__confirms = [];
    window.__nextConfirm = false;
    window.confirm = (msg) => { window.__confirms.push(msg); return window.__nextConfirm; };
  })()`);
  await click("Anuluj");
  assert.equal(await evaluate("window.__confirms.length"), 1);
  assert.match(await evaluate("window.__confirms[0]"), /niezapisany wynik/i);
  assert.equal(await evaluate("ocrScenario.closedCount()"), 0);
  // Escape with confirm=false also keeps open.
  await send("input.performActions", { context, actions: [{ type: "key", id: "esc", actions: [
    { type: "keyDown", value: "\uE00C" }, { type: "keyUp", value: "\uE00C" },
  ] }] });
  assert.equal(await evaluate("window.__confirms.length"), 2);
  assert.equal(await evaluate("ocrScenario.closedCount()"), 0);
  // Start a paused OCR operation and close with confirm=true -> must abort running OCR and close.
  await evaluate("ocrScenario.pauseNext(); window.__nextConfirm = true;");
  await click("Pokaż transkrypcję testową");
  await waitFor("ocrScenario.waiting()");
  await click("Anuluj");
  await waitFor("ocrScenario.lastAborted() && ocrScenario.closedCount() === 1");
  assert.match(await evaluate("window.__confirms.at(-1)"), /Trwa przetwarzanie OCR/i);

  assert.equal(await evaluate("ocrScenario.fetchAttempts()"), 0);
  console.log("PASS OCR T30/T38 local: PNG/JPEG/WebP (.jpg), provenance, uncertainty, invalid import, cancellation, author error, manual text, export port, rotation/reset, 4-provider catalog (OpenAI/Anthropic/Gemini/Ollama), R07 cost estimate, text-only rejection & approval gate. Runtime fetch attempts: 0.");
} finally {
  await send("browsingContext.close", { context });
  await send("session.end");
  socket.close();
}
