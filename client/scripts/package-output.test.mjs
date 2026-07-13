import assert from "node:assert/strict";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

import {
  packagePaths,
  preparePackageOutput,
  stagePackageOutput,
  verifyPackageOutput,
} from "./package-output.mjs";

async function temporaryOutput(t) {
  const output = await mkdtemp(path.join(tmpdir(), "orbitchat-packages-"));
  t.after(() => rm(output, { recursive: true, force: true }));
  return output;
}

async function writeNonEmpty(filePath) {
  await mkdir(path.dirname(filePath), { recursive: true });
  await writeFile(filePath, "package evidence");
}

async function writeUnpackedApplication(paths) {
  await Promise.all([
    writeNonEmpty(paths.executablePath),
    writeNonEmpty(paths.applicationArchive),
    writeNonEmpty(paths.proprietaryLicense),
    writeNonEmpty(paths.thirdPartyNotices),
  ]);
}

test("prepare creates nested platform output and removes stale unpacked content", async (t) => {
  const output = await temporaryOutput(t);
  const paths = packagePaths("windows", output);
  await writeNonEmpty(path.join(paths.artifactDirectory, "stale.exe"));
  await writeNonEmpty(path.join(output, "OrbitChat-Setup-stale.exe"));
  await writeNonEmpty(paths.applicationArchive);

  await preparePackageOutput("windows", output);

  assert.deepEqual(await readdirNames(paths.artifactDirectory), []);
  assert.deepEqual(await readdirNames(output), ["windows"]);
  await assert.rejects(() => verifyPackageOutput("windows", output), /No \.exe package/);
});

test("staging moves a flat Windows installer into the artifact directory", async (t) => {
  const output = await temporaryOutput(t);
  const paths = await preparePackageOutput("windows", output);
  const installerName = "OrbitChat-Setup-0.1.0.exe";
  await writeNonEmpty(path.join(output, installerName));
  await writeUnpackedApplication(paths);

  const staged = await stagePackageOutput("windows", output);
  const verified = await verifyPackageOutput("windows", output);

  assert.deepEqual(staged, [path.join(paths.artifactDirectory, installerName)]);
  assert.deepEqual(verified, staged);
  assert.deepEqual((await readdirNames(output)).sort(), ["win-unpacked", "windows"]);
});

test("verification requires non-empty Windows installer and unpacked application", async (t) => {
  const output = await temporaryOutput(t);
  const paths = await preparePackageOutput("windows", output);
  await writeNonEmpty(path.join(paths.artifactDirectory, "OrbitChat-Setup-0.1.0.exe"));
  await writeUnpackedApplication(paths);

  const artifacts = await verifyPackageOutput("windows", output);

  assert.equal(artifacts.length, 1);
  assert.match(artifacts[0], /\.exe$/);
});

test("verification requires both non-empty Linux package formats", async (t) => {
  const output = await temporaryOutput(t);
  const paths = await preparePackageOutput("linux", output);
  await writeNonEmpty(path.join(paths.artifactDirectory, "orbitchat_x86_64.AppImage"));
  await writeNonEmpty(path.join(paths.artifactDirectory, "orbitchat_amd64.deb"));
  await writeUnpackedApplication(paths);

  const artifacts = await verifyPackageOutput("linux", output);

  assert.deepEqual(artifacts.map((artifact) => path.extname(artifact)).sort(), [
    ".AppImage",
    ".deb",
  ]);
});

test("verification rejects an empty package", async (t) => {
  const output = await temporaryOutput(t);
  const paths = await preparePackageOutput("windows", output);
  await writeFile(path.join(paths.artifactDirectory, "OrbitChat-Setup-0.1.0.exe"), "");
  await writeUnpackedApplication(paths);

  await assert.rejects(() => verifyPackageOutput("windows", output), /empty or not a regular file/);
});

async function readdirNames(directory) {
  return (await import("node:fs/promises")).readdir(directory);
}
