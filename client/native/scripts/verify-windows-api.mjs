// Native Rust against owned Windows services. No Electron/browser/media devices.
import { startWindowsServices } from "../../scripts/windows-services.mjs";
import { redact } from "../../../.github/scripts/test-evidence.mjs";
import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";

const repository = path.resolve(import.meta.dirname, "../../..");
const native = path.join(repository, "client/native");
const profile = process.env.ORBITCHAT_NATIVE_PROFILE ?? "release";
if (!["release", "debug"].includes(profile))
  throw new Error("Native profile must be release or debug");
const verification = process.env.ORBITCHAT_NATIVE_VERIFY ?? "all";
if (!["all", "api", "ui", "media", "benchmark"].includes(verification))
  throw new Error("Native verification must be all, api, ui, media or benchmark");
const evidence = path.join(native, "artifacts/windows-backend", randomBytes(5).toString("hex"));
await mkdir(evidence, { recursive: true });
const env = {
  ...process.env,
  DISABLE_TELEMETRY: "1",
  ORBITCHAT_MEDIA_FIXTURE_OWNER: "windows-backend/" + path.basename(evidence),
  POSTGRES_PASSWORD: randomBytes(32).toString("hex"),
  MINIO_ROOT_PASSWORD: randomBytes(32).toString("hex"),
  LIVEKIT_API_SECRET: randomBytes(32).toString("hex"),
  LIVEKIT_API_KEY: "rustfixture",
  MINIO_ROOT_USER: "orbitchat_visual",
  ORBITCHAT_ALLOWED_ORIGINS: '["orbitchat://app"]',
};
function run(command, args, { cwd = repository, allowFailure = false, quiet = false } = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, {
      cwd,
      env,
      windowsHide: true,
      stdio: quiet ? "ignore" : ["ignore", "pipe", "pipe"],
    });
    let output = "";
    for (const stream of [child.stdout, child.stderr])
      stream?.on("data", (chunk) => {
        const safe = redact(String(chunk), env);
        output = (output + safe).slice(-1024 * 1024);
        process.stdout.write(safe);
      });
    child.on("error", reject);
    child.on("close", (code) =>
      code === 0 || allowFailure
        ? resolve(output)
        : reject(new Error(`Owned test command exited ${code}`)),
    );
  });
}
const services = await startWindowsServices({ repository, evidence, env, run, nativeRust: true });
try {
  const config = path.join(evidence, "owner.json");
  await writeFile(
    config,
    JSON.stringify({
      api: "http://127.0.0.1:18000/api/v1/",
      media: "ws://127.0.0.1:17880",
      storage: "http://127.0.0.1:19000",
      owned_benchmark: verification === "benchmark",
    }),
  );
  const binary = path.join(
    env.CARGO_TARGET_DIR ?? path.join(native, "target"),
    profile,
    "orbitchat.exe",
  );
  const actions =
    verification === "media" ? [] : verification === "api"
      ? ["--verify-api"]
      : verification === "ui"
        ? ["--verify-live-ui"]
        : ["--verify-api", "--verify-live-ui"];
  if (verification === "benchmark") {
    const args = [
      "scripts/measure-native.py",
      "--binary",
      binary,
      "--owner",
      config,
      "--output",
      process.env.ORBITCHAT_BENCHMARK_OUTPUT ?? path.join(evidence, "measurements"),
      "--seconds",
      process.env.ORBITCHAT_BENCHMARK_SECONDS ?? "10",
      "--repetitions",
      process.env.ORBITCHAT_BENCHMARK_REPETITIONS ?? "3",
    ];
    if (profile === "debug") args.push("--allow-debug");
    if (process.env.ORBITCHAT_BENCHMARK_SCENARIOS)
      args.push("--scenarios", ...process.env.ORBITCHAT_BENCHMARK_SCENARIOS.split(","));
    await run("python", args, { cwd: native });
  } else {
    for (const action of actions) await run(binary, [action, config], { cwd: native });
    if (verification === "all" || verification === "media")
      await run("node", ["scripts/verify-owned-media.mjs", "ws://127.0.0.1:17880"], {
        cwd: native,
      });
  }
} finally {
  await services.stop();
}
