import assert from "node:assert/strict";

export async function checkLibrary({ evaluate, focus, keys, openPage, waitFor, pointer, resize }) {
  const Enter = "\uE007", Escape = "\uE00C", Delete = "\uE017", F2 = "\uE032", Ctrl = "\uE009";
  const item = name => '[role=treeitem][aria-label="' + name + '"]';
  const node = selector => 'document.querySelector(' + JSON.stringify(selector) + ')';
  const visible = selector => waitFor('Boolean(' + node(selector) + ')');
  const gone = selector => waitFor('!' + node(selector));
  const click = async selector => {
    await visible(selector);
    await evaluate(node(selector) + '.click()');
  };
  async function button(label) {
    const selector = '[...document.querySelectorAll("dialog button")].find(b => b.textContent.startsWith(' + JSON.stringify(label) + ') && !b.disabled)';
    await waitFor('Boolean(' + selector + ')');
    await evaluate(selector + '.click()');
  }
  async function create(type, name) {
    await click(type === "folder" ? '[aria-label="Nowy folder"]' : '.library-actions .primary-button');
    await waitFor('document.activeElement.matches("dialog input")');
    await keys(...name, Enter);
    await gone("dialog");
    await visible(item(name));
  }
  async function context(name) {
    await evaluate(node(item(name)) + '.dispatchEvent(new MouseEvent("contextmenu", {bubbles:true,clientX:148,clientY:180,button:2}))');
    await visible('[role=menu]');
  }
  async function drag(from, to) {
    const point = async name => JSON.parse(await evaluate(`(() => {
      const row = ${node(item(name))};
      row.scrollIntoView({block:"nearest"});
      const {x,y,width,height} = row.getBoundingClientRect();
      return JSON.stringify({ type:"pointerMove", x:Math.floor(x + width/2), y:Math.floor(y + height/2), duration:100 });
    })()`));
    await pointer([await point(from), { type: "pointerDown", button: 0 }, await point(to),
      { type: "pointerUp", button: 0 }]);
  }
  await openPage("/", 1280, 800);
  await visible(item("Granice ciągów"));
  if (!await evaluate('Boolean(document.querySelector("details[aria-label=Ulubione]"))')) {
    await click(".library-footer button");
    await click(".section-switch input");
    await button("Zamknij");
  }
  await create("folder", "Algebra");
  await create("folder", "Wektory");
  await create("note", "Baza");
  await visible(".cm-content");
  await focus(".cm-content");
  await keys(..."wektor", [ "s", Ctrl ], F2, Delete);
  await gone("dialog");
  for (const key of ["b", "p"]) {
    await evaluate(`document.activeElement.dispatchEvent(new KeyboardEvent("keydown", {key:"${key}", ctrlKey:true,bubbles:true,cancelable:true}))`);
    assert.equal(await evaluate('document.querySelector("#library-panel").hidden'), false);
    assert.equal(await evaluate('document.activeElement.matches(".cm-content")'), true);
  }
  await waitFor('document.querySelector(".save-status").textContent === "Zapisano"');
  await focus(item("Baza"));
  await keys(F2);
  await resize(800, 600);
  await waitFor('document.querySelector("#library-panel").hidden');
  assert.equal(await evaluate('document.querySelector("dialog input").getBoundingClientRect().width > 0'), true);
  await resize(1280, 800);
  await keys(..."Norma", Enter);
  await visible(item("Norma"));
  await waitFor('document.querySelector("#document-title").textContent === "Norma"');
  await context("Norma");
  await keys(Escape);
  await gone("dialog");
  await context("Norma");
  await button("Dodaj do ulubionych");
  await waitFor('document.querySelector("details[aria-label=Ulubione] button")?.textContent === "Norma"');
  assert.equal(await evaluate('document.querySelector("details[aria-label=Ostatnie] button").textContent'), "Norma");
  await drag("Algebra", "Wektory");
  await waitFor('document.querySelector("[role=alert]")?.textContent.includes("podfolderu")');
  await click(".tree-root");
  await click('[aria-label="Nowy folder"]');
  await keys(..."Algebra", Enter);
  await waitFor('document.querySelector("dialog [role=alert]")?.textContent.includes("już używana")');
  await keys(Escape);
  await create("folder", "Analiza");
  await drag("Wektory", "Analiza");
  await waitFor('document.querySelector(".document-kind")?.textContent === "Analiza / Wektory"');
  await focus(item("Analiza"));
  await keys("\uE012");
  await gone(item("Wektory"));
  await keys("\uE014", "\uE014");
  assert.equal(await evaluate('document.activeElement.textContent'), "Wektory");
  await context("Norma");
  await button("Przenieś");
  await focus("dialog select");
  await keys("\uE011", Enter);
  await button("Przenieś");
  await waitFor(node(item("Norma")) + '?.getAttribute("aria-level") === "1"');
  await evaluate('Array.from(document.querySelectorAll("button")).find(b => b.textContent === "Tytuł i folder").click()');
  await focus(".note-metadata input");
  await keys(["a", Ctrl], ..."Roboczy");
  await drag("Norma", "Algebra");
  await waitFor('document.querySelector(".document-kind")?.textContent === "Algebra"');
  assert.equal(await evaluate('document.querySelector(".note-metadata input").value'), "Roboczy");
  assert.equal(await evaluate('document.querySelector(".note-metadata select").selectedOptions[0].textContent'), "Algebra");
  await click(".note-metadata button[type=button]");
  await focus(item("Algebra"));
  await keys(Delete);
  await button("Przenieś do kosza");
  await waitFor('document.querySelector("dialog [role=alert]")?.textContent.includes("zawartość")');
  await keys(Escape);
  await focus(item("Granice ciągów"));
  await keys(Enter);
  await waitFor('document.querySelector("#document-title").textContent === "Granice ciągów"');
  await keys(["b", Ctrl]);
  await waitFor('document.querySelector("#library-panel").hidden');
  await keys(["p", Ctrl]);
  await waitFor('document.activeElement.type === "search"');
  await keys(..."wektor");
  await visible(item("Norma"));
  await keys(" ");
  await visible(item("Norma"));
  await keys(Enter);
  await waitFor('document.querySelector(".cm-content")?.textContent === "wektor"');
  await focus(item("Norma"));
  await keys(Delete, Escape);
  await gone("dialog");
  await visible(item("Norma"));
  await focus(item("Norma"));
  await keys(Delete);
  await button("Przenieś do kosza");
  await gone(item("Norma"));
  await gone(".cm-content");
  await click('[aria-label="Kosz"]');
  await button("Przywróć");
  await button("Zamknij");
  await visible(item("Norma"));
  await click(item("Norma"));
  await waitFor('document.querySelector(".cm-content")?.textContent === "wektor"');
  await focus(item("Wektory"));
  await keys(Delete);
  await button("Przenieś do kosza");
  await gone(item("Wektory"));
  await click('[aria-label="Kosz"]');
  await button("Przywróć");
  await button("Zamknij");
  await visible(item("Wektory"));
  await click(".library-footer button");
  await click(".section-switch input");
  await button("Zamknij");
  await gone('details[aria-label=Ulubione]');
  await click(".library-footer button");
  await click(".section-switch input");
  await button("Zamknij");
  await visible('details[aria-label=Ulubione]');
  await focus(".separator-left");
  await keys("\uE011","\uE014");
  assert.equal(await evaluate('JSON.parse(localStorage.getItem("mathnotes.library.expanded")).length >= 2'),true);
  await openPage("/", 1280, 800);
  await waitFor('document.querySelector(".separator-left")?.getAttribute("aria-valuenow") === "192"');
  assert.equal(await evaluate(`(async () => {
    const { pages, treeIndex } = await import("/src/features/library/tree.ts");
    const folders = Array.from({length: 700}, (_, i) => ({ id: String(i), title: "F" + i, parentId: i ? String(i-1) : null }));
    const all = await pages(async start => folders.slice(start, start + 100));
    const tree = treeIndex(all, [{ id:"book", kind:"pdf", folderId:"699", title:"Geometria" }]);
    const rows = tree.rows(tree.ancestors("699"));
    return rows.length === 701 && rows[700].depth === 701 && tree.path("book").endsWith("F699 / Geometria");
  })()`), true);
  // Failed flush during creation in a drawer leaves the modal reachable.
  await openPage("/tests/editor/", 800, 600);
  await click('[aria-controls="library-panel"]');
  await click(item("Notatka A"));
  await visible(".cm-content");
  await evaluate('scenario.failBeforeCommit = true; scenario.edit("niezapisany szkic")');
  await click('[aria-controls="library-panel"]');
  await click(".library-actions .primary-button");
  await keys(..."Test", Enter);
  await visible("dialog [role=alert]");
  assert.equal(await evaluate('document.querySelector("dialog input").getBoundingClientRect().width > 0'), true);
  await keys(Escape);
  await gone("dialog");
  assert.equal(await evaluate('document.querySelector(".cm-content").textContent'), "niezapisany szkic");
  await evaluate('scenario.failBeforeCommit = false');
  await evaluate('document.querySelector(".draft-issue button").click()');
  await waitFor('document.querySelector(".save-status").textContent === "Zapisano"');
  console.log("PASS library tree, keyboard, menu, drag, cycle, rename, favorite, recent, search, trash, restore, width");
}
