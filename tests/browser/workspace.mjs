import { checkLibrary } from "./library.mjs";
// Run Vite on port 1420 and Firefox with --remote-debugging-port 9222.
import assert from "node:assert/strict";
import { setTimeout as delay } from "node:timers/promises";
import { checkEditor } from "../editor/flow.mjs";
import { checkPdf } from "../pdf/flow.mjs";

const appUrl = process.env.MATHNOTES_TEST_URL ?? "http://127.0.0.1:1420";
const remote = process.env.MATHNOTES_FIREFOX_BIDI ?? "ws://127.0.0.1:9222/session";
const socket = new WebSocket(remote);
await Promise.race([
  new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve, { once: true });
    socket.addEventListener("error", () => reject(new Error(`Cannot connect to ${remote}`)), { once: true });
  }),
  delay(8000, undefined, { ref: false }).then(() => { throw new Error("Firefox connection timed out"); }),
]);

let nextId = 0;
const pending = new Map();
socket.addEventListener("message", ({ data }) => {
  const { id, type, result, error, message } = JSON.parse(data);
  const request = pending.get(id);
  if (!request) return;
  pending.delete(id);
  clearTimeout(request.timer);
  if (type === "error") request.reject(new Error(`${error}: ${message}`));
  else request.resolve(result);
});

function send(method, params = {}) {
  const id = ++nextId;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      pending.delete(id);
      reject(new Error(`${method} timed out`));
    }, 10000);
    pending.set(id, { resolve, reject, timer });
    socket.send(JSON.stringify({ id, method, params }));
  });
}

let context;
async function evaluate(expression) {
  const result = await send("script.evaluate", { expression, target: { context }, awaitPromise: true });
  if (result.type !== "success") throw new Error(result.exceptionDetails.text);
  return result.result.value;
}

async function waitFor(expression, timeout = 3000) {
  const end = Date.now() + timeout;
  while (Date.now() < end) {
    if (await evaluate(expression)) return;
    await delay(50);
  }
  throw new Error(`Timed out waiting for ${expression}`);
}

const Tab = "\uE004";
const Enter = "\uE007";
const Shift = "\uE008";
const Escape = "\uE00C";
const Home = "\uE011";
const Left = "\uE012";
const Right = "\uE014";

function focus(selector) {
  return evaluate(`document.querySelector(${JSON.stringify(selector)}).focus()`);
}

async function keys(...values) {
  const actions = values.flatMap((value) =>
    Array.isArray(value)
      ? [{ type: "keyDown", value: value[1] ?? Shift }, { type: "keyDown", value: value[0] },
        { type: "keyUp", value: value[0] }, { type: "keyUp", value: value[1] ?? Shift }]
      : [{ type: "keyDown", value }, { type: "keyUp", value }],
  );
  await send("input.performActions", { context, actions: [{ type: "key", id: "keyboard", actions }] });
}

async function assertFocus(selector) {
  assert.equal(await evaluate(`document.activeElement.matches(${JSON.stringify(selector)})`), true, selector);
}

async function readWidth(side) {
  return Number(await evaluate(`document.querySelector(".separator-${side}")?.getAttribute("aria-valuenow")`));
}

async function openPage(path, width, height) {
  await send("browsingContext.setViewport", { context, viewport: { width, height } });
  await send("browsingContext.navigate", { context, url: appUrl + path, wait: "complete" });
}

async function assertDocumentVisible() {
  assert.equal(await evaluate(`(() => {
    const title = document.querySelector("#document-title");
    const box = title.getBoundingClientRect();
    return title.contains(document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2));
  })()`), true);
}

async function checkWorkspace(width, height, compact) {
  await openPage("/", width, height);
  await waitFor('Boolean(document.querySelector(".workspace"))');
  assert.equal(await evaluate('document.querySelector(".workspace").dataset.compact'), String(compact));
  assert.equal(await evaluate('document.querySelector(".app-footer").textContent.includes("Tryb przeglądarkowy")'), true);
  assert.equal(await evaluate("document.documentElement.scrollWidth"), width);
  const libraryToggle = 'button[aria-controls="library-panel"]';
  const chatToggle = 'button[aria-controls="chat-panel"]';

  await focus(libraryToggle);
  if (!compact) await keys(Enter);
  await keys(Enter);
  await assertFocus("#library-title");
  await waitFor('Boolean(document.querySelector(".library-list button"))');
  assert.equal(await evaluate('document.querySelector(".library-list strong").textContent'), "Granice ciągów");
  await focus(".library-list button");
  await focus(".library-footer button:last-child");
  await keys(Tab);
  await assertFocus(".separator-left");
  const originalLibraryWidth = await readWidth("left");
  await keys(Right);
  assert.equal(await readWidth("left"), originalLibraryWidth + 16);
  await keys([Tab]);
  await assertFocus(".library-footer button:last-child");
  await focus(".document-entry");
  await keys(Enter);
  await waitFor('document.querySelector("#document-title").textContent === "Granice ciągów"');
  await assertFocus("#document-title");
  assert.equal(await evaluate('document.querySelector("#document-title").textContent'), "Granice ciągów");
  if (compact) assert.equal(await evaluate('document.querySelector("#library-panel").hidden'), true);

  await focus(libraryToggle);
  if (!compact) await keys(Enter);
  await keys(Enter);
  assert.equal(await readWidth("left"), originalLibraryWidth + 16);
  await assertDocumentVisible();
  if (compact) {
    await keys(Escape);
    await assertFocus(libraryToggle);
  }

  await focus(chatToggle);
  await keys(Enter);
  await assertFocus("#chat-draft");
  await keys(..."Szkic 123");
  await keys([Tab], [Tab]);
  await assertFocus(".separator-right");
  const initialWidth = await readWidth("right");
  await keys(Left);
  assert.equal(await readWidth("right"), initialWidth + 16);
  await keys(Home);
  assert.equal(await readWidth("right"), 224);
  await keys(Left);
  assert.equal(await readWidth("right"), 240);

  if (compact) {
    await keys(Escape);
  } else {
    await keys(Tab, Enter);
  }
  await assertFocus(chatToggle);
  assert.equal(await evaluate('document.querySelector("#chat-panel").hidden'), true);
  await keys(Enter);
  await assertFocus("#chat-draft");
  assert.equal(await evaluate('document.querySelector("#chat-draft").value'), "Szkic 123");
  assert.equal(await readWidth("right"), 240);
  assert.equal(await evaluate('document.querySelector("#document-title").textContent'), "Granice ciągów");
  await assertDocumentVisible();
  console.log(`T01/T03 keyboard, focus, panels and draft: ${width} × ${height}`);
}

