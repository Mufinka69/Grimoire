import { LIBRARY_PAGE_SIZE, type Folder, type LibraryItem } from "../../platform/contracts/library";

export type Entry = LibraryItem | (Folder & { kind: "folder" });
export type Row = { entry: Entry; depth: number };

export function parent(entry: Entry) {
  return entry.kind === "folder" ? entry.parentId : entry.folderId ?? null;
}

export async function pages<T>(read: (offset: number) => Promise<readonly T[]>, current = () => true) {
  const values: T[] = [];
  for (;;) {
    const page = await read(values.length);
    values.push(...page);
    if (!current() || page.length < LIBRARY_PAGE_SIZE) return values;
  }
}

export function treeIndex(folders: readonly Folder[], items: readonly LibraryItem[]) {
  const byId = new Map<string, Entry>();
  const children = new Map<string | null, Entry[]>();
  function add(entry: Entry) {
    byId.set(entry.id, entry);
    const id = parent(entry);
    const group = children.get(id) ?? [];
    group.push(entry);
    children.set(id, group);
  }
  for (const folder of folders) add({ ...folder, kind: "folder" });
  items.forEach(add);

  function ancestors(id: string | null) {
    const result = new Set<string>();
    while (id && !result.has(id)) {
      result.add(id);
      const entry = byId.get(id);
      id = entry?.kind === "folder" ? entry.parentId : null;
    }
    return result;
  }

  function trail(id: string | null): Folder[] {
    const chain: Folder[] = [];
    const visited = new Set<string>();
    while (id && !visited.has(id)) {
      visited.add(id);
      const entry = byId.get(id);
      if (!entry || entry.kind !== "folder") break;
      chain.push(entry);
      id = entry.parentId;
    }
    return chain.reverse();
  }

  const paths = new Map<string, string>();
  function path(id: string | null) {
    if (!id) return "Biblioteka główna";
    const pending = new Set<string>();
    let cursor: string | null = id;
    while (cursor && !paths.has(cursor) && !pending.has(cursor)) {
      pending.add(cursor);
      const entry: Entry | undefined = byId.get(cursor);
      cursor = entry ? parent(entry) : null;
    }
    let prefix = cursor ? paths.get(cursor) : "";
    for (const key of [...pending].reverse()) {
      prefix = (prefix ? prefix + " / " : "") + (byId.get(key)?.title ?? "—");
      paths.set(key, prefix);
    }
    return paths.get(id)!;
  }

  function rows(expanded: Set<string>) {
    const result: Row[] = [];
    const stack: Row[] = [];
    function push(id: string | null, depth: number) {
      const group = children.get(id) ?? [];
      for (let i = group.length - 1; i >= 0; --i) stack.push({ entry: group[i], depth });
    }
    push(null, 1);
    while (stack.length) {
      const row = stack.pop()!;
      result.push(row);
      if (row.entry.kind === "folder" && expanded.has(row.entry.id)) push(row.entry.id, row.depth + 1);
    }
    return result;
  }

  function matches(query: string, hits: readonly LibraryItem[]) {
    const needle = query.toLocaleLowerCase("pl");
    const ids = new Set(hits.map(item => item.id));
    return [...byId.values()].filter(entry => ids.has(entry.id) || entry.title.toLocaleLowerCase("pl").includes(needle))
      .sort((a, b) => Number(a.kind === "folder") - Number(b.kind === "folder"))
      .map(entry => ({ entry, depth: 1 }));
  }

  return { byId, children, ancestors, trail, rows, matches, path };
}
