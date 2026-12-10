import { PDF_MAX_RANGE_BYTES } from "../../src/platform/contracts/pdf";
import { openLocalPdf } from "../../src/platform/pdf/document";
import { indexLocalPdf } from "../../src/platform/pdf/index";
import { createDesktopPdfIndex, createDesktopPdfLibrary } from "../../src/platform/tauri/pdf";
import { makePdf } from "./pdf-fixtures.mjs";

const bookButton = document.querySelector("#book");
const scanButton = document.querySelector("#scan");
const canvas = document.querySelector("#page");
const result = document.querySelector("#result");
const desktop = createDesktopPdfLibrary();
const index = createDesktopPdfIndex();

function report(line) {
  result.textContent += `\n${line}`;
}

function check(condition, message) {
  if (!condition) throw new Error(message);
}

async function rejects(operation, verify, message) {
  try {
    await operation();
  } catch (error) {
    check(verify(error), `${message}: ${error?.code ?? error?.message}`);
    return;
  }
  throw new Error(message);
}

async function withPdf(info, port, use) {
  const pdf = await openLocalPdf(info, port);
  try {
    return await use(pdf);
  } finally {
    await pdf.close();
  }
}

function checkCanvas() {
  check(canvas.width > 0 && canvas.height > 0, "Canvas jest pusty");
  const data = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
  check(data.some((value, i) => i % 4 !== 3 && value < 128), "Brak tekstu na canvas");
}

async function checkLocalResources() {
  const local = await fetch(new URL("/pdfjs/cmaps/Adobe-Japan1-UCS2.bcmap", location.href));
  check(local.ok && (await local.arrayBuffer()).byteLength > 4096, "Nie odczytano spakowanej CMap");
  report("OK T17 zasoby lokalne: CMap w webview");
}

async function checkAbortOfStalledPage() {
  const controller = new AbortController();
  const runId = crypto.randomUUID();
  let started;
  const waiting = new Promise(resolve => { started = resolve; });
  let finishPage;
  let closed = false;
  let cancelled = false;
  let appended = false;
  const work = indexLocalPdf({
    begin: async () => ({ status: "running", completedPages: 0, runId }),
    append: async () => { appended = true; },
    cancel: async (_id, received) => { cancelled = received === runId; },
  }, "test-document", {
    pageCount: 1,
    extractPage: () => new Promise(resolve => { finishPage = resolve; started(); }),
    close: async () => { closed = true; },
  }, controller.signal);
  await waiting;
  controller.abort();
  let timer;
  try {
    await rejects(
      () => Promise.race([work, new Promise((_, reject) => {
        timer = setTimeout(() => reject(new Error("Zawieszony worker")), 1000);
      })]),
      error => error?.name === "AbortError",
      "Brak natychmiastowego anulowania zawieszonej ekstrakcji",
    );
  } finally {
    clearTimeout(timer);
    finishPage({ text: "spóźniona strona", truncated: false });
  }
  check(closed && cancelled && !appended, "Anulowanie nie zwolniło workera lub dopuściło spóźnioną stronę");
  report("OK T20 anulowanie zawieszonej ekstrakcji i odrzucenie spóźnionej strony");
}

async function memory() {
  const file = makePdf(1);
  const info = { documentVersion: "memory", byteLength: file.size };
  const error = new Error("Oczekiwany błąd zakresu");
  await rejects(
    () => openLocalPdf(info, { readRange: async () => { throw error; } }),
    (actual) => actual === error,
    "Nie przekazano błędu odczytu",
  );
  await withPdf(info, {
    readRange: (_id, begin, end) => file.slice(begin, end).arrayBuffer(),
  }, async (pdf) => {
    check(pdf.pageCount === 1, "Niepoprawna liczba stron w adapterze pamięciowym");
    await pdf.renderPage(1, canvas);
    checkCanvas();
    check((await pdf.extractPage(1)).text === "całka wzorcowa 1", "Utracono polskie znaki");
  });
  check(canvas.width === 0 && canvas.height === 0, "Nie zwolniono canvas");
  report("OK pamięć: błąd odczytu, ponowienie, render, polski tekst, zwolnienie canvas");
}

async function importPdf(button) {
  button.disabled = true;
  try {
    const imported = await desktop.importPdf({ operationId: crypto.randomUUID(), folderId: null });
    check(imported, "Okno wyboru zamknięte bez pliku");
    const info = await desktop.openPdf(imported.id);
    check(info.documentVersion === imported.documentVersion && info.byteLength === imported.byteLength,
      "Niespójne metadane po zapisie");
    return info;
  } catch (error) {
    button.disabled = false;
    throw error;
  }
}

