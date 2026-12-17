export interface LibraryItem {
  id: string;
  title: string;
  kind: "note" | "pdf";
  folderId?: string | null;
}

export interface Folder {
  id: string;
  title: string;
  parentId: string | null;
}

export interface Note extends LibraryItem {
  kind: "note";
  folderId: string | null;
  source: string;
  generation: number;
}

export interface NoteRevision {
  id: string;
  noteId: string;
  generation: number;
  source: string;
  createdAt: string;
}

export interface NewFolder {
  title: string;
  parentId: string | null;
}

export interface MoveFolder {
  folderId: string;
  parentId: string | null;
}

export interface NewNote {
  title: string;
  folderId: string | null;
}

export interface SaveNote {
  noteId: string;
  expectedGeneration: number;
  operationId: string;
  source: string;
  checkpoint?: boolean;
  title?: string;
  folderId?: string | null;
}

export interface RestoreNote {
  noteId: string;
  revisionId: string;
  expectedGeneration: number;
  operationId: string;
}

export const LIBRARY_PAGE_SIZE = 100;
export const REVISION_PAGE_SIZE = 10;

export type TrashEntry = Omit<LibraryItem, "kind"> & { kind: "note" | "pdf" | "folder" };

export interface LibraryPort {
  setTrashed(input: Pick<TrashEntry, "kind" | "id"> & { trashed: boolean }): Promise<void>;
  listTrash(offset?: number): Promise<readonly TrashEntry[]>;
  renameFolder(folderId: string, title: string): Promise<void>;
  list(offset?: number): Promise<readonly LibraryItem[]>;
  listFolders(offset?: number): Promise<readonly Folder[]>;
  createFolder(input: NewFolder): Promise<Folder>;
  moveFolder(input: MoveFolder): Promise<Folder>;
  createNote(input: NewNote): Promise<Note>;
  openNote(noteId: string): Promise<Note>;
  saveNote(input: SaveNote): Promise<Note>;
  listRevisions(noteId: string, offset?: number): Promise<readonly NoteRevision[]>;
  restoreNote(input: RestoreNote): Promise<Note>;
  search(query: string, offset?: number): Promise<readonly LibraryItem[]>;
}

export interface LibraryError {
  code: string;
  message: string;
  current?: Note;
}

export interface DesktopLifecyclePort {
  onCloseRequested(shouldAllow: () => Promise<boolean>, onCloseFailed: (error: unknown) => void): Promise<() => void>;
}
