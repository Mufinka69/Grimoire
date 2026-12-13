import { useEffect, useRef, useState } from "react";
import type { LibraryError, LibraryPort, Note, RestoreNote, SaveNote } from "../../platform/contracts/library";

const idleDelay = 750;
const saveDeadline = 5_000;
const historyInterval = 10 * 60_000;

type Operation = { kind: "save"; input: SaveNote } | { kind: "restore"; input: RestoreNote };
type Issue = { message: string; current?: Note };

interface Draft {
  saved: Note;
  source: string;
  session: number;
  firstEdit?: number;
  lastEdit?: number;

  issue?: Issue;
  retry?: Operation;
}

export function libraryMessage(error: unknown, fallback: string) {
  if (typeof error === "string" && error.trim()) return error;
  if (error instanceof Error && error.message.trim()) return error.message;
  if (typeof error === "object" && error !== null && "message" in error && typeof error.message === "string" && error.message.trim()) {
    return error.message;
  }
  return fallback;
}

function savedElsewhere(error: unknown) {
  if (typeof error === "object" && error !== null && "code" in error && error.code === "generationConflict") {
    return (error as LibraryError).current;
  }
}

export function useNoteDraft(library: LibraryPort, onSaved: (note: Note) => void) {
  const current = useRef<Draft | undefined>(undefined);
  const inflight = useRef<Promise<boolean> | undefined>(undefined);
  const nextSession = useRef(0);
  const historyWork = useRef(new Map<string, { elapsed: number; lastEdit?: number }>());
  const [draft, setDraft] = useState<Draft>();
  const [saving, setSaving] = useState(false);

  function publish(value: Draft | undefined) {
    current.current = value;
    setDraft(value);
  }

  function open(note?: Note) {
    const previous = current.current;
    const work = previous && historyWork.current.get(previous.saved.id);
    if (work) work.lastEdit = undefined;
    publish(note && { saved: note, source: note.source, session: ++nextSession.current });
  }

  function edit(source: string) {
    const value = current.current;
    if (!value || source === value.source) return;
    const time = Date.now();
    const work = historyWork.current.get(value.saved.id) ?? { elapsed: 0 };
    if (work.lastEdit !== undefined && time - work.lastEdit <= saveDeadline) {
      work.elapsed += time - work.lastEdit;
    }
    work.lastEdit = time;
    historyWork.current.set(value.saved.id, work);
    publish({
      ...value,
      source,
      firstEdit: value.firstEdit ?? time,
      lastEdit: time,
    });
  }

  function perform(operation: Operation): Promise<boolean> {
    const accruedAtStart = historyWork.current.get(operation.input.noteId)?.elapsed ?? 0;
    setSaving(true);
    const task = Promise.resolve().then(async () => {
      try {
        const saved = await (operation.kind === "save"
          ? library.saveNote(operation.input)
          : library.restoreNote(operation.input));
        const latest = current.current!;
        const source = operation.kind === "restore" ? saved.source : latest.source;
        const clean = source === saved.source;
        const checkpoint = operation.kind === "restore" || operation.input.checkpoint;
        if (checkpoint) {
          const work = historyWork.current.get(saved.id);
          if (work) work.elapsed = Math.max(0, work.elapsed - accruedAtStart);
        }
        publish({
          saved,
          source,
          session: operation.kind === "restore" ? ++nextSession.current : latest.session,
          firstEdit: clean ? undefined : latest.firstEdit,
          lastEdit: clean ? undefined : latest.lastEdit,
        });
        onSaved(saved);
        return true;
      } catch (error) {
        const remote = savedElsewhere(error);
        const code = error && typeof error === "object" && "code" in error ? error.code : undefined;
        publish({
          ...current.current!,
          issue: { message: libraryMessage(error, "Nie udało się zapisać notatki."), current: remote },
          retry: remote || code === "invalidInput" || code === "notFound" || code === "operationReused" ? undefined : operation,
        });
        return false;
      } finally {
        inflight.current = undefined;
        setSaving(false);
      }
    });
    inflight.current = task;
    return task;
  }

  async function save(checkpoint = false, change?: Pick<SaveNote, "title" | "folderId">, retry = false) {
    while (inflight.current) {
      if (!await inflight.current) return false;
    }
    const value = current.current;
    if (!value) return true;
    if (value.issue && (!retry || value.issue.current)) return false;
    if (value.retry) {
      if (!await perform(value.retry)) return false;
      return save(checkpoint, change);
    }
    checkpoint ||= (historyWork.current.get(value.saved.id)?.elapsed ?? 0) >= historyInterval;
    if (!checkpoint && !change && value.source === value.saved.source) {
      if (value.issue) publish({ ...value, issue: undefined, firstEdit: undefined, lastEdit: undefined });
      return true;
    }
    publish({ ...value, issue: undefined, firstEdit: undefined, lastEdit: undefined });
    return perform({
      kind: "save",
      input: {
        noteId: value.saved.id,
        expectedGeneration: value.saved.generation,
        source: value.source,
        operationId: crypto.randomUUID(),
        checkpoint,
        ...change,
      },
    });
  }

  async function flush() {
    while (inflight.current || current.current?.issue || (current.current && current.current.source !== current.current.saved.source)) {
      if (!await save()) return false;
    }
    return true;
  }

  async function snapshotForCompile() {
    if (!await flush()) return undefined;
    return current.current?.saved;
  }

  async function restore(revisionId: string) {
    if (!await flush()) return false;
    const value = current.current;
    if (!value) return false;
    return perform({
      kind: "restore",
      input: {
        noteId: value.saved.id,
        expectedGeneration: value.saved.generation,
        operationId: crypto.randomUUID(),
        revisionId,
      },
    });
  }

  function resolveConflict(keepDraft: boolean) {
    const value = current.current;
    const remote = value?.issue?.current;
    if (!value || !remote) return;
    if (!keepDraft) {
      open(remote);
      onSaved(remote);
      return;
    }
    publish({ ...value, saved: remote, issue: undefined, retry: undefined });
    void save(true);
  }

  useEffect(() => {
    if (!draft || saving || draft.issue) return;
    const now = Date.now();
    const autosaveAt = draft.source !== draft.saved.source && draft.firstEdit !== undefined && draft.lastEdit !== undefined
      ? Math.min(draft.firstEdit + saveDeadline, draft.lastEdit + idleDelay)
      : Infinity;
    const historyAt = (historyWork.current.get(draft.saved.id)?.elapsed ?? 0) >= historyInterval ? now : Infinity;
    const wakeAt = Math.min(autosaveAt, historyAt);
    if (!Number.isFinite(wakeAt)) return;
    const timer = window.setTimeout(() => { void save(historyAt <= Date.now()); }, Math.max(wakeAt - now, 0));
    return () => window.clearTimeout(timer);
  });

  function blocksClose() {
    const value = current.current;
    return Boolean(inflight.current || (value && (value.issue || value.source !== value.saved.source)));
  }

  return { draft, saving, open, edit, save, flush, snapshotForCompile, restore, resolveConflict, blocksClose };
}
