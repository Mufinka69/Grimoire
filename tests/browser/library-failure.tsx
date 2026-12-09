import { createRoot } from "react-dom/client";
import App from "../../src/app/App";
import { createMemoryLibrary } from "../../src/platform/memory/library";
import type { LibraryError } from "../../src/platform/contracts/library";

const memoryLibrary = createMemoryLibrary();
const code = new URLSearchParams(location.search).get("code") ?? "temporary";
let attempts = 0;
const library = {
  async list() {
    if (attempts++ === 0) {
      throw { code, message: "Syntetyczny błąd odczytu" } satisfies LibraryError;
    }
    return memoryLibrary.list();
  },
};

createRoot(document.getElementById("root")!).render(
  <App library={library} nativeAvailable={false} />,
);
