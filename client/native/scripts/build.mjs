import { build } from "esbuild";
import { mkdir, cp } from "node:fs/promises";

await mkdir(new URL("../dist", import.meta.url), { recursive: true });
await build({
  entryPoints: [new URL("../src/main.ts", import.meta.url).pathname],
  outdir: new URL("../dist", import.meta.url).pathname,
  outExtension: { ".js": ".mjs" },
  splitting: true,
  bundle: true,
  platform: "node",
  format: "esm",
  target: "node22",
  external: ["slint-ui", "@napi-rs/keyring", "@livekit/rtc-node"],
  nodePaths: [new URL("../node_modules", import.meta.url).pathname],
  sourcemap: true,
});
await cp(new URL("../ui", import.meta.url), new URL("../dist/ui", import.meta.url), {
  recursive: true,
});
await build({
  entryPoints: [new URL("../src/test-exports.ts", import.meta.url).pathname],
  outfile: new URL("../dist/test-exports.mjs", import.meta.url).pathname,
  bundle: true,
  platform: "node",
  format: "esm",
  target: "node22",
  external: ["@napi-rs/keyring"],
  nodePaths: [new URL("../node_modules", import.meta.url).pathname],
});
