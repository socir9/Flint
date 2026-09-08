import { setTimeout, clearTimeout } from "node:timers";
import { spawn } from "node:child_process";
import { mkdtemp, mkdir, writeFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
const [executable, output, ...args] = process.argv.slice(2);
if (!executable || !output)
  throw new Error("Usage: package-startup-smoke.mjs executable output-directory");
const profile = await mkdtemp(path.join(tmpdir(), "orbit-installed-smoke-"));
await mkdir(output, { recursive: true });
const env = { ...process.env, CI: "1", ELECTRON_TEST_MODE: "1", ORBITCHAT_TEST_USER_DATA: profile };
delete env.ELECTRON_RUN_AS_NODE;
delete env.ORBITCHAT_RENDERER_URL;
let logs = "";
const child = spawn(path.resolve(executable), args, {
  env,
  windowsHide: true,
  stdio: ["ignore", "pipe", "pipe"],
});
try {
  const ready = await new Promise((resolve, reject) => {
    const timer = setTimeout(
      () => reject(new Error("Installed application readiness timeout")),
      30000,
    );
    child.once("error", (error) => {
      clearTimeout(timer);
      reject(error);
    });
    child.once("exit", (code, signal) => {
      clearTimeout(timer);
      reject(
        new Error(`Installed application exited ${code ?? `on signal ${signal}`}; see startup.log`),
      );
    });
    const capture = (chunk) => {
      logs += String(chunk);
      const line = logs.match(/ORBITCHAT_TEST_READY (\{[^\n]+\})/);
      if (line) {
        clearTimeout(timer);
        resolve(JSON.parse(line[1]));
      }
    };
    child.stdout.on("data", capture);
    child.stderr.on("data", capture);
  });
  if (
    !ready.packaged ||
    !ready.hidden ||
    !ready.sandbox ||
    !ready.contextIsolation ||
    ready.nodeIntegration
  )
    throw new Error("Installed application startup/security mismatch");
  await writeFile(
    path.join(output, "startup.json"),
    JSON.stringify({ result: "PASS", ...ready }, null, 2),
  );
} finally {
  child.kill();
  if (child.exitCode === null)
    await new Promise((resolve) => {
      const timer = setTimeout(resolve, 5000);
      child.once("exit", () => {
        clearTimeout(timer);
        resolve();
      });
    });
  await writeFile(path.join(output, "startup.log"), logs);
  await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
