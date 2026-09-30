import { randomUUID } from "node:crypto";
import { rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { spawnSync } from "node:child_process";

import { createUpdateBuildConfig, renderUpdateBuildConfig } from "./update-build-config.mjs";

const root = path.resolve(import.meta.dirname, "..");
const generatedSources = [
  {
    path: path.join(root, "src/main/package-startup-smoke-build.generated.ts"),
    content: `export const packageStartupSmokeBuildId: string | null = ${JSON.stringify(
      process.env.ORBITCHAT_PACKAGE_STARTUP_SMOKE === "1" ? randomUUID() : null,
    )};\n`,
  },
  {
    path: path.join(root, "src/main/update-build-config.generated.ts"),
    content: renderUpdateBuildConfig(createUpdateBuildConfig(process.env)),
  },
];
const createdSources = [];

try {
  for (const source of generatedSources) {
    await writeFile(source.path, source.content, { flag: "wx" });
    createdSources.push(source.path);
  }
  run(path.join(root, "node_modules/typescript/bin/tsc"), ["-p", "tsconfig.electron.json"]);
  run(path.join(root, "node_modules/vite/bin/vite.js"), [
    "build",
    "--config",
    "vite.preload.config.ts",
  ]);
} finally {
  await Promise.all(createdSources.map((sourcePath) => rm(sourcePath, { force: true })));
}

function run(script, args) {
  const result = spawnSync(process.execPath, [script, ...args], { cwd: root, stdio: "inherit" });
  if (result.error || result.status !== 0)
    throw result.error ?? new Error(`${path.basename(script)} exited ${result.status}`);
}
