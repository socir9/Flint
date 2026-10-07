// Required native lifecycle regressions on an existing, explicitly owned SFU fixture.
import { spawn, execFileSync } from "node:child_process";
import { createHmac, randomBytes } from "node:crypto";
import { createWriteStream } from "node:fs";
import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { redact } from "../../../.github/scripts/test-evidence.mjs";

const native = path.resolve(import.meta.dirname, "..");
const owner = process.env.ORBITCHAT_MEDIA_FIXTURE_OWNER ?? "";
if (!/^(?:windows-backend\/[a-f0-9]+|orbitchat-rust-[a-f0-9]+)$/u.test(owner))
  throw new Error("Explicitly owned local fixture required");
const server = process.argv[2];
if (!/^ws:\/\/127\.0\.0\.1:\d+\/?$/u.test(server ?? ""))
  throw new Error("Owned loopback signaling URL required");
const key = process.env.LIVEKIT_API_KEY;
const secret = process.env.LIVEKIT_API_SECRET;
if (!key || !secret || secret.length < 32)
  throw new Error("Owned fixture credentials required in process environment");
const evidence = path.join(native, "artifacts/owned-media", randomBytes(6).toString("hex"));
await mkdir(evidence, { recursive: true });
const room = "native-lifecycle-" + randomBytes(8).toString("hex");
function token(identity) {
  const now = Math.floor(Date.now() / 1000);
  const header = Buffer.from(JSON.stringify({ alg: "HS256", typ: "JWT" })).toString("base64url");
  const payload = Buffer.from(
    JSON.stringify({
      iss: key,
      sub: identity,
      nbf: now - 10,
      exp: now + 1200,
      video: { roomJoin: true, room, canPublish: true, canSubscribe: true },
    }),
  ).toString("base64url");
  const input = header + "." + payload;
  return input + "." + createHmac("sha256", secret).update(input).digest("base64url");
}
const env = {
  ...process.env,
  DISABLE_TELEMETRY: "1",
  ORBITCHAT_MEDIA_TEST_SERVER: server,
  ORBITCHAT_MEDIA_TEST_TOKEN: token("native-controller"),
  ORBITCHAT_MEDIA_TEST_RECEIVER_TOKEN: token("native-receiver"),
  ORBITCHAT_MEDIA_TEST_ROOM: room,
  ORBITCHAT_MEDIA_TEST_ARTIFACTS: evidence,
};
const command = [
  "cargo",
  "test",
  "--workspace",
  "--all-features",
  "--locked",
  "media_session_tests::owned_livekit",
  "--",
  "--ignored",
  "--nocapture",
  "--test-threads=1",
];
const head =
  process.env.ORBITCHAT_SOURCE_SHA ??
  execFileSync("git", ["rev-parse", "HEAD"], { cwd: native, encoding: "utf8" }).trim();
if (!/^[a-f0-9]{40}$/u.test(head)) throw new Error("Exact source SHA required");
const log = createWriteStream(path.join(evidence, "tests.log"), { flags: "wx" });
const started = Date.now();
const child = spawn(command[0], command.slice(1), {
  cwd: native,
  env,
  windowsHide: true,
  stdio: ["ignore", "pipe", "pipe"],
});
let output = "";
for (const stream of [child.stdout, child.stderr])
  stream.on("data", (chunk) => {
    const safe = redact(String(chunk), env);
    output = (output + safe).slice(-1024 * 1024);
    log.write(safe);
    process.stdout.write(safe);
  });
const exitCode = await new Promise((resolve, reject) => {
  child.once("error", reject);
  child.once("close", (code) => resolve(code ?? 1));
});
await new Promise((resolve) => log.end(resolve));
const passed = [...output.matchAll(/test result: ok\. (\d+) passed/gu)].reduce(
  (sum, match) => sum + Number(match[1]),
  0,
);
const result = exitCode || (passed === 3 ? 0 : 1);
await writeFile(
  path.join(evidence, "process.json"),
  JSON.stringify(
    {
      source: "local-process",
      head,
      platform: process.platform,
      owner,
      command,
      exit_code: result,
      process_exit_code: exitCode,
      passed_tests: passed,
      seconds: (Date.now() - started) / 1000,
      limits:
        "Synthetic SFU/native PCM/camera lifecycle and actual selected-codec encoded/decoded frames; unavailable native codecs are recorded in codec-roundtrips.json. No physical microphone/output/camera. Full backend authorization is verified separately.",
    },
    null,
    2,
  ),
);
if (passed !== 3) console.error("All three required owned native media cases must execute");
process.exitCode = result;
