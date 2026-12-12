import assert from "node:assert/strict";

export async function checkPdf({ openPage, evaluate, waitFor, focus, keys }) {
  const query = (selector) => `document.querySelector(${JSON.stringify(selector)})`;
  const byName = (name) => `[...document.querySelectorAll("button")].find(button => !button.closest("[hidden]") && (button.getAttribute("aria-label") ?? button.textContent.trim()) === ${JSON.stringify(name)})`;
  async function click(name) {
    await waitFor(`Boolean(${byName(name)} && !${byName(name)}.disabled)`);
    await evaluate(`${byName(name)}.click()`);
  }
  async function move(page) {
    await focus('[aria-label="Numer strony"]');
    await keys(["a", "\uE009"], ...String(page), "\uE007");
    await waitFor(`${query(`[aria-label="Strona ${page}"] .pdf-text-layer`)}?.textContent.length > 0`);
  }

  await openPage("/tests/pdf/", 1280, 800);
  await waitFor(`${query(".pdf-reader-message [role=alert]")}?.textContent.startsWith("Nie udało się otworzyć PDF")`);
  await evaluate("pdfScenario.recover()");
  await click("Spróbuj ponownie");
  await waitFor(`${query(".pdf-text-layer")}?.textContent.includes("całka wzorcowa")`);
  await evaluate(`(() => {
    const layer = document.querySelector('.pdf-text-layer');
    const spans = [...layer.querySelectorAll('span')];
    const first = spans.find(span => span.textContent.includes('całka wzorcowa')).firstChild;
    const last = spans.find(span => span.textContent.includes('Drugi wiersz')).firstChild;
    const range = document.createRange();
    range.setStart(first, 0);
    range.setEnd(last, last.length);
    const selection = document.getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
  })()`);
  await click("Zapisz zaznaczenie");
  await evaluate(`(() => {
    const next = [...document.querySelectorAll('.pdf-text-layer span')].find(span => span.textContent.includes('Drugi wiersz'));
    document.getSelection().selectAllChildren(next);
    pdfScenario.confirmAnchor();
  })()`);
  await waitFor('pdfScenario.anchors()?.[0]?.quads.length >= 2');
  assert.match(await evaluate('pdfScenario.anchors()[0].quote'), /całka wzorcowa.*Drugi wiersz/s);
  assert.equal(await evaluate('document.getSelection().toString()'), "Drugi wiersz zaznaczenia");
  const polygon = query('[aria-label="Strona 1"] .pdf-anchor-overlay polygon');
  await waitFor(`Boolean(${polygon})`);
  const before = await evaluate(`${polygon}.getAttribute('points')`);
  await click("Powiększ");
  await click("Obróć o 90°");
  await waitFor(`Boolean(${polygon} && ${polygon}.getAttribute('points') !== ${JSON.stringify(before)})`);
  await click("Skan próbny");
  await waitFor(`Number(${query(".pdf-page-count")}?.textContent.trim().slice(1)) === 1`);
  await click("Książka próbna");
  await waitFor(`${query(".pdf-zoom-value")}?.textContent === "125%" && Boolean(${polygon})`);
  assert.equal(await evaluate('pdfScenario.position().rotation'), 90);

  await move(17);
  assert.equal(await evaluate('pdfScenario.position().page'), 17);
  assert.ok(await evaluate('document.querySelectorAll(".pdf-reader canvas").length <= 5'));
  assert.ok(await evaluate('[...document.querySelectorAll(".pdf-reader canvas")].every(canvas => canvas.height * canvas.width <= 4194304)'));

  await click("Szukaj");
  await click("Indeksuj tekst");
  await waitFor('pdfScenario.checkpoint()?.completedPages >= 4');
  await focus("#pdf-book-query");
  await keys(..."całka", "\uE007");
  await waitFor(`${query(".pdf-search-results li:first-child strong")}?.textContent === "Strona 1"`);
  await evaluate(`${query(".pdf-search-results li:first-child button")}.click()`);
  await waitFor(`${query('[aria-label="Numer strony"]')}?.value === "1" && Boolean(${polygon})`);
  await click("Anuluj indeksowanie");
  await waitFor('pdfScenario.cancellationStatusPending()');
  await click("Następna strona");
  await waitFor(`${query('[aria-label="Strona 2"] .pdf-text-layer')}?.textContent.includes("matematyka 2")`);
  assert.ok(await evaluate(`!${byName("Wznów indeksowanie")}`));
  await evaluate("pdfScenario.confirmCancellationStatus()");
  await click("Wznów indeksowanie");
  await waitFor(`${query(".pdf-index-summary [role=status]")}?.textContent === "Indeks gotowy"`, 11000);
  await focus("#pdf-book-query");
  await keys(["a", "\uE009"], ..."niespotykana fraza", "\uE007");
  await waitFor(`${query(".pdf-search-results [role=status]")}?.textContent.trim() === "Brak trafień."`);

  await click("Skan próbny");
  await waitFor(`${query(".pdf-page-count")}?.textContent.trim() === "/ 1"`);
  await click("Szukaj");
  await click("Indeksuj tekst");
  await waitFor(`${query(".pdf-index-summary [role=status]")}?.textContent === "Skan bez warstwy tekstowej"`);
  await focus("#pdf-book-query");
  await keys(..."całka", "\uE007");
  await waitFor(`${query(".pdf-search-results [role=status]")}?.textContent.trim() === "Brak tekstu do przeszukania."`);
  console.log("PASS T18/T19/T21: ponowienie PDF, najwyżej 5 canvas, kotwica po transformacji, skok do wyniku, czytanie podczas anulowania, wznowienie po odczycie stanu, brak trafień i skan bez tekstu");
}