async function book() {
  const info = await importPdf(bookButton);
  check(info.byteLength > 100 * 1024 * 1024, "Wybierz wygenerowany plik ksiazka.pdf");
  let reads = 0;
  let received = 0;
  let largest = 0;
  const port = {
    async readRange(version, begin, end) {
      const bytes = await desktop.readRange(version, begin, end);
      reads++;
      received += bytes.byteLength;
      largest = Math.max(largest, bytes.byteLength);
      return bytes;
    },
  };
  await withPdf(info, port, async (pdf) => {
    check(pdf.pageCount === 500, "Oczekiwano 500 stron");
    await pdf.renderPage(1, canvas);
    checkCanvas();
    check(largest <= PDF_MAX_RANGE_BYTES && received < info.byteLength / 10, "Transfer pierwszej strony przekracza limit");
    report(`OK T17 pierwsza strona: ${reads} odczytów, ${received}/${info.byteLength} B, maks. ${largest} B`);
  });
  check(canvas.width === 0 && canvas.height === 0, "Nie zwolniono canvas po odczycie");
  const typed = (code) => (error) => error?.code === code && typeof error?.message === "string";
  const invalidRange = typed("invalidInput");
  await rejects(() => desktop.readRange(info.documentVersion, 16, 16), invalidRange, "Pusty zakres został zaakceptowany");
  await rejects(() => desktop.readRange(info.documentVersion, 0, PDF_MAX_RANGE_BYTES + 1), invalidRange, "Zaakceptowano za duży zakres");
  await rejects(() => desktop.readRange(info.documentVersion, info.byteLength, info.byteLength + 1), invalidRange,
    "Zaakceptowano zakres poza końcem pliku");
  await rejects(() => desktop.readRange(crypto.randomUUID(), 0, 16), typed("notFound"), "Nie wykryto braku dokumentu");
  report("OK T17 typowane błędy zakresu i nieznanego dokumentu");

  await withPdf(info, desktop, async (pdf) => {
    const controller = new AbortController();
    await rejects(
      () => indexLocalPdf({
        ...index,
        async append(input) {
          const saved = await index.append(input);
          const again = await index.append(input);
          check(saved.completedPages === again.completedPages, "Powtórzenie partii zmieniło punkt kontrolny");
          const hits = await index.search("całka wzorcowa");
          check(hits.filter((hit) => hit.documentId === info.id && hit.page === 1).length === 1,
            "Brak pojedynczego trafienia na stronie 1 podczas indeksacji");
          controller.abort();
          return saved;
        },
      }, info.id, pdf, controller.signal),
      (error) => error?.name === "AbortError",
      "Nie przerwano indeksacji po pierwszej partii",
    );
  });

  const interrupted = await index.status(info.id);
  check(interrupted?.status === "cancelled" && interrupted.completedPages === 4, "Utracono punkt kontrolny");
  await withPdf(info, desktop, async (pdf) => {
    const done = await indexLocalPdf({
      ...index,
      async append(input) {
        check(input.firstPage > interrupted.completedPages, "Ponownie wysłano zatwierdzone strony");
        return index.append(input);
      },
    }, info.id, pdf, new AbortController().signal);
    check(done.status === "complete" && done.completedPages === 500 && done.hasText, "Książka nie została zindeksowana");
  });
  report("OK T20 partie: powtórzenie, trafienie w trakcie, anulowanie, wznowienie od strony 5");
  scanButton.disabled = false;
}

async function scan() {
  const info = await importPdf(scanButton);
  await withPdf(info, desktop, async (pdf) => {
    check(pdf.pageCount === 1, "Wybierz wygenerowany plik skan.pdf");
    const done = await indexLocalPdf(index, info.id, pdf, new AbortController().signal);
    check(done.status === "complete" && !done.hasText, "Skan nie otrzymał stanu bez warstwy tekstowej");
  });
  report("OK T20 skan: ukończony bez warstwy tekstowej");
  report("PASS T17 T20");
}

function fail(error) {
  report(`FAIL ${error?.code ?? ""} ${error?.message ?? error}`);
}

bookButton.addEventListener("click", () => { void book().catch(fail); });
scanButton.addEventListener("click", () => { void scan().catch(fail); });
void checkLocalResources().then(memory).then(checkAbortOfStalledPage)
  .then(() => { bookButton.disabled = false; }, fail);
