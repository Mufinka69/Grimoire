import React from "react";
import ReactDOM from "react-dom/client";
import App from "./app/App";
import { createMemoryLibrary } from "./platform/memory/library";
import { createDesktopLibrary, createDesktopLifecycle, isDesktop } from "./platform/tauri/desktop";
import { createDesktopPdfIndex, createDesktopPdfLibrary, createDesktopPdfReading } from "./platform/tauri/pdf";
import { createDesktopTexCompiler, createDesktopTexExport } from "./platform/tauri/tex";

const nativeAvailable = isDesktop();
const library = nativeAvailable ? createDesktopLibrary() : createMemoryLibrary();
const desktopLifecycle = nativeAvailable ? createDesktopLifecycle() : undefined;
const pdf = nativeAvailable ? { library: createDesktopPdfLibrary(), index: createDesktopPdfIndex(), reading: createDesktopPdfReading() } : undefined;
const texExport = nativeAvailable ? createDesktopTexExport() : undefined;
const compiler = nativeAvailable ? createDesktopTexCompiler() : undefined;

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App library={library} nativeAvailable={nativeAvailable} desktopLifecycle={desktopLifecycle} pdf={pdf} texExport={texExport} compiler={compiler} />
  </React.StrictMode>,
);
