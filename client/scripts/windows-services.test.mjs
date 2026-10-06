import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import path from "node:path";
import { readFileSync } from "node:fs";
import { mkdtemp, mkdir, writeFile, readFile, access, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import * as services from "./windows-services.mjs";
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

test("MinIO allocates exclusive fresh OS-temp data and removes it only after its owned process stopped", async () => {
  assert.equal(typeof services.createMinioDataDirectory, "function");
  const owner = await services.createMinioDataDirectory();
  assert.equal(path.dirname(owner.path), path.resolve(tmpdir()));
  const object = path.join(owner.path, "owned-object.txt");
  await writeFile(object, "owned fixture bytes");
  await assert.rejects(() => services.removeMinioDataDirectory(owner, false), /stopped/);
  assert.equal(await readFile(object, "utf8"), "owned fixture bytes");
  await services.removeMinioDataDirectory(owner, true);
  await assert.rejects(() => access(owner.path), { code: "ENOENT" });
});

test("MinIO cleanup refuses unowned paths and a replaced directory while preserving unknown bytes", async () => {
  assert.equal(typeof services.createMinioDataDirectory, "function");
  const base = await mkdtemp(path.join(tmpdir(), "orbitchat-minio-owner-test-"));
  try {
    const owner = await services.createMinioDataDirectory(base);
    await assert.rejects(() => services.removeMinioDataDirectory({ path: base }, true), /owned/);
    await rm(owner.path, { recursive: true });
    await mkdir(owner.path);
    const unknown = path.join(owner.path, "unknown.txt");
    await writeFile(unknown, "preserve replacement");
    await assert.rejects(() => services.removeMinioDataDirectory(owner, true), /identity|changed/);
    assert.equal(await readFile(unknown, "utf8"), "preserve replacement");
  } finally {
    // This outer directory was exclusively mkdtemp-created by this test.
    assert.equal(path.dirname(base), path.resolve(tmpdir()));
    await rm(base, { recursive: true });
  }
});
