// Owns only a newly named disposable Compose project. Never targets the development stack.
import { spawn } from "node:child_process";
import { startWindowsServices, isHostedWindowsRunner } from "./windows-services.mjs";
import { redact } from "../../.github/scripts/test-evidence.mjs";
import { randomBytes } from "node:crypto";
import { cp, mkdir, writeFile, readFile, rm } from "node:fs/promises";
import path from "node:path";
const repository = path.resolve(import.meta.dirname, "../..");
const runId = randomBytes(5).toString("hex");
const project = `orbitchat-visual-${runId}`;
const evidence = path.join(repository, "client/artifacts/visual-stack", runId);
await mkdir(evidence, { recursive: true });
const env = {
  ...process.env,
  COMPOSE_PROJECT_NAME: project,
  DISABLE_TELEMETRY: "1",
  ORBITCHAT_E2E_RUN_ID: runId,
  POSTGRES_PASSWORD: randomBytes(24).toString("hex"),
  MINIO_ROOT_PASSWORD: randomBytes(24).toString("hex"),
  LIVEKIT_API_SECRET: randomBytes(24).toString("hex"),
  LIVEKIT_API_KEY: "visualkey",
  ORBITCHAT_ALLOWED_ORIGINS: '["http://127.0.0.1:5174"]',
  POSTGRES_DB: "orbitchat_visual",
  POSTGRES_USER: "orbitchat_visual",
  MINIO_ROOT_USER: "orbitchat_visual",
  API_HOST_PORT: "18000",
  MINIO_HOST_PORT: "19000",
};
// Desktop hosts may set this for their own Node helpers; Electron must launch as Electron.
delete env.ELECTRON_RUN_AS_NODE;
const secrets = [env.POSTGRES_PASSWORD, env.MINIO_ROOT_PASSWORD, env.LIVEKIT_API_SECRET];
const existingImage = process.env.ORBITCHAT_VISUAL_EXISTING_IMAGE;
if (existingImage && !/^orbitchat-visual:[0-9a-f]{10}$/.test(existingImage))
  throw new Error("Baseline reuse requires an explicitly named local disposable visual image");
const image = existingImage ?? `orbitchat-visual:${runId}`;
const override = path.join(evidence, "compose.visual.yaml");
const targetPlatform = process.env.ORBITCHAT_VISUAL_PLATFORM ?? process.platform;
if (!["linux", "win32"].includes(targetPlatform))
  throw new Error("Visual platform must be linux or win32");
if (targetPlatform === "win32" && process.platform !== "win32")
  throw new Error("Windows Electron requires a Windows host");
const native = targetPlatform === "win32";
if (existingImage && native) throw new Error("Existing-image baseline capture is Linux-only");
const integration = process.env.ORBITCHAT_E2E_SUITE === "integration";
if (integration && native) throw new Error("Service integration requires the isolated Linux stack");
const audioE2E = process.env.ORBITCHAT_AUDIO_E2E === "1";
if (audioE2E && (native || integration))
  throw new Error("Real-audio E2E requires the isolated Linux visual stack");
const renderProfile = process.env.ORBITCHAT_RENDER_PROFILE ?? (native ? "auto" : "software");
if (!["auto", "software", "gpu"].includes(renderProfile))
  throw new Error("Unknown rendering profile");
const gpuDevice = process.env.ORBITCHAT_GPU_DEVICE;
if (
  renderProfile === "gpu" &&
  !native &&
  !/^\/dev\/(?:dri\/renderD[0-9]+|dxg)$/.test(gpuDevice ?? "")
)
  throw new Error("GPU profile requires an explicitly provided Linux render device");
