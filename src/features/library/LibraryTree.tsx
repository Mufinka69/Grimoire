import { useRef, useState, type PointerEvent, type KeyboardEvent } from "react";
import { ChevronDown, ChevronRight, Ellipsis, FileText, Folder, FolderOpen, BookOpen, Star } from "lucide-react";
import { parent, type Entry, type Row } from "./tree";
import type { LibraryItem } from "../../platform/contracts/library";

export function EntryIcon({ entry, open }: { entry: Entry; open?: boolean }) {
  const Icon = entry.kind === "folder" ? open ? FolderOpen : Folder : entry.kind === "pdf" ? BookOpen : FileText;
  return <Icon className={"icon-" + entry.kind} size={16} aria-hidden="true" />;
}

export type Menu = { entry: Entry; x: number; y: number; trigger: HTMLElement };

interface TreeProps {
  rows: Row[];
  expanded: Set<string>;
  starred: string[];
  active?: string;
  current: string | null;
  busy: boolean;
  search: boolean;
  path(entry: Entry): string;
  onSelectFolder(id: string, revealInSearch?: boolean): void;
  onToggleExpand(id: string): void;
  onOpenDocument(entry: LibraryItem): void;
  onMenu(menu: Menu): void;
  onAction(action: "rename" | "delete", entry: Entry): void;
  onDrop(entry: Entry, id: string | null): void;
  onRoot(): void;
}

