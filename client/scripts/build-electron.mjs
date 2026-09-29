import { randomUUID } from "node:crypto";
import { rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { spawnSync } from "node:child_process";

const root = path.resolve(import.meta.dirname, "..");
const generatedSource = path.join(root, "src/main/package-startup-smoke-build.generated.ts");
const buildId = process.env.ORBITCHAT_PACKAGE_STARTUP_SMOKE === "1" ? randomUUID() : null;
const generatedValue = buildId === null ? "null" : JSON.stringify(buildId);

await writeFile(
  generatedSource,
  `export const packageStartupSmokeBuildId: string | null = ${generatedValue};\n`,
  { flag: "wx" },
);

try {
  run(path.join(root, "node_modules/typescript/bin/tsc"), ["-p", "tsconfig.electron.json"]);
  run(path.join(root, "node_modules/vite/bin/vite.js"), [
    "build",
    "--config",
    "vite.preload.config.ts",
  ]);
} finally {
  await rm(generatedSource, { force: true });
}

function run(script, args) {
  const result = spawnSync(process.execPath, [script, ...args], { cwd: root, stdio: "inherit" });
  if (result.error || result.status !== 0)
    throw result.error ?? new Error(`${path.basename(script)} exited ${result.status}`);
}
