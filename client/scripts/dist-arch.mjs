import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync } from "node:fs";
import path from "node:path";

if (process.platform !== "linux" || process.arch !== "x64" || !existsSync("/etc/arch-release"))
  throw new Error(
    "dist:arch requires an x86_64 Arch Linux build environment (client/Dockerfile.arch)",
  );
const output = path.resolve("../dist/arch");
mkdirSync(output, { recursive: true });
for (const name of readdirSync(output)) {
  if (name.endsWith(".pkg.tar.zst") || name === "SHA256SUMS.txt") rmSync(path.join(output, name));
}
function run(command, args) {
  const result = spawnSync(command, args, { stdio: "inherit" });
  if (result.error || result.status !== 0)
    throw result.error ?? new Error(`${command} exited ${result.status}`);
}
run("npm", ["run", "icons"]);
run("npm", ["run", "build"]);
// FPM's pacman target supports real zstd compression in the pinned builder.
run("node_modules/.bin/electron-builder", ["--linux", "pacman", "--x64", "--publish", "never"]);
const { version } = JSON.parse(readFileSync("package.json", "utf8"));
run("bash", [
  "scripts/verify-arch-package.sh",
  `${output}/orbitchat_${version}_x86_64.pkg.tar.zst`,
]);