export function LibraryTree({ rows, expanded, starred, active, current, busy, search, path,
  onSelectFolder, onToggleExpand, onOpenDocument, onMenu, onAction, onDrop, onRoot }: TreeProps) {
  const [cursor, setCursor] = useState<string>();
  const [over, setOver] = useState<string>();
  const drag = useRef<{ id: number; x: number; y: number; moved: boolean } | null>(null);
  const suppressClick = useRef(false);
  const tree = useRef<HTMLDivElement>(null);
  const focused = rows.find(row => row.entry.id === cursor) ?? rows[0];

  function key(event: KeyboardEvent<HTMLButtonElement>, entry: Entry, i: number) {
    if (busy || event.ctrlKey || event.altKey || event.metaKey || event.nativeEvent.isComposing) return;
    if (event.key === "Escape" && drag.current) {
      event.preventDefault();
      cancelDrag();
      return;
    }
    let next = i;
    const folder = entry.kind === "folder" && !search;
    switch (event.key) {
      case "Home": next = 0; break;
      case "End": next = rows.length - 1; break;
      case "ArrowDown": next++; break;
      case "ArrowUp": next--; break;
      case "ArrowRight":
        if (folder && !expanded.has(entry.id)) onToggleExpand(entry.id);
        else if (folder && rows[i + 1]?.depth > rows[i].depth) next++;
        break;
      case "ArrowLeft":
        if (folder && expanded.has(entry.id)) onToggleExpand(entry.id);
        else next = rows.findIndex(row => row.entry.id === parent(entry));
        break;
      case " ":
        if (entry.kind === "folder") onSelectFolder(entry.id, search);
        else onOpenDocument(entry);
        break;
      case "Enter":
        if (entry.kind === "folder") {
          onSelectFolder(entry.id, search);
          if (!search && !expanded.has(entry.id)) onToggleExpand(entry.id);
        } else {
          onOpenDocument(entry);
        }
        break;
      case "F2": onAction("rename", entry); break;
      case "Delete": if (!event.repeat) onAction("delete", entry); break;
      case "F10":
      case "ContextMenu": {
        if (event.key === "F10" && !event.shiftKey) return;
        const { left, bottom } = event.currentTarget.getBoundingClientRect();
        onMenu({ entry, x: left, y: bottom, trigger: event.currentTarget });
        break;
      }
      default: return;
    }
    event.preventDefault();
    if (i !== next) tree.current?.querySelectorAll<HTMLButtonElement>('[role="treeitem"]')[next]?.focus();
  }

  function destination(event: PointerEvent) {
    return document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>("[data-folder]")?.dataset.folder;
  }

  function cancelDrag() {
    drag.current = null;
    setOver(undefined);
  }

  function pointerMove(event: PointerEvent<HTMLButtonElement>) {
    const start = drag.current;
    if (!start || start.id !== event.pointerId) return;
    if (!start.moved && Math.hypot(start.x - event.clientX, start.y - event.clientY) < 6) return;
    start.moved = true;
    suppressClick.current = true;
    setOver(destination(event));
    const scroll = tree.current?.parentElement;
    if (scroll) {
      const box = scroll.getBoundingClientRect();
      if (event.clientY < box.top + 16) scroll.scrollTop -= 14;
      if (event.clientY > box.bottom - 16) scroll.scrollTop += 14;
    }
  }

  return <>
    <button type="button" className="tree-root" onClick={onRoot} data-folder="" data-over={over === ""}
      title="Wybierz poziom główny lub upuść tu pozycję">{search ? "Wyniki" : "Wszystkie pliki"}</button>
    <div role="tree" ref={tree} className="library-list" aria-label="Foldery i dokumenty">
      {rows.map(({ entry, depth }, i) => {
        const folder = entry.kind === "folder";
        const open = folder && !search && expanded.has(entry.id);
        const Arrow = open ? ChevronDown : ChevronRight;
        const description = (folder ? "Folder" : entry.kind === "note" ? "Notatka LaTeX" : "PDF") + " · " + path(entry);
        const indent = Math.min(42, (depth - 1) * 14);
        return <div key={entry.id} className="tree-row" role="none"
          data-folder={folder ? entry.id : undefined} data-over={over === entry.id}
          onContextMenu={event => {
            event.preventDefault();
            if (busy) return;
            const trigger = event.currentTarget.querySelector<HTMLButtonElement>('[role="treeitem"]')!;
            trigger.focus({ preventScroll: true });
            onMenu({ entry, x: event.clientX, y: event.clientY, trigger });
          }}>
          {folder && !search && (
            <button
              type="button"
              className="tree-chevron"
              tabIndex={-1}
              disabled={busy}
              aria-label={(open ? "Zwiń " : "Rozwiń ") + entry.title}
              aria-expanded={open}
              style={{ marginLeft: indent + 2 }}
              onClick={event => {
                event.stopPropagation();
                onToggleExpand(entry.id);
              }}
            >
              <Arrow size={13} aria-hidden="true" />
            </button>
          )}
          <button type="button" role="treeitem" className={folder ? "folder-entry" : "document-entry"} title={description}
            aria-label={entry.title} aria-description={description} aria-level={depth}
            aria-expanded={folder && !search ? open : undefined} aria-current={active === entry.id || undefined}
            aria-selected={folder ? current === entry.id : active === entry.id}
            tabIndex={focused?.entry === entry ? 0 : -1} disabled={busy}
            style={folder && !search ? undefined : { paddingLeft: indent + (search ? 6 : 24) }}
            onFocus={() => setCursor(entry.id)}
            onClick={event => {
              if (suppressClick.current && event.detail) {
                suppressClick.current = false;
                return;
              }
              suppressClick.current = false;
              if (entry.kind === "folder") {
                onSelectFolder(entry.id, search);
              } else {
                onOpenDocument(entry);
              }
            }}
            onDoubleClick={event => {
              if (busy || entry.kind !== "folder" || search) return;
              event.preventDefault();
              onToggleExpand(entry.id);
            }}
            onKeyDown={event => key(event, entry, i)}
            onPointerDown={event => {
              suppressClick.current = false;
              if (busy || event.button !== 0 || !event.isPrimary || event.pointerType === "touch") return;
              drag.current = { id: event.pointerId, x: event.clientX, y: event.clientY, moved: false };
              event.currentTarget.setPointerCapture(event.pointerId);
            }}
            onPointerMove={pointerMove} onLostPointerCapture={cancelDrag} onPointerCancel={cancelDrag}
            onPointerUp={event => {
              if (drag.current?.id !== event.pointerId) return;
              const to = destination(event);
              if (!busy && drag.current.moved && to !== undefined) onDrop(entry, to || null);
              cancelDrag();
            }}>
            <EntryIcon entry={entry} open={open} />
            <span>{folder ? entry.title : <strong>{entry.title}</strong>}
              {search && <small>{path(entry)}</small>}</span>
            {starred.includes(entry.id) && <Star className="gold" size={12} aria-label="Ulubione" />}
          </button>
          <button type="button" className="tree-more" disabled={busy} aria-haspopup="menu" aria-label={"Opcje " + entry.title} tabIndex={-1}
            onClick={event => {
              const { right, bottom } = event.currentTarget.getBoundingClientRect();
              onMenu({ entry, x: right, y: bottom, trigger: event.currentTarget });
            }}><Ellipsis size={15} /></button>
        </div>;
      })}
    </div>
  </>;
}
