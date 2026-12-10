import type { Folder } from "../../platform/contracts/library";

export function folderPath(id: string | null | undefined, folders: readonly Folder[]) {
  const names: string[] = [];
  const visited = new Set<string>();
  while (id && !visited.has(id)) {
    visited.add(id);
    const folder = folders.find((entry) => entry.id === id);
    if (!folder) break;
    names.unshift(folder.title);
    id = folder.parentId;
  }
  return names.join(" / ") || "Biblioteka główna";
}
