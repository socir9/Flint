import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import path from "node:path";
import { readFileSync } from "node:fs";
import {
  verifyDigest,
  ownedPath,
  postgresIdentity,
  isHostedWindowsRunner,
} from "./windows-services.mjs";

test("font environment mutation requires actual hosted-runner markers, not just a CI flag", () => {
  for (const env of [
    {},
    { CI: "1" },
    { GITHUB_ACTIONS: "true" },
    { GITHUB_ACTIONS: "true", RUNNER_ENVIRONMENT: "self-hosted" },
  ])
    assert.equal(isHostedWindowsRunner(env), false);
  assert.equal(
    isHostedWindowsRunner({ GITHUB_ACTIONS: "true", RUNNER_ENVIRONMENT: "github-hosted" }),
    true,
  );
});
test("native service downloads reject modified bytes and malformed hashes before extraction", () => {
  const bytes = Buffer.from("reviewed distribution");
  const hash = createHash("sha256").update(bytes).digest("hex");
  assert.doesNotThrow(() => verifyDigest(bytes, hash));
  assert.throws(() => verifyDigest(Buffer.from("substitution"), hash), /SHA256/);
  assert.throws(() => verifyDigest(bytes, "not-a-digest"), /SHA256/);
});
test("native service cleanup cannot target its parent, root, or another run", () => {
  const root = path.resolve("owned-run");
  assert.equal(
    ownedPath(root, path.join(root, "native-runtime")),
    path.join(root, "native-runtime"),
  );
  for (const target of [root, path.dirname(root), path.resolve("another-run")])
    assert.throws(() => ownedPath(root, target), /outside/);
});
test("PostgreSQL cleanup rejects foreign data directories and invalid server PIDs", () => {
  const data = path.resolve("owned-run/postgres");
  assert.equal(postgresIdentity("1234\r\n" + data + "\r\n123456\r\n", data), 1234);
  for (const contents of [
    "0\n" + data,
    "-1\n" + data,
    "NaN\n" + data,
    "1234\n" + path.resolve("another-run/postgres"),
    "1234",
  ])
    assert.throws(() => postgresIdentity(contents, data), /owned data directory/);
});

test("native Windows dependencies have explicit versions, HTTPS origins and SHA256 pins", () => {
  const manifest = JSON.parse(
    readFileSync(new URL("./windows-service-dependencies.json", import.meta.url)),
  );
  assert.deepEqual(Object.keys(manifest).sort(), ["livekit", "minio", "postgres", "redis"]);
  for (const item of Object.values(manifest)) {
    assert.match(item.sha256, /^[a-f0-9]{64}$/);
    assert.match(item.url, /^https:\/\//);
    assert.ok(!item.url.includes("/latest/"));
    assert.ok(item.version);
  }
});
