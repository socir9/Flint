import { spawnSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { executeEvidence } from "../../.github/scripts/test-evidence.mjs";
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
process.chdir(root);
const project = "orbit-wayland-" + process.pid;
const container = project + "-arch";
const image = process.env.ORBITCHAT_ARCH_IMAGE || project;
const output = "client/artifacts/arch/installed-share";
mkdirSync(output, { recursive: true });
const compose = [
  "compose",
  "--project-directory",
  root,
  "-p",
  project,
  "-f",
  "compose.test.yaml",
  "-f",
  "client/scripts/wayland-test.compose.yaml",
  "--profile",
  "test",
];
function run(args) {
  const result = spawnSync("docker", args, { stdio: "inherit", windowsHide: true });
  if (result.status !== 0)
    throw new Error("Docker command failed: " + args[0] + " (" + result.status + ")");
}
try {
  if (!process.env.ORBITCHAT_ARCH_IMAGE)
    run(["build", "-f", "client/Dockerfile.arch", "-t", image, "."]);
  run([...compose, "up", "-d", "--build", "api-test"]);
  run([
    "run",
    "-d",
    "--name",
    container,
    "--init",
    "--shm-size=1g",
    "--security-opt",
    "seccomp=client/scripts/chromium-seccomp.json",
    "--network",
    "bridge",
    image,
    "sleep",
    "infinity",
  ]);
  run([
    "exec",
    "-e",
    "VITE_SERVICE_MODE=real",
    "-e",
    "VITE_API_BASE_URL=http://127.0.0.1:18000/api/v1/",
    container,
    "bash",
    "-lc",
    "npm run dist:arch",
  ]);
  run(["network", "disconnect", "bridge", container]);
  run(["network", "connect", project + "_test", container]);
  run([
    "exec",
    container,
    "bash",
    "-lc",
    "sudo pacman -U --noconfirm /workspace/dist/arch/*.pkg.tar.zst",
  ]);
  for (const scenario of ["normal", "denied", "backend", "pipewire"]) {
    const dest = path.join(output, scenario);
    mkdirSync(dest, { recursive: true });
    const code = await executeEvidence(path.join(dest, "process.json"), "docker", [
      "exec",
      "-e",
      "ORBITCHAT_PORTAL_FAILURE=" + (scenario === "normal" ? "" : scenario),
      container,
      "bash",
      "-lc",
      "timeout 210s dbus-run-session -- bash scripts/arch-wayland-smoke.sh --screen-share",
    ]);
    // Only test-owned numeric/boolean summaries and daemon logs; no application profiles.
    run(["cp", container + ":/workspace/client/artifacts/arch/screen-share/.", dest]);
    if (code !== 0) throw new Error("Installed Wayland scenario failed: " + scenario);
  }
} finally {
  spawnSync("docker", ["rm", "-f", container], { stdio: "inherit", windowsHide: true });
  spawnSync("docker", [...compose, "down", "--volumes", "--remove-orphans"], {
    stdio: "inherit",
    windowsHide: true,
  });
}
