// @ts-expect-error type error without @types/node package
import { readFileSync, readdirSync } from "node:fs";
// @ts-expect-error type error without @types/node package
import { createRequire } from "node:module";
// @ts-expect-error type error without @types/node package
import { dirname, join } from "node:path";
import type { Plugin } from "vite";

export function pdfProbeAssets(): Plugin {
  const require = createRequire(import.meta.url);
  const root = dirname(require.resolve("pdfjs-dist/package.json"));
  const files = new Map<string, string>([["LICENSE", join(root, "LICENSE")]]);
  for (const dir of ["cmaps", "standard_fonts"]) {
    for (const name of readdirSync(join(root, dir)) as string[]) {
      files.set(`${dir}/${name}`, join(root, dir, name));
    }
  }
  for (const name of [
    "jbig2_nowasm_fallback.js", "openjpeg_nowasm_fallback.js",
    "LICENSE_JBIG2", "LICENSE_OPENJPEG", "LICENSE_PDFJS_JBIG2", "LICENSE_PDFJS_OPENJPEG",
  ]) {
    files.set(`decoders/${name}`, join(root, "wasm", name));
  }
  let building = false;
  return {
    name: "pdf-probe-assets",
    configResolved(config) {
      building = config.command === "build";
    },
    buildStart() {
      if (!building) return;
      for (const [fileName, source] of files) {
        this.emitFile({ type: "asset", fileName: `pdfjs/${fileName}`, source: readFileSync(source) });
      }
    },
    configureServer(server) {
      server.middlewares.use("/pdfjs", (req, res, next) => {
        const name = req.url?.slice(1) ?? "";
        const file = files.get(name);
        if (!file) return next();
        res.setHeader("Content-Type", name.endsWith(".js") ? "text/javascript" : "application/octet-stream");
        res.end(readFileSync(file));
      });
    },
  };
}
