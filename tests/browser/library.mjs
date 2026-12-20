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
    await click(type === "folder" ? '[aria-label="Nowy folder"]' : '[aria-label="Nowa notatka"]');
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
  // v10.3.2: compact single-row library header, hidden search by default, consistent icons & tooltips, works at narrow width.
  assert.equal(await evaluate('Boolean(document.querySelector(".library-search"))'), false);
  assert.equal(await evaluate('Boolean(document.querySelector(".library-actions .primary-button"))'), false);
  const headerMetrics = JSON.parse(await evaluate(`(() => {
    const header = document.querySelector(".library-header");
    const h2 = header.querySelector("h2").getBoundingClientRect();
    const btns = [...header.querySelectorAll(".library-icon-btn")];
    return JSON.stringify({
      labels: btns.map(b => b.getAttribute("aria-label")),
      tooltips: btns.map(b => b.dataset.tooltip),
      rects: btns.map(b => { const r = b.getBoundingClientRect(); return { y: r.y, w: r.width, h: r.height }; }),
      h2Y: h2.y,
      overflow: header.scrollWidth > header.clientWidth + 1,
    });
  })()`));
  assert.deepEqual(headerMetrics.labels, ["Szukaj — Ctrl+P", "Nowa notatka", "Nowy folder"]);
  assert.deepEqual(headerMetrics.tooltips, ["Szukaj — Ctrl+P", "Nowa notatka", "Nowy folder"]);
  assert.equal(headerMetrics.overflow, false);
  for (const r of headerMetrics.rects) {
    assert.equal(r.w, r.h);
    assert.ok(Math.abs(r.y - headerMetrics.h2Y) < 12, "Icon buttons must align in single row with title");
  }
  // Open search via magnifying glass icon, verify Escape closes higher menu first (Plik), then closes search.
  await click('[aria-label="Szukaj — Ctrl+P"]');
  await visible(".library-search input[type=search]");
  await waitFor('document.activeElement.matches(".library-search input[type=search]")');
  await click(".file-menu-trigger");
  await visible(".file-menu-content");
  await keys(Escape);
  await gone(".file-menu-content");
  assert.equal(await evaluate('Boolean(document.querySelector(".library-search"))'), true);
  await focus(".library-search input[type=search]");
  await keys(Escape);
  await gone(".library-search");
  await waitFor('document.activeElement.matches(\'[aria-label="Szukaj — Ctrl+P"]\')');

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
  // v10.3.1: "Tytuł i folder" form is removed; dragging active note updates header path while preserving editor draft.
  assert.equal(await evaluate('[...document.querySelectorAll("button")].some(b => b.textContent.trim() === "Tytuł i folder")'), false);
  assert.equal(await evaluate('Boolean(document.querySelector(".note-metadata"))'), false);
  await drag("Norma", "Algebra");
  await waitFor('document.querySelector(".document-kind")?.textContent === "Algebra"');
  assert.equal(await evaluate('document.querySelector("#document-title").textContent'), "Norma");
  assert.equal(await evaluate('document.querySelector(".cm-content").textContent'), "wektor");

  // v10.3.1: F2 rename on active document from header works cleanly.
  await focus("#document-title");
  await keys(F2);
  await waitFor('document.activeElement.matches("dialog input")');
  await keys(Escape);
  await gone("dialog");

  // Folder activation toggles expansion while keeping breadcrumbs and layout stable.
  const breadcrumbText = () => evaluate('[...document.querySelectorAll(".library-breadcrumbs .breadcrumb-item")].map(b => b.textContent.trim()).join(" / ")');
  assert.equal(await evaluate('Boolean(document.querySelector("[aria-label=\'W górę\']"))'), false);
  const scrollTopBefore = await evaluate('document.querySelector(".library-scroll").getBoundingClientRect().top');
  const expandedState = name => evaluate(node(item(name)) + '.getAttribute("aria-expanded")');
  const mouseClick = async selector => {
    const position = JSON.parse(await evaluate(`(() => {
      const el = ${node(selector)};
      el.scrollIntoView({block:"nearest"});
      const {x,y,width,height} = el.getBoundingClientRect();
      return JSON.stringify({type:"pointerMove", x:Math.floor(x+width/2), y:Math.floor(y+height/2)});
    })()`));
    await pointer([position, {type:"pointerDown", button:0}, {type:"pointerUp", button:0}]);
  };
  await mouseClick(item("Analiza") + " span");
  assert.equal(await evaluate(node(item("Analiza")) + '.getAttribute("aria-selected")'), "true");
  assert.equal(await expandedState("Analiza"), "false");
  await gone(item("Wektory"));
  assert.equal(await breadcrumbText(), "Biblioteka / Analiza");
  await mouseClick(item("Analiza") + " .icon-folder");
  await visible(item("Wektory"));
  assert.equal(await expandedState("Analiza"), "true");
  await mouseClick('[aria-label="Opcje Analiza"]');
  await visible('[role=menu]');
  assert.equal(await expandedState("Analiza"), "true");
  await keys(Escape);
  await gone('[role=menu]');
  await context("Analiza");
  assert.equal(await expandedState("Analiza"), "true");
  await keys(Escape);
  await gone('[role=menu]');
  // An attempted drag into its own descendant must not toggle the source folder.
  await drag("Analiza", "Wektory");
  await waitFor('document.querySelector("[role=alert]")?.textContent.includes("podfolderu")');
  assert.equal(await expandedState("Analiza"), "true");
  assert.equal(await evaluate('document.querySelectorAll(".library-breadcrumbs .breadcrumb-sep").length'), 1);
  assert.equal(await evaluate('document.querySelector(".library-scroll").getBoundingClientRect().top'), scrollTopBefore);
  // Click chevron on Algebra to collapse it without changing selected folder (Analiza)!
  await click('[aria-label="Zwiń Algebra"]');
  assert.equal(await evaluate(node(item("Algebra")) + '.getAttribute("aria-expanded")'), "false");
  assert.equal(await evaluate(node(item("Analiza")) + '.getAttribute("aria-selected")'), "true");
  assert.equal(await breadcrumbText(), "Biblioteka / Analiza");
  // Re-expand Algebra via chevron so later assertions see Norma inside Algebra.
  await click('[aria-label="Rozwiń Algebra"]');
  assert.equal(await evaluate(node(item("Algebra")) + '.getAttribute("aria-expanded")'), "true");
  // Verify scroll position in library-scroll is preserved across folder selection and breadcrumb clicks.
  await resize(1280, 420);
  await waitFor('document.querySelector(".library-scroll").scrollHeight > document.querySelector(".library-scroll").clientHeight');
  await evaluate('document.querySelector(".library-scroll").scrollTop = 36');
  const savedScroll = await evaluate('document.querySelector(".library-scroll").scrollTop');
  assert.ok(savedScroll > 0, "Library list must be scrolled for stability check");
  await evaluate(node(item("Algebra")) + '.focus({preventScroll:true})');
  await keys(" ");
  assert.equal(await evaluate('document.querySelector(".library-scroll").scrollTop'), savedScroll);
  await evaluate('[...document.querySelectorAll(".library-breadcrumbs .breadcrumb-item")].find(b => b.textContent.trim() === "Biblioteka").click()');
  assert.equal(await evaluate('document.querySelector(".library-scroll").scrollTop'), savedScroll);
  // Open search via icon, type query, then press Escape -> restores scrollTop cleanly.
  await click('[aria-label="Szukaj — Ctrl+P"]');
  await waitFor('document.activeElement.matches(".library-search input[type=search]")');
  await keys(..."wektor");
  await visible(item("Norma"));
  await keys(Escape);
  await gone(".library-search");
  assert.equal(await evaluate('document.querySelector(".library-scroll").scrollTop'), savedScroll);
  await resize(1280, 800);

  // Deep nested path -> breadcrumbs collapse middle with "…" and expand on click without layout jump.
  await click(item("Wektory"));
  assert.equal(await breadcrumbText(), "Biblioteka / Analiza / Wektory");
  await create("folder", "Przestrzenie");
  await create("folder", "Bazy ortogonalne");
  assert.equal(await breadcrumbText(), "Biblioteka / … / Przestrzenie / Bazy ortogonalne");
  assert.equal(await evaluate('document.querySelector(".library-scroll").getBoundingClientRect().top'), scrollTopBefore);
  await click('[aria-label="Pokaż pełną ścieżkę"]');
  assert.equal(await breadcrumbText(), "Biblioteka / Analiza / Wektory / Przestrzenie / Bazy ortogonalne");
  // Click an ancestor segment in breadcrumbs to navigate back.
  await evaluate('[...document.querySelectorAll(".library-breadcrumbs .breadcrumb-item")].find(b => b.textContent.trim() === "Analiza").click()');
  assert.equal(await breadcrumbText(), "Biblioteka / Analiza");
  // Clean up extra nested folders so Algebra/Wektory deletion checks below remain identical.
  await focus(item("Bazy ortogonalne"));
  await keys(Delete);
  await button("Przenieś do kosza");
  await gone(item("Bazy ortogonalne"));
  await focus(item("Przestrzenie"));
  await keys(Delete);
  await button("Przenieś do kosza");
  await gone(item("Przestrzenie"));

  // v10.3.1: Library toggle in top-left corner has identical position whether open or closed, and toolbar does not shift.
  const openToggle = JSON.parse(await evaluate(`(() => {
    const t = document.querySelector('button[aria-controls="library-panel"]').getBoundingClientRect();
    const h = document.querySelector('.app-header h1').getBoundingClientRect();
    const tb = document.querySelector('.toolbar').getBoundingClientRect();
    return JSON.stringify({ tx: t.x, ty: t.y, tw: t.width, th: t.height, hx: h.x, tbx: tb.x, tby: tb.y });
  })()`));
  assert.ok(openToggle.tx < openToggle.hx && openToggle.tx < 40 && openToggle.ty < 40, "Library toggle must be in top-left corner");
  await click('button[aria-controls="library-panel"]');
  await waitFor('document.querySelector("#library-panel").hidden');
  const closedToggle = JSON.parse(await evaluate(`(() => {
    const t = document.querySelector('button[aria-controls="library-panel"]').getBoundingClientRect();
    const tb = document.querySelector('.toolbar').getBoundingClientRect();
    return JSON.stringify({ tx: t.x, ty: t.y, tw: t.width, th: t.height, tbx: tb.x, tby: tb.y });
  })()`));
  assert.deepEqual({ tx: closedToggle.tx, ty: closedToggle.ty, tw: closedToggle.tw, th: closedToggle.th },
    { tx: openToggle.tx, ty: openToggle.ty, tw: openToggle.tw, th: openToggle.th });
  assert.equal(closedToggle.tbx, openToggle.tbx);
  assert.equal(closedToggle.tby, openToggle.tby);
  await click('button[aria-controls="library-panel"]');
  await waitFor('!document.querySelector("#library-panel").hidden');

  // v10.3.1: Menus ("Plik" and context menu) auto-close on outside click, opening another menu, focus move, and Escape.
  await click(".file-menu-trigger");
  await visible(".file-menu-content");
  await pointer([{ type: "pointerMove", x: 700, y: 200 }, { type: "pointerDown", button: 0 }, { type: "pointerUp", button: 0 }]);
  await gone(".file-menu-content");
  await click(".file-menu-trigger");
  await visible(".file-menu-content");
  await keys(Escape);
  await gone(".file-menu-content");
  await click(".file-menu-trigger");
  await visible(".file-menu-content");
  await context("Norma");
  await gone(".file-menu-content");
  await visible("[role=menu]");
  await evaluate(`(() => {
    const r = document.querySelector(".file-menu-trigger").getBoundingClientRect();
    window.__filePos = { x: Math.floor(r.left + r.width / 2), y: Math.floor(r.top + r.height / 2) };
  })()`);
  const filePos = JSON.parse(await evaluate("JSON.stringify(window.__filePos)"));
  await pointer([{ type: "pointerMove", x: filePos.x, y: filePos.y }, { type: "pointerDown", button: 0 }, { type: "pointerUp", button: 0 }]);
  await gone("[role=menu]");
  await visible(".file-menu-content");
  await focus("#document-title");
  await gone(".file-menu-content");

  // v10.3.1: OCR modal has visible top-right X, Anuluj, no Powrót, Escape handling & unsaved transcription protection.
  await evaluate('[...document.querySelectorAll("button")].find(b => b.textContent.trim() === "Zdjęcie notatki").click()');
  await visible(".ocr-dialog[open]");
  await visible(".ocr-dialog .ocr-workspace");
  assert.equal(await evaluate('Boolean(document.querySelector(".ocr-close-btn"))'), true);
  assert.equal(await evaluate('[...document.querySelectorAll(".ocr-dialog button")].some(b => b.textContent.trim() === "Powrót")'), false);
  assert.equal(await evaluate('[...document.querySelectorAll(".ocr-dialog button")].some(b => b.textContent.trim() === "Anuluj")'), true);
  const ocrBtnPos = JSON.parse(await evaluate(`(() => {
    const d = document.querySelector(".ocr-dialog").getBoundingClientRect();
    const x = document.querySelector(".ocr-close-btn").getBoundingClientRect();
    return JSON.stringify({ rightDelta: Math.abs(d.right - x.right), topDelta: Math.abs(x.top - d.top), w: x.width, h: x.height });
  })()`));
  assert.ok(ocrBtnPos.w >= 30 && ocrBtnPos.h >= 30 && ocrBtnPos.rightDelta < 40 && ocrBtnPos.topDelta < 30);
  await keys(Escape);
  await gone(".ocr-dialog[open]");
  // Open again, produce an unexported OCR transcription (no manual edit!) -> X / Escape must confirm before discarding.
  await evaluate('[...document.querySelectorAll("button")].find(b => b.textContent.trim() === "Zdjęcie notatki").click()');
  await visible(".ocr-dialog[open]");
  await evaluate('[...document.querySelectorAll(".ocr-dialog button")].find(b => b.textContent.trim() === "Wczytaj próbkę").click()');
  await waitFor('document.querySelector(".ocr-dialog canvas")?.width === 960');
  await evaluate('[...document.querySelectorAll(".ocr-dialog button")].find(b => b.textContent.trim() === "Pokaż transkrypcję testową").click()');
  await waitFor('document.querySelector(".ocr-dialog textarea")?.value.length > 0');
  await evaluate(`(() => {
    window.__ocrConfirms = [];
    window.__ocrAllow = false;
    window.confirm = (m) => { window.__ocrConfirms.push(m); return window.__ocrAllow; };
  })()`);
  await click(".ocr-close-btn");
  assert.equal(await evaluate("window.__ocrConfirms.length"), 1);
  assert.equal(await evaluate('Boolean(document.querySelector(".ocr-dialog[open]"))'), true);
  await evaluate("window.__ocrAllow = true");
  await click(".ocr-close-btn");
  await gone(".ocr-dialog[open]");
  assert.equal(await evaluate("window.__ocrConfirms.length"), 2);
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
  await waitFor('document.activeElement.matches(\'button[aria-controls="library-panel"]\')');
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
  await keys("\uE011");
  // Verify compact header has no overflow even at minimum library width (176px).
  assert.equal(await evaluate('document.querySelector(".separator-left")?.getAttribute("aria-valuenow")'), "176");
  assert.equal(await evaluate(`(() => {
    const h = document.querySelector(".library-header");
    const panel = document.querySelector("#library-panel").getBoundingClientRect();
    const btns = [...h.querySelectorAll(".library-icon-btn")].map(b => b.getBoundingClientRect());
    return h.scrollWidth <= h.clientWidth + 1 && btns.every(r => r.right <= panel.right + 1 && r.height === r.width);
  })()`), true);
  await keys("\uE014");
  assert.equal(await evaluate('JSON.parse(localStorage.getItem("mathnotes.library.expanded")).length >= 2'),true);
  await click(item("Analiza"));
  assert.equal(await expandedState("Analiza"), "false");
  const savedExpansion = await evaluate('localStorage.getItem("mathnotes.library.expanded")');
  await openPage("/", 1280, 800);
  await waitFor('document.querySelector(".separator-left")?.getAttribute("aria-valuenow") === "192"');
  // Memory items are recreated on reload. Persisted expansion IDs must survive it.
  assert.equal(await evaluate('localStorage.getItem("mathnotes.library.expanded")'), savedExpansion);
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
  await click('[aria-label="Nowa notatka"]');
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
