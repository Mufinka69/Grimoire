import { Channel, invoke } from "@tauri-apps/api/core";
import type { TexCompilePort, TexExportPort, TexPhase } from "../contracts/tex";

export function createDesktopTexExport(): TexExportPort {
  return { exportTex: (input) => invoke("tex_export", { input }) };
}

export function createDesktopTexCompiler(): TexCompilePort {
  return {
    available: () => invoke("tex_compile_available"),
    compile(input, onProgress) {
      const channel = new Channel<TexPhase>();
      channel.onmessage = onProgress;
      return invoke("tex_compile_note", { input, onProgress: channel });
    },
    cancel: (operationId) => invoke("tex_cancel_compile", { operationId }),
    readRange: (artifactId, begin, end) => invoke("tex_read_artifact", { artifactId, begin, end }),
  };
}
