import { spawn } from "node:child_process";
import console from "node:console";
import { createHash, randomBytes, X509Certificate } from "node:crypto";
import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { clearTimeout, setTimeout } from "node:timers";
import { sanitizeCameraEvidence, selectCameraResultPath } from "./camera-evidence.mjs";

const root = path.resolve(import.meta.dirname, "../..");
const guestContainer = "role-a-55-58-guest-20260927-a";
const runId = randomBytes(5).toString("hex");
const project = `orbitchat-camera-${runId}`;
const image = `orbitchat-camera:${runId}`;
const evidenceDir = path.join(root, "client/artifacts/camera-guest", runId);
const guestOutputDir = `/tmp/orbitchat-camera-${runId}`;
const override = path.join(evidenceDir, "compose.camera.yaml");
const manifest = path.join(evidenceDir, "camera-run.json");
const records = {
  result: "FAIL",
  guestContainer,
  project,
  image,
  steps: [],
  platform: process.platform,
};
const secrets = {
  POSTGRES_PASSWORD: randomBytes(24).toString("hex"),
  MINIO_ROOT_PASSWORD: randomBytes(24).toString("hex"),
  LIVEKIT_API_SECRET: randomBytes(24).toString("hex"),
};
const env = {
  ...process.env,
  ...secrets,
  DISABLE_TELEMETRY: "1",
  COMPOSE_PROJECT_NAME: project,
  POSTGRES_USER: "orbitchat_camera",
  POSTGRES_DB: "orbitchat_camera",
  MINIO_ROOT_USER: "orbitchat_camera",
  LIVEKIT_API_KEY: "camerakey",
  ORBITCHAT_ALLOWED_ORIGINS: '["http://127.0.0.1:5174"]',
};
delete env.ELECTRON_RUN_AS_NODE;
const compose = [
  "compose",
  "--project-name",
  project,
  "--project-directory",
  root,
  "-f",
  "compose.yaml",
  "-f",
  override,
];
let networkJoined = false;
let guestOutputReady = false;
let bridge;
let bridgePid;

async function save() {
  const temporary = `${manifest}.tmp`;
  await writeFile(temporary, JSON.stringify(records, null, 2));
  await rename(temporary, manifest);
}

function processResult(command, args, options = {}) {
  return new Promise((resolve) => {
    const child = spawn(command, args, {
      cwd: options.cwd ?? root,
      env: options.env ?? env,
      stdio: [
        options.input ? "pipe" : "ignore",
        options.captureStdout ? "pipe" : "ignore",
        "ignore",
      ],
      windowsHide: true,
    });
    const stdout = [];
    let bytes = 0;
    let failed = false;
    child.stdout?.on("data", (data) => {
      bytes += data.length;
      if (bytes > 1024 * 1024) {
        failed = true;
        child.kill();
      } else stdout.push(data);
    });
    child.once("error", () => {
      failed = true;
    });
    child.once("close", (code) =>
      resolve({
        code: failed ? -1 : (code ?? 1),
        stdout: Buffer.concat(stdout).toString("utf8"),
      }),
    );
    if (options.input) child.stdin?.end(options.input);
  });
}

async function step(name, command, args, options) {
  const result = await processResult(command, args, options);
  records.steps.push({ name, command: [command, ...args].join(" "), exitCode: result.code });
  await save();
  if (result.code !== 0) throw new Error(`${name} exited ${result.code}`);
  console.log(`${name}: exit 0`);
  return result.stdout.trim();
}

async function transfer(name, sourceImage, paths, target) {
  const source = spawn(
    "docker",
    [
      "run",
      "--rm",
      "--pull",
      "never",
      "--network",
      "none",
      "--entrypoint",
      "tar",
      sourceImage,
      "-czf",
      "-",
      "-C",
      paths.base,
      ...paths.files,
    ],
    { cwd: root, env, stdio: ["ignore", "pipe", "pipe"], windowsHide: true },
  );
  const destination = spawn(
    "docker",
    ["exec", "-i", guestContainer, "sh", "/opt/virtual-devices/probe.sh", `tar -xz -C ${target}`],
    { cwd: root, env, stdio: ["pipe", "pipe", "pipe"], windowsHide: true },
  );
  source.stdout.pipe(destination.stdin);
  destination.stdin.on("error", () => {
    source.kill();
  });
  for (const child of [source, destination]) child.stderr.resume();
  destination.stdout.resume();
  const exits = await Promise.all(
    [source, destination].map(
      (child) =>
        new Promise((resolve) => {
          child.once("error", () => resolve(-1));
          child.once("close", (code) => resolve(code ?? 1));
        }),
    ),
  );
  records.steps.push({
    name,
    command: `docker tar ${sourceImage} -> ${guestContainer}:${target}`,
    exitCodes: exits,
  });
  await save();
  if (exits.some((code) => code !== 0))
    throw new Error(`${name} failed with exit codes ${exits.join(",")}`);
  console.log(`${name}: both exits 0`);
}