async function checkRetry(code, message) {
  await openPage(`/tests/browser/library-failure.html?code=${code}`, 1280, 800);
  await waitFor('Boolean(document.querySelector("[role=alert]"))');
  assert.equal(await evaluate('document.querySelector("[role=alert]").textContent'), message);
  await focus("#library-panel .panel-content button");
  await keys(Enter);
  await waitFor('Boolean(document.querySelector(".library-list button"))');
  assert.equal(await evaluate('document.querySelector(".library-list strong").textContent'), "Granice ciągów");
  assert.equal(await evaluate('document.querySelector("[role=alert]") === null'), true);
  await assertFocus('[role="group"][aria-label="Pozycje biblioteki"]');
  await focus(".library-list button");
  await keys(Enter);
  await waitFor('document.querySelector("#document-title").textContent === "Granice ciągów"');
  await assertFocus("#document-title");
  console.log(`T01 library error and keyboard recovery: ${code}`);
}

async function checkFolderRetry() {
  await openPage("/tests/browser/library-failure.html?code=folders", 1280, 800);
  await waitFor('Boolean(document.querySelector(".library-list button"))');
  assert.equal(await evaluate('document.querySelector("[role=alert]").textContent'), "Syntetyczny błąd odczytu folderów");
  await evaluate('[...document.querySelectorAll("button")].find(button => button.textContent === "Ponów wczytywanie folderów").focus()');
  await keys(Enter);
  await waitFor('document.querySelector(".folder-entry")?.textContent.trim() === "Folder próbny"');
  assert.equal(await evaluate('document.querySelector("[role=alert]") === null'), true);
  await assertFocus('[role="group"][aria-label="Pozycje biblioteki"]');
  await focus(".folder-entry");
  await keys(Enter);
  await waitFor('document.querySelector(".library-list strong")?.textContent === "Notatka w folderze"');
  await keys("\uE015", Enter);
  await waitFor('document.querySelector("#document-title")?.textContent === "Notatka w folderze"');
  console.log("T13 folder list error and keyboard recovery");
}

async function checkWorkspaceAndFailures() {
  await checkWorkspace(800, 600, true);
  await checkWorkspace(1280, 800, false);
  await checkRetry("temporary", "Nie udało się wczytać biblioteki.");
  await checkRetry("profileLocked", "Profil jest otwarty w innej instancji MathNotes. Zamknij ją i spróbuj ponownie.");
  await openPage("/tests/browser/library-failure.html?code=newerSchema", 1280, 800);
  await waitFor('Boolean(document.querySelector("[role=alert]"))');
  assert.match(await evaluate('document.querySelector("[role=alert]").textContent'), /Zaktualizuj aplikację/);
  assert.equal(await evaluate('Boolean(document.querySelector("#library-panel .panel-content button"))'), false);
  console.log("T01 newer profile shows the required update");

  await openPage("/tests/browser/library-failure.html?code=invalidSchema", 1280, 800);
  await waitFor('Boolean(document.querySelector("[role=alert]"))');
  assert.equal(await evaluate('document.querySelector("#library-panel [role=alert]").textContent'), "Syntetyczny błąd odczytu");
  assert.equal(await evaluate('Boolean(document.querySelector("#library-panel .panel-content button"))'), false);
  await evaluate('document.querySelector(".first-note-button").click()');
  await waitFor('Boolean(document.querySelector(".operation-error"))');
  assert.match(await evaluate('document.querySelector(".operation-error").textContent'), /Nie można utworzyć notatki: Syntetyczny błąd odczytu/);
  console.log("v10.1 invalidSchema surfaces real profile error and blocks silent note-creation failure");

  await checkFolderRetry();
}

try {
  await send("session.new", { capabilities: {} });
  ({ context } = await send("browsingContext.create", { type: "tab" }));
  if (process.argv.includes("--library")) {
    await checkLibrary({ evaluate, focus, keys, openPage, waitFor,
      resize: (width, height) => send("browsingContext.setViewport", { context, viewport: { width, height } }),
      pointer: actions => send("input.performActions", { context, actions: [{ type: "pointer", id: "mouse", actions }] }),
    });
  } else if (process.argv.includes("--editor")) {
    await checkEditor({ evaluate, focus, keys, openPage, waitFor });
  } else if (process.argv.includes("--pdf")) {
    await checkPdf({ evaluate, focus, keys, openPage, waitFor });
  } else {
    await checkWorkspaceAndFailures();
  }
} finally {
  if (context) await send("browsingContext.close", { context });
  await send("session.end");
  socket.close();
}
