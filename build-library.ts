/// <reference types="bun-types" />

import { access, rm } from "node:fs/promises";

import manifest from "./package.json" with { type: "json" };
import wasmManifest from "./wasm/package.json" with { type: "json" };

const debugMaps = Bun.argv.includes("--sourcemap");
const browserEngines = Object.keys(wasmManifest.dependencies);
const browserImports = new Set([
  ...browserEngines,
  ...Object.keys(wasmManifest.peerDependencies),
]);

for (const { outdir, entrypoints } of [
  { outdir: "dist", entrypoints: ["src/index.ts"] },
  { outdir: "wasm/dist", entrypoints: ["src/wasm.ts", "src/vite.ts"] },
]) {
  await rm(outdir, { recursive: true, force: true });
  const result = await Bun.build({
    entrypoints,
    outdir,
    target: "node",
    packages: "external",
    naming: "[name].mjs",
    sourcemap: debugMaps ? "linked" : "none",
    dts: true,
  });
  for (const output of result.outputs) {
    if (!debugMaps && output.path.endsWith(".map")) {
      throw new Error(`Unexpected source map in ${output.path}`);
    }
    if (!/\.[cm]?[jt]s$/u.test(output.path)) continue;
    const source = await output.text();
    if (!debugMaps && /\/[/*][#@]\s*sourceMappingURL=/u.test(source)) {
      throw new Error(`Unexpected source map reference in ${output.path}`);
    }
    if (outdir === "dist") continue;
    if (output.path.endsWith(".mjs")) {
      for (const { path } of new Bun.Transpiler({ loader: "js" }).scanImports(
        source,
      )) {
        if (!browserImports.has(path)) {
          throw new Error(`Unexpected browser dependency: ${path}`);
        }
      }
    }
    if (!output.path.endsWith(".mts")) continue;
    // Shared interfaces derive from native engines. Resolve their types from
    // the equivalent browser dependencies so consumers need no native addons.
    let types = source;
    for (const browser of browserEngines) {
      const native = browser.replace(/-wasm$/u, "");
      types = types.replaceAll(`from "${native}"`, `from "${browser}"`);
    }
    await Bun.write(output.path, types);
  }
}

// Bun can omit typed bundles while still emitting JS and declarations.
await access(manifest.exports["."].aot);
await access(`wasm/${wasmManifest.exports["./vite"].aot}`);
