import assert from "node:assert/strict";

export async function checkEditor({ evaluate, focus, keys, openPage, waitFor }) {
  const title = 'document.querySelector("#document-title")?.textContent';
  const editor = 'document.querySelector(".cm-content")?.textContent';
  const status = 'document.querySelector(".save-status")?.textContent';
  const findButton = (text, selector = "button") =>
    `[...document.querySelectorAll(${JSON.stringify(selector)})].find(button => button.textContent.trim() === ${JSON.stringify(text)})`;
  async function click(text, selector) {
    const button = findButton(text, selector);
    await waitFor(`Boolean(${button} && !${button}.disabled)`);
    await evaluate(`${button}.click()`);
  }
  async function openNote(name) {
    await click(name, ".library-list strong");
    await waitFor(`${title} === ${JSON.stringify(name)} && ${editor} !== undefined`);
  }
  async function expectSource(source) {
    await waitFor(`${editor} === ${JSON.stringify(source)}`);
  }
  const edit = (source) => evaluate(`scenario.edit(${JSON.stringify(source)})`);

  await openPage("/tests/editor/", 1280, 800);
  await openNote("Notatka A");
  await focus(".cm-content");
  await keys(..."x+1");
  await evaluate('scenario.idleStarted = performance.now()');
  await waitFor('scenario.saves.length === 1');
  const idleTime = await evaluate('scenario.saveTimes[0] - scenario.idleStarted');
  assert.ok(idleTime >= 650 && idleTime < 1300, `idle save after ${idleTime} ms`);
  assert.equal(await evaluate('(async () => (await scenario.readFirst()).source)()'), "x+1");

  await evaluate(`(() => {
    scenario.continuousStarted = performance.now();
    scenario.edit("seria 0");
    let index = 0;
    scenario.continuousTimer = setInterval(() => scenario.edit("seria " + ++index), 300);
  })()`);
  let deadline;
  try {
    await waitFor("scenario.saves.length >= 2", 7000);
    deadline = await evaluate("scenario.saveTimes[1] - scenario.continuousStarted");
    assert.ok(deadline >= 4700 && deadline < 5700, `continuous save after ${deadline} ms`);
  } finally {
    await evaluate("clearInterval(scenario.continuousTimer)");
  }

  await edit("Wersja przed konfliktem $x^2$.");
  await focus(".cm-content");
  await keys(["s", "\uE009"]);
  await waitFor('(async () => (await scenario.listFirstRevisions()).length === 1)()');
  await waitFor('Boolean(document.querySelector(".katex"))');
  await edit("Żółć i granica niedoszłego zapisu");
  await evaluate("scenario.failBeforeCommit = true");
  await click("Notatka B", ".library-list strong");
  await waitFor(`${status} === "Zapis wymaga uwagi"`);
  assert.equal(await evaluate(title), "Notatka A");
  await expectSource("Żółć i granica niedoszłego zapisu");
  await evaluate("scenario.close()");
  assert.equal(await evaluate("scenario.closeResult"), false);

  await evaluate("scenario.failBeforeCommit = false; scenario.failAfterCommit = true");
  await click("Ponów zapis");
  await waitFor('document.querySelector(".draft-issue [role=alert]")?.textContent === "Syntetyczny brak potwierdzenia zapisu"');
  await click("Ponów zapis");
  await waitFor(`${status} === "Zapisano"`);
  assert.equal(await evaluate('scenario.saves.at(-1).operationId === scenario.saves.at(-2).operationId'), true);
  assert.equal(await evaluate('(async () => (await scenario.readFirst()).source)()'), "Żółć i granica niedoszłego zapisu");

  await edit("Zapis wymuszony przy zmianie");
  await openNote("Notatka B");
  await expectSource("");
  assert.equal(await evaluate('(async () => (await scenario.readFirst()).source)()'), "Zapis wymuszony przy zmianie");
  await openNote("Notatka A");
  await expectSource("Zapis wymuszony przy zmianie");

  await evaluate('scenario.writeElsewhere("Treść drugiego klienta")');
  await edit("Moja wersja lokalna");
  await waitFor(`${status} === "Konflikt zapisu"`);
  assert.equal(await evaluate('document.querySelector(".revision-compare label:first-child textarea").value'), "Moja wersja lokalna");
  assert.equal(await evaluate('document.querySelector(".revision-compare label:last-child textarea").value'), "Treść drugiego klienta");
  await click("Zapisz mój szkic");
  await waitFor(`${status} === "Zapisano"`);
  await expectSource("Moja wersja lokalna");
  await click("Historia");
  await waitFor('document.querySelectorAll(".history-list button").length === 2');
  await evaluate('document.querySelector(".history-list li:last-child button").click()');
  await click("Przywróć wersję");
  await click("Potwierdź przywrócenie");
  await expectSource("Wersja przed konfliktem $x^2$.");

  await edit("Treść zapisana przy zamknięciu");
  await evaluate("scenario.close()");
  assert.equal(await evaluate("scenario.closeResult"), true);
  await edit("Nieprzyjęta transakcja edytora");
  await expectSource("Treść zapisana przy zamknięciu");
  await evaluate("scenario.rejectClose()");
  await waitFor('document.querySelector(".operation-error")?.textContent === "Syntetyczny błąd zamykania okna"');
  await edit("Praca po błędzie zamknięcia");
  await expectSource("Praca po błędzie zamknięcia");
  await evaluate('document.querySelector(".file-menu-trigger").click()');
  await evaluate('document.querySelector(".file-menu-content button").click()');
  await waitFor('!document.querySelector(".file-menu-content")');
  await waitFor('(async () => (await scenario.readFirst()).source === "Praca po błędzie zamknięcia")()');
  console.log(`T09/T11 save, retry, switch, conflict, restore and close (idle ${Math.round(idleTime)} ms, continuous ${Math.round(deadline)} ms)`);

  await openPage("/tests/editor/", 1280, 800);
  await openNote("Notatka A");
  await evaluate('scenario.burst("A", 74)');
  await openNote("Notatka B");
  await evaluate('scenario.burst("B", 76)');
  await openNote("Notatka A");
  assert.equal(await evaluate('(async () => (await scenario.listSecondRevisions()).length)()'), 0);
  await evaluate('scenario.burst("A dalej", 75)');
  await waitFor('(async () => (await scenario.readFirst()).source === "A dalej 75")()');
  await evaluate('scenario.advance(600000); scenario.edit("A po przerwie")');
  await waitFor('(async () => (await scenario.readFirst()).source === "A po przerwie")()');
  assert.equal(await evaluate('(async () => (await scenario.listFirstRevisions()).length)()'), 0);
  await evaluate('scenario.advance(4000); scenario.edit("A po 10 min pracy")');
  await waitFor('(async () => (await scenario.listFirstRevisions())[0]?.source === "A po 10 min pracy")()');
  console.log("O01 active history time survives switches and excludes inactivity");

  await openPage("/tests/editor/", 1280, 800);
  await openNote("Notatka A");
  assert.equal(await evaluate("composition.preservesMultiline()"), true);
  await evaluate("scenario.edit(composition.multilineTex); composition.fail = true");
  await click("Kompiluj LaTeX");
  const diagnosticJump = findButton("Przejdź do wiersza 5");
  await waitFor(`Boolean(${diagnosticJump})`);
  await evaluate("composition.fail = false");
  await click("Kompiluj LaTeX");
  await waitFor("composition.published()");
  await evaluate("composition.deliver()");
  await waitFor("composition.reads.length > 0");
  const firstArtifact = await evaluate("composition.operationId");
  await click("Kompiluj LaTeX");
  await waitFor("composition.published()");
  assert.notEqual(await evaluate("composition.operationId"), firstArtifact);
  await click("Anuluj skład");
  await waitFor("composition.cancelledId === composition.operationId");
  await evaluate("composition.deliver()");
  await waitFor("composition.reads.at(-1) === composition.operationId");
  await click("Następna strona");
  await waitFor('Boolean(document.querySelector(\'canvas[aria-label="Strona 2 wyniku składu"]\'))');
  await waitFor('document.querySelector(".latex-composition [role=status]")?.textContent === "Skład zakończony."');
  console.log("T14/T15 multiline source diagnostic and cancellation after PDF publication");
}
