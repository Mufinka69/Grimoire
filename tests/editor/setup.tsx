import { createRoot } from "react-dom/client";
import { EditorView } from "@codemirror/view";
import App from "../../src/app/App";
import { createMemoryLibrary } from "../../src/platform/memory/library";
import type { DesktopLifecyclePort, LibraryPort, SaveNote } from "../../src/platform/contracts/library";
import type { TexArtifact, TexCompilePort } from "../../src/platform/contracts/tex";
import { standaloneTex } from "../../src/features/editor/standaloneTex";
import multilineTex from "../fixtures/latex/multiline.tex?raw";
import { makePdf } from "../desktop/pdf-fixtures.mjs";

const memory = createMemoryLibrary([]);
const first = await memory.createNote({ title: "Notatka A", folderId: null });
const second = await memory.createNote({ title: "Notatka B", folderId: null });
let requestClose: () => Promise<boolean>;
let failClose: (error: unknown) => void;
let virtualTime: number | undefined;
const realNow = Date.now;
Date.now = () => virtualTime ?? realNow();

const scenario = {
  first,
  second,
  saves: [] as SaveNote[],
  saveTimes: [] as number[],
  failBeforeCommit: false,
  failAfterCommit: false,
  closeResult: undefined as boolean | undefined,
  readFirst: () => memory.openNote(first.id),
  readSecond: () => memory.openNote(second.id),
  listFirstRevisions: () => memory.listRevisions(first.id),
  listSecondRevisions: () => memory.listRevisions(second.id),
  async writeElsewhere(source: string) {
    const current = await memory.openNote(first.id);
    return memory.saveNote({
      noteId: first.id,
      expectedGeneration: current.generation,
      operationId: crypto.randomUUID(),
      source,
    });
  },
  edit(source: string) {
    const view = EditorView.findFromDOM(document.querySelector(".cm-editor")!);
    if (!view) throw new Error("Editor unavailable");
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: source } });
  },
  burst(label: string, intervals: number, step = 4000) {
    virtualTime ??= realNow();
    this.edit(label);
    for (let index = 1; index <= intervals; index++) {
      virtualTime += step;
      this.edit(`${label} ${index}`);
    }
  },
  advance(milliseconds: number) {
    virtualTime = (virtualTime ?? realNow()) + milliseconds;
  },
  async close() {
    this.closeResult = await requestClose();
  },
  rejectClose() {
    failClose(new Error("Syntetyczny błąd zamykania okna"));
  },
};

const library: LibraryPort = {
  ...memory,
  async saveNote(input) {
    scenario.saves.push(input);
    scenario.saveTimes.push(performance.now());
    if (scenario.failBeforeCommit) throw { code: "busy", message: "Syntetyczny błąd zapisu" };
    const saved = await memory.saveNote(input);
    if (scenario.failAfterCommit) {
      scenario.failAfterCommit = false;
      throw { code: "io", message: "Syntetyczny brak potwierdzenia zapisu" };
    }
    return saved;
  },
};
const desktopLifecycle: DesktopLifecyclePort = {
  async onCloseRequested(shouldAllow, onCloseFailed) {
    requestClose = shouldAllow;
    failClose = onCloseFailed;
    return () => undefined;
  },
};

const compiledPdf = makePdf(2, { imageBytes: 200_000 });
let publishedArtifact: string | undefined;
let finishCompile: (() => void) | undefined;
const composition = {
  fail: false,
  operationId: "",
  cancelledId: "",
  reads: [] as string[],
  multilineTex,
  preservesMultiline: () => standaloneTex(multilineTex) === multilineTex,
  published: () => finishCompile !== undefined,
  deliver() {
    const finish = finishCompile;
    finishCompile = undefined;
    finish?.();
  },
};
const compiler: TexCompilePort = {
  async available() { return true; },
  async compile(input, progress) {
    composition.operationId = input.operationId;
    progress("compiling");
    if (composition.fail) throw {
      code: "typesetting", message: "Syntetyczny błąd LaTeX", diagnostic: "document.tex:5: Syntetyczny błąd",
    };
    publishedArtifact = input.operationId;
    const artifact = {
      id: input.operationId, noteId: input.noteId, generation: input.generation, byteLength: compiledPdf.size,
    };
    return new Promise<TexArtifact>((resolve) => { finishCompile = () => resolve(artifact); });
  },
  async cancel(id) { composition.cancelledId = id; },
  async readRange(id, begin, end) {
    if (id !== publishedArtifact) throw { code: "notFound" };
    composition.reads.push(id);
    return compiledPdf.slice(begin, end).arrayBuffer();
  },
};

Object.assign(window, { scenario, composition });
createRoot(document.getElementById("root")!).render(
  <App library={library} nativeAvailable={false} desktopLifecycle={desktopLifecycle} compiler={compiler} />,
);