async function retrieveEvidence() {
  const paths = await step(
    "locate camera metrics",
    "docker",
    [
      "exec",
      guestContainer,
      "sh",
      "/opt/virtual-devices/probe.sh",
      `cd ${guestOutputDir} && find . -name camera-actual-app.json -type f -print`,
    ],
    { captureStdout: true },
  );
  const file = selectCameraResultPath(paths);
  const content = await step(
    "read camera metrics",
    "docker",
    [
      "exec",
      guestContainer,
      "sh",
      "/opt/virtual-devices/probe.sh",
      `cd ${guestOutputDir} && cat ${file}`,
    ],
    { captureStdout: true },
  );
  const metrics = sanitizeCameraEvidence(content, records.cameraExitCode);
  await writeFile(
    path.join(evidenceDir, "camera-actual-app.json"),
    JSON.stringify(metrics, null, 2) + "\n",
  );
  records.steps.push({
    name: "export allowlisted camera metrics",
    files: ["camera-actual-app.json"],
  });
  await save();
}

await mkdir(evidenceDir, { recursive: true });
await save();
await writeFile(
  override,
  `services:
  postgres:
    ports: !override []
  redis:
    ports: !override []
  minio:
    ports: !override []
  livekit:
    ports: !override []
    command: ["--dev", "--bind", "0.0.0.0", "--node-ip", "10.0.2.2", "--udp-port", "7882"]
  api:
    ports: !override []
    environment:
      ORBITCHAT_LIVEKIT_PUBLIC_URL: wss://media.orbitchat.example
      ORBITCHAT_MINIO_PUBLIC_ENDPOINT: 127.0.0.1:19000
      ORBITCHAT_AUTH_RATE_LIMIT_ATTEMPTS: 100
  media-proxy:
    image: ${image}
    command: ["node", "scripts/integration-media-proxy.mjs"]
    user: "0:0"
    networks: [dev]
`,
);

