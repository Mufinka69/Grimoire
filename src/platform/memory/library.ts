import { LIBRARY_PAGE_SIZE, REVISION_PAGE_SIZE } from "../contracts/library";
import type { Folder, LibraryError, LibraryItem, LibraryPort, Note, NoteRevision, RestoreNote, SaveNote } from "../contracts/library";

const sampleItems: readonly LibraryItem[] = [
  { id: "11111111-1111-4111-8111-111111111111", title: "Granice ciągów", kind: "note" },
];

const encoder = new TextEncoder();
const error = (code: string, message: string, current?: Note): LibraryError => ({ code, message, current });

function title(value: string) {
  const clean = value.trim();
  if (!clean || encoder.encode(clean).length > 240 || /[\u0000-\u001f\u007f-\u009f]/u.test(clean)) {
    throw error("invalidInput", "Nieprawidłowy tytuł.");
  }
  return clean;
}

function paginate<T>(values: T[], offset: number, size: number) {
  if (!Number.isInteger(offset) || offset < 0 || offset > 1_000_000) {
    throw error("invalidInput", "Nieprawidłowa strona.");
  }
  return values.slice(offset, offset + size);
}

function tokens(text: string) {
  return text.toLowerCase().normalize("NFD").replace(/\p{Mark}/gu, "").match(/[\p{Letter}\p{Number}]+/gu) ?? [];
}

function containsPhrase(text: string, query: string[]) {
  return tokens(text).some((term, index, terms) =>
    term === query[0] && query.every((value, position) => terms[index + position] === value)
  );
}

