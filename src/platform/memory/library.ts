import type { LibraryItem, LibraryPort } from "../contracts/library";

const sampleItems: readonly LibraryItem[] = [
  { id: "sample-limits", title: "Granice ciągów", kind: "note" },
];

export function createMemoryLibrary(items = sampleItems): LibraryPort {
  return {
    async list() {
      return items.map((item) => ({ ...item }));
    },
  };
}
