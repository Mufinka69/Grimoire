import { useState, type FormEvent } from "react";
import type { Folder } from "../../platform/contracts/library";
import type { PdfInfo } from "../../platform/contracts/pdf";
import { folderPath } from "./folderPath";

export function PdfMetadata({ document, folders, locked, onSubmit }: {
  document: PdfInfo;
  folders: readonly Folder[];
  locked: boolean;
  onSubmit(title: string, folderId: string | null): Promise<boolean>;
}) {
  const [open, setOpen] = useState(false);
  const [draftTitle, setTitle] = useState<string>();
  const [draftFolder, setFolder] = useState<string>();
  const title = draftTitle ?? document.title;
  const folder = draftFolder ?? document.folderId ?? "";

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!locked && title.trim() && await onSubmit(title, folder || null)) setOpen(false);
  }

  return (
    <div className="pdf-metadata">
      <button type="button" disabled={locked} aria-expanded={open} onClick={() => {
        setTitle(undefined);
        setFolder(undefined);
        setOpen(!open);
      }}>Tytuł i folder</button>
      {open && <form className="library-form note-metadata" onSubmit={(event) => void submit(event)}>
        <label>Tytuł PDF<input required maxLength={240} value={title} onChange={(event) => setTitle(event.target.value)} /></label>
        <label>Folder PDF<select value={folder} onChange={(event) => setFolder(event.target.value)}>
          <option value="">Biblioteka główna</option>
          {folders.map(({ id }) => <option key={id} value={id}>{folderPath(id, folders)}</option>)}
        </select></label>
        <div className="editor-actions">
          <button type="submit" disabled={locked || !title.trim()}>Zapisz dane PDF</button>
          <button type="button" disabled={locked} onClick={() => setOpen(false)}>Anuluj</button>
        </div>
      </form>}
    </div>
  );
}
