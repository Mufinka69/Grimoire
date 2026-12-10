import React from "react";
import ReactDOM from "react-dom/client";
import App from "./app/App";
import { createMemoryLibrary } from "./platform/memory/library";
import { createDesktopLibrary, createDesktopLifecycle, isDesktop } from "./platform/tauri/desktop";

const nativeAvailable = isDesktop();
const library = nativeAvailable ? createDesktopLibrary() : createMemoryLibrary();
const desktopLifecycle = nativeAvailable ? createDesktopLifecycle() : undefined;

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App library={library} nativeAvailable={nativeAvailable} desktopLifecycle={desktopLifecycle} />
  </React.StrictMode>,
);
