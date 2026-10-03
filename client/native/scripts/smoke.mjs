import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdir, stat, writeFile } from "node:fs/promises";

// Own an isolated display. Never open windows on the user's session.
const display = spawn(
  process.argv[2] ?? process.env.XVFB_BINARY ?? "Xvfb",
  ["-displayfd", "3", "-screen", "0", "1280x800x24", "-nolisten", "tcp", "-ac"],
  { stdio: ["ignore", "ignore", "pipe", "pipe"] },
);
let error = "";
display.stderr.on("data", (data) => {
  error += data;
});
const timeout = setTimeout(() => display.kill(), 20_000);
let app;
try {
  const number = await Promise.race([
    once(display.stdio[3], "data").then(([data]) => data.toString().trim()),
    once(display, "exit").then(() => {
      throw new Error(error || "Xvfb failed to start");
    }),
  ]);
  await mkdir("artifacts", { recursive: true });
  const started = performance.now();
  app = spawn(process.execPath, ["dist/main.mjs", "--smoke"], {
    stdio: ["ignore", "pipe", "inherit"],
    env: {
      ...process.env,
      DISPLAY: `:${number}`,
      WAYLAND_DISPLAY: undefined,
      WAYLAND_SOCKET: undefined,
      XDG_RUNTIME_DIR: "/tmp/orbitchat-native-test-runtime",
      XDG_SESSION_TYPE: "x11",
      SLINT_BACKEND: process.env.ORBITCHAT_SMOKE_BACKEND ?? "winit-femtovg",
      ORBITCHAT_ISOLATED_DISPLAY: "1",
    },
  });
  const exited = once(app, "exit");
  let output = "",
    ready = false,
    screenshot;
  app.stdout.on("data", (data) => {
    process.stdout.write(data);
    output += data;
    if (ready || !output.includes("NATIVE_READY")) return;
    ready = true;
    console.log(
      `Ready after ${Math.round(performance.now() - started)} ms (mock data, isolated Xvfb).`,
    );
    screenshot = (async () => {
      await new Promise((resolve) => setTimeout(resolve, 250));
      const capture = spawn(
        "import",
        ["-display", `:${number}`, "-window", "OrbitChat", "artifacts/native-smoke.png"],
        { stdio: "inherit" },
      );
      const [code] = await once(capture, "exit");
      if (code !== 0) throw new Error(`Screenshot failed: ${code}`);
      if ((await stat("artifacts/native-smoke.png")).size < 1024)
        throw new Error("Empty screenshot");
    })();
    // Handle rejection immediately, then propagate it after app shutdown.
    screenshot.catch(() => undefined);
  });
  const appTimeout = setTimeout(() => app.kill(), 15_000);
  try {
    const [code] = await exited;
    if (code !== 0 || !ready)
      throw new Error(`Native smoke failed (exit=${code}, ready=${ready}).`);
    await screenshot;
    await writeFile("artifacts/native-smoke.log", output);
    console.log(
      "Native rendering, composer input, mock send and shutdown passed on isolated Xvfb.",
    );
  } finally {
    clearTimeout(appTimeout);
    app.kill();
  }
} finally {
  clearTimeout(timeout);
  app?.kill();
  display.kill();
}