try {
  const status = await step(
    "owned guest status",
    "docker",
    ["inspect", "--format", "{{.State.Running}}", guestContainer],
    { captureStdout: true },
  );
  if (status !== "true") throw new Error("Owned QEMU guest is not running");
  await step("build current real app", "docker", [
    "build",
    "--build-context",
    "repository=.",
    "--target",
    "visual-e2e",
    "-f",
    "client/Dockerfile.e2e",
    "-t",
    image,
    "client",
  ]);
  const sourceHash = createHash("sha256")
    .update(await readFile(path.join(root, "client/tests/e2e/visual/camera-devices.spec.ts")))
    .digest("hex");
  records.testSourceSha256 = sourceHash;
  records.imageId = await step(
    "built image ID",
    "docker",
    ["image", "inspect", "--format", "{{.Id}}", image],
    { captureStdout: true },
  );
  const cert = await step(
    "public media certificate",
    "docker",
    [
      "run",
      "--rm",
      "--pull",
      "never",
      "--network",
      "none",
      "--entrypoint",
      "base64",
      image,
      "-w",
      "0",
      "/tmp/media.crt",
    ],
    { captureStdout: true },
  );
  const spki = createHash("sha256")
    .update(
      new X509Certificate(Buffer.from(cert, "base64")).publicKey.export({
        type: "spki",
        format: "der",
      }),
    )
    .digest("base64");
  await step("start private real backend and LiveKit", "docker", [
    ...compose,
    "up",
    "--build",
    "--wait",
    "api",
    "media-proxy",
  ]);
  await step("join owned QEMU container to private stack", "docker", [
    "network",
    "connect",
    `${project}_dev`,
    guestContainer,
  ]);
  networkJoined = true;
  bridge = spawn(
    "docker",
    [
      "exec",
      "-e",
      "ORBITCHAT_CAMERA_BRIDGE=1",
      guestContainer,
      "node",
      "/opt/virtual-devices/camera-network.mjs",
    ],
    {
      cwd: root,
      env,
      stdio: ["ignore", "pipe", "ignore"],
      windowsHide: true,
    },
  );
  bridgePid = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("Owned bridge did not start")), 30_000);
    bridge.stdout.once("data", (data) => {
      clearTimeout(timer);
      const match = String(data).match(/BRIDGE_PID=(\d+)/);
      if (match) resolve(match[1]);
      else reject(new Error("Owned bridge did not report its PID"));
    });
    bridge.once("error", reject);
    bridge.once("exit", (code) => reject(new Error(`Bridge exited ${code}`)));
  });
  bridge.stdout.resume();
  await step("prepare guest directories", "docker", [
    "exec",
    guestContainer,
    "sh",
    "/opt/virtual-devices/probe.sh",
    `mkdir -p /home/tester/bin /home/tester/app && umask 077 && mkdir -m 700 ${guestOutputDir}`,
  ]);
  guestOutputReady = true;
  await transfer(
    "guest Node 22 runtime",
    "node:22.23.1-bookworm-slim",
    {
      base: "/usr/local/bin",
      files: ["node"],
    },
    "/home/tester/bin",
  );
  await transfer(
    "current app and test dependencies",
    image,
    {
      base: "/app",
      files: [
        "dist",
        "package.json",
        "tests/e2e/visual/camera-devices.spec.ts",
        "testinfra/virtual-devices/camera-guest-server.mjs",
        "testinfra/virtual-devices/camera-network.mjs",
        "testinfra/virtual-devices/playwright.camera.config.mjs",
        "node_modules/@playwright/test",
        "node_modules/playwright",
        "node_modules/playwright-core",
        "node_modules/zod",
        "node_modules/electron/index.js",
        "node_modules/electron/path.txt",
        "node_modules/electron/package.json",
      ],
    },
    "/home/tester/app",
  );
  const guestHash = await step(
    "verify guest test source",
    "docker",
    [
      "exec",
      guestContainer,
      "sh",
      "/opt/virtual-devices/probe.sh",
      "sha256sum /home/tester/app/tests/e2e/visual/camera-devices.spec.ts",
    ],
    { captureStdout: true },
  );
  records.guestTestSha256 = guestHash.split(" ")[0];
  if (records.guestTestSha256 !== sourceHash)
    throw new Error("Guest camera spec differs from host source");
  await step("link existing sandboxed Electron", "docker", [
    "exec",
    guestContainer,
    "sh",
    "/opt/virtual-devices/probe.sh",
    'if [ -L /home/tester/app/node_modules/electron/dist ]; then [ "$(readlink /home/tester/app/node_modules/electron/dist)" = /home/tester/electron/dist ]; else ln -s /home/tester/electron/dist /home/tester/app/node_modules/electron/dist; fi',
  ]);
  await step("guest API reachability", "docker", [
    "exec",
    guestContainer,
    "sh",
    "/opt/virtual-devices/probe.sh",
    "curl -fsS --max-time 20 -H 'Host: 127.0.0.1:18000' http://10.0.2.2:18000/health/ready",
  ]);
  const guestCommand = `cd /home/tester/app && PATH=/home/tester/bin:$PATH DISABLE_TELEMETRY=1 CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never ORBITCHAT_CAMERA_E2E=1 ORBITCHAT_CAMERA_OUTPUT_DIR=${guestOutputDir} ORBITCHAT_E2E_RUN_ID=${runId} ORBITCHAT_E2E_MEDIA_SPKI=${spki} timeout -k 30s 900s xvfb-run -a -s '-screen 0 1280x800x24' node node_modules/@playwright/test/cli.js test --config testinfra/virtual-devices/playwright.camera.config.mjs`;
  const result = await processResult("docker", [
    "exec",
    guestContainer,
    "sh",
    "/opt/virtual-devices/probe.sh",
    guestCommand,
  ]);
  records.steps.push({
    name: "real app camera A/B test",
    command: "guest xvfb-run Playwright camera-devices.spec.ts",
    exitCode: result.code,
  });
  records.cameraExitCode = result.code;
  await save();
  await retrieveEvidence();
  if (result.code !== 0) throw new Error(`Guest camera E2E exited ${result.code}`);
  records.result = "PASS";
  await save();
} catch (error) {
  records.error = error instanceof Error ? error.message : "Camera runner failed";
  await save();
  process.exitCode = 1;
  console.error(records.error);
} finally {
  async function cleanup(name, command, args) {
    let code = -1;
    try {
      code = (await processResult(command, args)).code;
    } catch {
      code = -1;
    }
    records.steps.push({ name, exitCode: code });
    if (code !== 0) {
      records.result = "FAIL";
      process.exitCode = 1;
    }
  }
  if (bridgePid) {
    await cleanup("stop owned proxy", "docker", [
      "exec",
      guestContainer,
      "sh",
      "-c",
      `if [ -d /proc/${bridgePid} ]; then grep -aq '/opt/virtual-devices/camera-network.mjs' /proc/${bridgePid}/cmdline && kill ${bridgePid}; fi`,
    ]);
  }
  bridge?.kill();
  if (guestOutputReady)
    await cleanup("remove owned guest tmp output", "docker", [
      "exec",
      guestContainer,
      "sh",
      "/opt/virtual-devices/probe.sh",
      `test -d ${guestOutputDir} && test ! -L ${guestOutputDir} && rm -rf -- ${guestOutputDir}`,
    ]);
  if (networkJoined) {
    await cleanup("disconnect owned guest", "docker", [
      "network",
      "disconnect",
      `${project}_dev`,
      guestContainer,
    ]);
  }
  await cleanup("destroy private stack", "docker", [
    ...compose,
    "down",
    "--volumes",
    "--remove-orphans",
  ]);
  await save();
}