export function createMemoryLibrary(items = sampleItems): LibraryPort {
  const notes = new Map<string, Note>();
  const others: LibraryItem[] = [];
  const folders = new Map<string, Folder>();
  const trash = new Set<string>();
  const histories = new Map<string, NoteRevision[]>();
  const last = new Map<string, { id: string; fingerprint: string }>();
  const revisionOperations = new Map<string, Set<string>>();

  for (const item of items) {
    if (item.kind === "note") {
      notes.set(item.id, { ...item, kind: "note", folderId: item.folderId ?? null, source: "", generation: 0 });
    } else {
      others.push({ ...item });
    }
  }

  function folderExists(id: string | null) {
    if (id !== null && (!folders.has(id) || trash.has(id))) throw error("notFound", "Nie znaleziono folderu.");
  }

  function read(noteId: string): Note {
    const note = notes.get(noteId);
    if (!note || trash.has(noteId)) throw error("notFound", "Nie znaleziono notatki.");
    return { ...note };
  }

  function entries() {
    return [...Array.from(notes.values(), ({ id, title, kind, folderId }) => ({ id, title, kind, folderId })), ...others]
      .sort((a, b) => a.title.localeCompare(b.title, "pl") || a.id.localeCompare(b.id));
  }

  function all() { return entries().filter(item => !trash.has(item.id)); }

  function checkEdit(note: Note, input: SaveNote | RestoreNote, fingerprint: string) {
    if (!Number.isSafeInteger(input.expectedGeneration) || input.expectedGeneration < 0 || !input.operationId) {
      throw error("invalidInput", "Nieprawidłowe dane operacji.");
    }
    const previous = last.get(note.id);
    if (previous?.id === input.operationId) {
      if (previous.fingerprint !== fingerprint) throw error("operationReused", "Identyfikator operacji był już użyty.");
      return true;
    }
    if (input.expectedGeneration !== note.generation) {
      throw error("generationConflict", "Notatka ma już inną zapisaną wersję.", note);
    }
    if (revisionOperations.get(note.id)?.has(input.operationId)) {
      throw error("operationReused", "Identyfikator operacji był już użyty.");
    }
    return false;
  }

  function checkpoint(note: Note, operationId: string) {
    const revisions = histories.get(note.id) ?? [];
    if (revisions[0]?.source === note.source) return;
    revisions.unshift({
      id: crypto.randomUUID(),
      noteId: note.id,
      generation: note.generation,
      source: note.source,
      createdAt: new Date().toISOString(),
    });
    histories.set(note.id, revisions);
    const operations = revisionOperations.get(note.id) ?? new Set<string>();
    operations.add(operationId);
    revisionOperations.set(note.id, operations);
  }

  function commit(note: Note, operationId: string, fingerprint: string) {
    notes.set(note.id, note);
    last.set(note.id, { id: operationId, fingerprint });
    return { ...note };
  }

  return {
    async renameFolder(id, name) {
      folderExists(id);
      folders.get(id)!.title = title(name);
    },
    async listTrash(offset = 0) {
      return paginate([...entries(), ...Array.from(folders.values(), ({id, title, parentId}) =>
        ({ id, title, folderId: parentId, kind: "folder" as const }))].filter(e => trash.has(e.id)), offset, LIBRARY_PAGE_SIZE);
    },
    async setTrashed({id, kind, trashed}) {
      const folder = kind === "folder" ? folders.get(id) : undefined;
      const doc = entries().find(e => e.id === id && e.kind === kind);
      if ((!folder && !doc) || trash.has(id) === trashed) throw error("notFound", "Nie znaleziono pozycji.");
      if (trashed && folder && (all().some(e => e.folderId === id)
          || Array.from(folders.values()).some(f => !trash.has(f.id) && f.parentId === id))) {
        throw error("notEmpty", "Najpierw przenieś lub usuń zawartość folderu.");
      }
      if (trash.has(folder?.parentId ?? doc?.folderId ?? "")) throw error("parentTrashed", "Najpierw przywróć folder nadrzędny.");
      if (trashed) trash.add(id);
      else trash.delete(id);
    },
    async list(offset = 0) {
      return paginate(all(), offset, LIBRARY_PAGE_SIZE).map((item) => ({ ...item }));
    },
    async listFolders(offset = 0) {
      const result = Array.from(folders.values()).filter(f => !trash.has(f.id)).sort((a, b) => a.title.localeCompare(b.title, "pl") || a.id.localeCompare(b.id));
      return paginate(result, offset, LIBRARY_PAGE_SIZE).map((folder) => ({ ...folder }));
    },
    async createFolder(input) {
      folderExists(input.parentId);
      const folder = { id: crypto.randomUUID(), title: title(input.title), parentId: input.parentId };
      folders.set(folder.id, folder);
      return { ...folder };
    },
    async moveFolder(input) {
      folderExists(input.folderId);
      folderExists(input.parentId);
      for (let ancestor = input.parentId; ancestor !== null;) {
        if (ancestor === input.folderId) throw error("folderCycle", "Folder nie może zawierać samego siebie.");
        ancestor = folders.get(ancestor)?.parentId ?? null;
      }
      const folder = folders.get(input.folderId)!;
      folder.parentId = input.parentId;
      return { ...folder };
    },
    async createNote(input) {
      folderExists(input.folderId);
      const note: Note = {
        id: crypto.randomUUID(), title: title(input.title), kind: "note", folderId: input.folderId, source: "", generation: 0,
      };
      notes.set(note.id, note);
      return { ...note };
    },
    async openNote(noteId) {
      return read(noteId);
    },
    async saveNote(input) {
      if (encoder.encode(input.source).length > 1024 * 1024) throw error("invalidInput", "Zbyt długa notatka.");
      const note = read(input.noteId);
      const newTitle = input.title === undefined ? note.title : title(input.title);
      const newFolder = input.folderId === undefined ? note.folderId : input.folderId;
      const fingerprint = JSON.stringify(["save", input.expectedGeneration, input.source, input.checkpoint ?? false, input.title, "folderId" in input, input.folderId]);
      if (checkEdit(note, input, fingerprint)) return note;
      folderExists(newFolder);
      if (note.title !== newTitle || note.folderId !== newFolder || note.source !== input.source) {
        note.generation += 1;
      }
      note.title = newTitle;
      note.folderId = newFolder;
      note.source = input.source;
      if (input.checkpoint) checkpoint(note, input.operationId);
      return commit(note, input.operationId, fingerprint);
    },
    async listRevisions(noteId, offset = 0) {
      read(noteId);
      return paginate(histories.get(noteId) ?? [], offset, REVISION_PAGE_SIZE).map((revision) => ({ ...revision }));
    },
    async restoreNote(input) {
      const note = read(input.noteId);
      const fingerprint = JSON.stringify(["restore", input.expectedGeneration, input.revisionId]);
      if (checkEdit(note, input, fingerprint)) return note;
      const revision = histories.get(note.id)?.find(({ id }) => id === input.revisionId);
      if (!revision) throw error("notFound", "Nie znaleziono wersji.");
      if (note.source !== revision.source) {
        checkpoint(note, input.operationId);
        note.source = revision.source;
        note.generation += 1;
        checkpoint(note, input.operationId);
      }
      return commit(note, input.operationId, fingerprint);
    },
    async search(query, offset = 0) {
      if (encoder.encode(query).length > 240 || query.includes("\0")) {
        throw error("invalidInput", "Nieprawidłowe zapytanie.");
      }
      const phrase = tokens(query);
      const matches = !query.trim() ? all() : all().filter((item) =>
        containsPhrase(item.title, phrase) || containsPhrase(notes.get(item.id)?.source ?? "", phrase)
      );
      return paginate(matches, offset, LIBRARY_PAGE_SIZE).map((item) => ({ ...item }));
    },
  };
}
