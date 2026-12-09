import React from "react";
import ReactDOM from "react-dom/client";
import App from "./app/App";
import { createMemoryLibrary } from "./platform/memory/library";
import { JobDemo } from "./features/workspace/JobDemo";
import { createDesktopJobs, createDesktopLibrary, isDesktop } from "./platform/tauri/desktop";

const nativeAvailable = isDesktop();
const library = nativeAvailable ? createDesktopLibrary() : createMemoryLibrary();
const desktopTools = nativeAvailable ? <JobDemo jobs={createDesktopJobs()} /> : undefined;

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App library={library} nativeAvailable={nativeAvailable} desktopTools={desktopTools} />
  </React.StrictMode>,
);
