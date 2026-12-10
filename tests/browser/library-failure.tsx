import { createRoot } from "react-dom/client";
import App from "../../src/app/App";
import { createMemoryLibrary } from "../../src/platform/memory/library";
import type { LibraryError } from "../../src/platform/contracts/library";

const code = new URLSearchParams(location.search).get("code") ?? "temporary";
const memoryLibrary = createMemoryLibrary();
if (code === "folders") {
  const folder = await memoryLibrary.createFolder({ title: "Folder próbny", parentId: null });
  await memoryLibrary.createNote({ title: "Notatka w folderze", folderId: folder.id });
}
let attempts = 0;
let folderAttempts = 0;
const library = {
  ...memoryLibrary,
  async list() {
    if (code !== "folders" && attempts++ === 0) {
      throw { code, message: "Syntetyczny błąd odczytu" } satisfies LibraryError;
    }
    return memoryLibrary.list();
  },
  async listFolders() {
    if (code === "folders" && folderAttempts++ === 0) {
      throw { code: "busy", message: "Syntetyczny błąd odczytu folderów" } satisfies LibraryError;
    }
    return memoryLibrary.listFolders();
  },
};

createRoot(document.getElementById("root")!).render(
  <App library={library} nativeAvailable={false} />,
);
