import { renderArguments, assertRenderProfile } from "./render-profile.mjs";
import { spawn, execFileSync } from "node:child_process";
import { mkdir, writeFile, mkdtemp, rm } from "node:fs/promises";
import { setTimeout as delay } from "node:timers/promises";
const out = "/app/artifacts/package-smoke";
await mkdir(out, { recursive: true });
const userData = await mkdtemp("/tmp/orbit-package-profile-");
const executable = process.env.ORBITCHAT_PACKAGE_EXECUTABLE ?? "/packages/linux-unpacked/orbitchat";
const env = { ...process.env, ORBITCHAT_TEST_USER_DATA: userData, ORBITCHAT_PACKAGE_INPUT: "1" };
delete env.ORBITCHAT_RENDERER_URL;
delete env.ELECTRON_RUN_AS_NODE;
const profile = process.env.ORBITCHAT_RENDER_PROFILE ?? "software";
const child = spawn(executable, renderArguments(profile), {
  env,
  stdio: ["ignore", "pipe", "pipe"],
});
const logs = [];
child.stdout.on("data", (x) => logs.push(String(x)));
child.stderr.on("data", (x) => logs.push(String(x)));
let launchError;
child.on("error", (error) => {
  launchError = error;
});
const run = (command, args) =>
  execFileSync(command, args, { encoding: "utf8", timeout: 15000 }).trim();
try {
  let window;
  const deadline = Date.now() + 30000;
  while (Date.now() < deadline) {
    if (launchError) throw launchError;
    if (child.exitCode !== null)
      throw new Error(`Package exited ${child.exitCode}: ${logs.join("")}`);
    try {
      const candidates = run("xdotool", [
        "search",
        "--all",
        "--pid",
        String(child.pid),
        "--name",
        ".*",
      ]).split("\n");
      window = candidates.find((candidate) => {
        const geometry = run("xdotool", ["getwindowgeometry", "--shell", candidate]);
        return (
          Number(geometry.match(/WIDTH=(\d+)/)?.[1]) >= 720 &&
          Number(geometry.match(/HEIGHT=(\d+)/)?.[1]) >= 560
        );
      });
    } catch {
      /* bounded window readiness */
    }
    if (window && logs.join("").includes("ORBITCHAT_TEST_READY")) break;
    await delay(100);
  }
  if (!window) throw new Error("Packaged window did not appear within 30 seconds");
  const readyLine = logs.join("").match(/ORBITCHAT_TEST_READY (\{[^\n]+\})/);
  if (!readyLine) throw new Error("Missing packaged runtime readiness");
  const ready = JSON.parse(readyLine[1]);
  await writeFile(
    out + "/rendering-attempt.json",
    JSON.stringify({ profile, actual: ready.rendering }, null, 2),
  );
  assertRenderProfile(profile, ready.rendering);
  if (profile === "gpu" && JSON.stringify(ready.rendering.pixel) !== "[64,128,191,255]")
    throw new Error("GPU context did not render the expected actual pixel");
  await writeFile(
    out + "/rendering.json",
    JSON.stringify({ result: "PASS", profile, actual: ready.rendering }, null, 2),
  );
  run("xdotool", ["windowmap", "--sync", window]);
  run("xdotool", ["windowmove", "--sync", window, "80", "80"]);
  run("xdotool", ["windowsize", "--sync", window, "1000", "740"]);
  run("xdotool", ["windowfocus", "--sync", window]);
  if (run("xdotool", ["getwindowfocus"]) !== window) throw new Error("Focus not acquired");
  let received = false;
  const inputDeadline = Date.now() + 15000;
  while (Date.now() < inputDeadline && !received) {
    run("xdotool", ["mousemove", "--window", window, "700", "410", "click", "1"]);
    run("xdotool", ["key", "ctrl+a"]);
    run("xdotool", ["type", "--clearmodifiers", "orbit-package-input"]);
    run("xdotool", ["key", "ctrl+a", "ctrl+c"]);
    await delay(100);
    try {
      received = run("xclip", ["-o", "-selection", "clipboard"]) === "orbit-package-input";
    } catch {
      /* The renderer may not have committed its first input yet. */
    }
    if (!received) await delay(100);
  }
  if (!received) throw new Error("Packaged input field did not receive mouse/keyboard input");
  run("xdotool", ["key", "Right"]);

  run("ffmpeg", [
    "-y",
    "-f",
    "x11grab",
    "-video_size",
    "1920x1080",
    "-i",
    process.env.DISPLAY,
    "-frames:v",
    "1",
    `${out}/package-input.png`,
  ]);
  await writeFile(
    `${out}/result.json`,
    JSON.stringify(
      {
        result: "PASS",
        executable,
        window,
        display: process.env.DISPLAY,
        focus: true,
        keyboard: "xdotool type",
        mouse: "xdotool click",
        resize: run("xdotool", ["getwindowgeometry", "--shell", window]),
        remoteDebugging: false,
      },
      null,
      2,
    ),
  );
} finally {
  child.kill("SIGTERM");
  if (child.exitCode === null)
    await Promise.race([
      new Promise((resolve) => child.once("exit", resolve)),
      delay(5000).then(() => child.kill("SIGKILL")),
    ]);
  await writeFile(`${out}/electron.log`, logs.join(""));
  await rm(userData, { recursive: true, force: true });
}