const wslGpu = renderProfile === "gpu" && gpuDevice === "/dev/dxg";
await writeFile(
  path.join(evidence, "owner.json"),
  JSON.stringify({ project, runId, githubRun: process.env.GITHUB_RUN_ID ?? null }),
);
let completed = false;
let cleanupFailure;
let commandFailure;
let activeChild;
let cancelled = false;
let cleaningUp = false;
for (const signal of ["SIGINT", "SIGTERM"])
  process.on(signal, () => {
    cancelled = true;
    activeChild?.kill();
  });

await writeFile(
  override,
  `services:
  postgres:
    ports: !override []
  redis:
    ports: !override []
  minio:
    ports: !override ${native ? '["127.0.0.1:19000:9000"]' : "[]"}
  livekit:
    ports: !override ${native ? '["127.0.0.1:7881:7881", "127.0.0.1:7882:7882/udp"]' : "[]"}
    ${native ? 'command: ["--dev", "--bind", "0.0.0.0", "--node-ip", "127.0.0.1", "--udp-port", "7882"]' : ""}
  api:
    ports: !override ${native ? '["127.0.0.1:18000:8000"]' : "[]"}
    environment:
      ORBITCHAT_LIVEKIT_PUBLIC_URL: wss://media.orbitchat.example
      ORBITCHAT_MINIO_PUBLIC_ENDPOINT: 127.0.0.1:19000
      ORBITCHAT_AUTH_RATE_LIMIT_ATTEMPTS: 100
  media-proxy:
    image: ${image}
    command: ["node", "scripts/integration-media-proxy.mjs"]
    user: "0:0"
    ports: ${native ? '["127.0.0.1:18443:443"]' : "[]"}
    networks:
      dev:
        aliases: [media.orbitchat.example]
  visual:
    image: ${image}
    environment:
      ORBITCHAT_E2E_RUN_ID: ${runId}
      ORBITCHAT_E2E_SUITE: ${integration ? "integration" : "visual"}
      ORBITCHAT_AUDIO_E2E: ${audioE2E ? "1" : "0"}
      ORBITCHAT_VISUAL_EXISTING_IMAGE: "${existingImage ?? ""}"
      ORBITCHAT_TEST_TRAY: "${process.env.ORBITCHAT_TEST_TRAY === "1" ? "1" : "0"}"
      ORBITCHAT_RENDER_PROFILE: ${renderProfile}
      ORBITCHAT_GPU_DEVICE: "${gpuDevice ?? ""}"
      ${wslGpu ? "GALLIUM_DRIVER: d3d12\n      LD_LIBRARY_PATH: /usr/lib/wsl/lib" : ""}
      ORBITCHAT_VISUAL_NEGATIVE: "${process.env.ORBITCHAT_VISUAL_NEGATIVE === "1" ? "1" : "0"}"
    ${renderProfile === "gpu" ? `devices: ["${gpuDevice}:${gpuDevice}"]` : ""}
    ${existingImage ? 'volumes: ["./client/tests:/app/tests:ro", "./client/playwright.visual.config.ts:/app/playwright.visual.config.ts:ro"]' : wslGpu ? 'volumes: ["/usr/lib/wsl/lib:/usr/lib/wsl/lib:ro", "/usr/lib/wsl/drivers:/usr/lib/wsl/drivers:ro"]' : ""}
    init: true
    security_opt: ["seccomp=./client/scripts/chromium-seccomp.json"]
    shm_size: 1gb
    networks: [dev]
`,
);
let runnerLog = "";
function run(
  command,
  args,
  { capture = false, cwd = repository, allowFailure = false, quiet = false } = {},
) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, {
      cwd,
      env,
      stdio: quiet ? "ignore" : ["ignore", "pipe", "pipe"],
      windowsHide: true,
    });
    activeChild = child;
    let output = "";
    const buffers = new Map();
    const consume = (stream, chunk, flush = false) => {
      let pending = (buffers.get(stream) ?? "") + String(chunk);
      const end = flush ? pending.length : pending.lastIndexOf("\n") + 1;
      const lines = pending.slice(0, end);
      pending = pending.slice(end);
      buffers.set(stream, pending.slice(-1048576));
      if (capture) output = (output + lines).slice(-16 * 1024 * 1024);
      else if (lines) {
        const safe = redact(lines, env);
        runnerLog = (runnerLog + safe).slice(-8 * 1024 * 1024);
        process.stdout.write(safe);
      }
    };
    child.stdout?.on("data", (chunk) => consume("stdout", chunk));
    child.stderr?.on("data", (chunk) => consume("stderr", chunk));
    child.on("close", () => {
      consume("stdout", "", true);
      consume("stderr", "", true);
    });
    child.on("error", (error) => {
      commandFailure ??= { command, exitCode: null, signal: null, error: error.message };
      reject(error);
    });
    child.on("close", (code, signal) => {
      if (activeChild === child) activeChild = undefined;
      if ((code === 0 && (!cancelled || cleaningUp)) || allowFailure) {
        resolve(output);
        return;
      }
      commandFailure ??= { command, exitCode: code, signal: signal ?? null };
      reject(new Error(`${command} failed (${signal ? `signal ${signal}` : `exit ${code}`})`));
    });
  });
}
const compose = [
  "compose",
  "--project-name",
  project,
  "--project-directory",
  repository,
  "-f",
  "compose.yaml",
  "-f",
  override,
];
let nativeServices;
let fontState;
const fontCommand = [
  "-NoProfile",
  "-NonInteractive",
  "-File",
  path.join(repository, "client/scripts/windows-font-rendering.ps1"),
];
try {
  if (native) {
    fontState = {
      inspected: JSON.parse(
        await run("pwsh.exe", [...fontCommand, "-Action", "Inspect"], { capture: true }),
      ),
    };
    if (isHostedWindowsRunner(env)) {
      // Save the original before mutation, so partial setup failures also restore it.
      fontState.restoreRequired = true;
      fontState.applied = JSON.parse(
        await run("pwsh.exe", [...fontCommand, "-Action", "Disable"], { capture: true }),
      );
    }
    // Electron's lazy download must finish before the per-scenario Playwright timeout.
    // Use the locked package's checksum-validating installer, also on a cold local checkout.
    await run(process.execPath, [path.join(repository, "client/node_modules/electron/install.js")]);
    // recordVideo requires Playwright's pinned encoder even when no Chromium browser is used.
    await run(process.execPath, [
      path.join(repository, "client/node_modules/playwright/cli.js"),
      "install",
      "ffmpeg",
    ]);
    nativeServices = await startWindowsServices({ repository, evidence, env, run });
    env.ORBITCHAT_E2E_MEDIA_SPKI = nativeServices.spki;
  } else {
    if (!existingImage)
      await run("docker", [
        "build",
        "--build-context",
        "repository=.",
        "--target",
        integration ? "visual-e2e" : "graphical-e2e",
        "-f",
        "client/Dockerfile.e2e",
        "-t",
        image,
        "client",
      ]);
    await run("docker", [...compose, "up", "--build", "--wait", "api", "media-proxy"]);
  }
  if (native) {
    Object.assign(env, {
      CI: "1",
      ELECTRON_TEST_MODE: "1",
      PLAYWRIGHT_HTML_OPEN: "never",
      VITE_SERVICE_MODE: "real",
      VITE_API_BASE_URL: "http://127.0.0.1:18000/api/v1/",
    });
    await run(
      "cmd.exe",
      [
        "/d",
        "/s",
        "/c",
        "npm run clean && npm run build:renderer -- --mode development && npm run build:electron",
      ],
      {
        cwd: path.join(repository, "client"),
      },
    );
    await run(
      process.execPath,
      [
        "node_modules/@playwright/test/cli.js",
        "test",
        "--config",
        "playwright.visual.config.ts",
        ...process.argv.slice(2),
      ],
      { cwd: path.join(repository, "client") },
    );
  } else {
    await run("docker", [
      ...compose,
      "run",
      "--name",
      `${project}-client`,
      "--no-deps",
      "visual",
      "node",
      "scripts/run-visual-container.mjs",
      ...process.argv.slice(2),
    ]);
  }
  completed = true;
} finally {
  cleaningUp = true;
  if (fontState?.restoreRequired) {
    try {
      fontState.restored = JSON.parse(
        await run(
          "pwsh.exe",
          [...fontCommand, "-Action", "Restore", "-Value", String(fontState.inspected.before)],
          { capture: true },
        ),
      );
    } catch (error) {
      cleanupFailure = error;
      fontState.restoreError = String(error);
    }
  }
  if (fontState)
    await writeFile(path.join(evidence, "font-rendering.json"), JSON.stringify(fontState, null, 2));
  if (!native) {
    const logs = await run("docker", [...compose, "logs", "--no-color"], {
      capture: true,
      allowFailure: true,
    });
    await writeFile(
      path.join(evidence, "backend-and-media.log"),
      secrets.reduce((text, secret) => text.replaceAll(secret, "[redacted]"), logs),
    );
  }
  if (native)
    await cp(
      path.join(repository, "client/artifacts/visual-e2e"),
      path.join(evidence, "visual-e2e"),
      { recursive: true },
    ).catch(() => undefined);
  if (!native)
    await run("docker", ["cp", `${project}-client:/app/artifacts/.`, evidence], {
      allowFailure: true,
    });
  if (!native && process.argv.some((argument) => argument.startsWith("--update-snapshots"))) {
    const baselines = path.join(repository, "client/tests/e2e/visual/baselines");
    await mkdir(baselines, { recursive: true });
    await run("docker", ["cp", `${project}-client:/app/tests/e2e/visual/baselines/.`, baselines], {
      allowFailure: true,
    });
  }
  if (native) {
    try {
      await nativeServices?.stop();
      const cleanup = JSON.parse(
        await readFile(path.join(evidence, "native-services.json"), "utf8"),
      );
      if (!cleanup.cleaned) cleanupFailure = new Error("Native service cleanup was not verified");
    } catch (error) {
      cleanupFailure = error;
    }
  } else {
    await run("docker", [...compose, "down", "--volumes", "--remove-orphans"], {
      allowFailure: true,
    });
    for (const resource of [
      ["ps", "-aq"],
      ["volume", "ls", "-q"],
      ["network", "ls", "-q"],
    ]) {
      try {
        const remaining = await run(
          "docker",
          [...resource, "--filter", `label=com.docker.compose.project=${project}`],
          { capture: true },
        );
        if (remaining.trim())
          cleanupFailure = new Error(`Disposable project still has ${resource[0]} resources`);
      } catch (error) {
        cleanupFailure = error;
      }
    }
  }
  await writeFile(
    path.join(evidence, "lifecycle.json"),
    JSON.stringify(
      {
        result: completed && !cleanupFailure ? "PASS" : "FAIL",
        platform: targetPlatform,
        profile: renderProfile,
        cancelled,
        commandFailure: commandFailure ?? null,
        destroyed: !cleanupFailure,
        gpuTest:
          renderProfile === "gpu"
            ? "executed; inspect GPU diagnostics for availability"
            : "SKIPPED — no explicit GPU passthrough profile",
        hardwareConfirmed: renderProfile === "gpu" && completed && !cleanupFailure,
      },
      null,
      2,
    ),
  );
  await writeFile(path.join(evidence, "test-runner.log"), runnerLog);
  await run(process.platform === "win32" ? "python" : "python3", [
    "client/scripts/sanitize-artifacts.py",
    evidence,
    "--purge-raw",
  ]);
  if (native)
    await rm(path.join(repository, "client/artifacts/visual-e2e"), {
      recursive: true,
      force: true,
    });
}

if (cleanupFailure) throw cleanupFailure;
