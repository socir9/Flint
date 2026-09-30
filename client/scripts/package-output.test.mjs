import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { lstat, mkdtemp, mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import yaml from "js-yaml";

import {
  packagePaths,
  preparePackageOutput,
  stagePackageOutput,
  verifyPackageOutput,
} from "./package-output.mjs";
import afterPack from "./after-pack.mjs";

const startupSmokeMarker = "orbitchat-package-startup-smoke";
const startupSmokeMarkerContent = (buildId) => `OrbitChat package startup smoke v1\n${buildId}\n`;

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

test("ordinary Windows, Linux, and Arch afterPack outputs omit the startup smoke marker", async (t) => {
  for (const [label, platform] of [
    ["Windows", "win32"],
    ["Linux", "linux"],
    ["Arch", "linux"],
  ]) {
    const output = await temporaryOutput(t);
    const appOutDir = path.join(output, label);
    const resources = path.join(appOutDir, "resources");
    await mkdir(resources, { recursive: true });
    if (platform === "linux") await writeNonEmpty(path.join(appOutDir, "chrome-sandbox"));

    await afterPack({ appOutDir, electronPlatformName: platform }, {});

    await assert.rejects(lstat(path.join(resources, startupSmokeMarker)), { code: "ENOENT" });
    if (platform === "win32") {
      const updateConfig = yaml.load(
        await readFile(path.join(resources, "app-update.yml"), "utf8"),
      );
      assert.equal(updateConfig.publisherName, "OrbitChat");
      assert.equal(updateConfig.updaterCacheDirName, "updates");
    } else {
      await assert.rejects(lstat(path.join(resources, "app-update.yml")), { code: "ENOENT" });
    }
  }
});

test("only an explicit smoke build creates one expected marker in packaged resources", async (t) => {
  for (const platform of ["win32", "linux"]) {
    const output = await temporaryOutput(t);
    const appOutDir = path.join(output, platform);
    const resources = path.join(appOutDir, "resources");
    const buildId = randomUUID();
    await mkdir(resources, { recursive: true });
    if (platform === "linux") await writeNonEmpty(path.join(appOutDir, "chrome-sandbox"));

    await afterPack(
      { appOutDir, electronPlatformName: platform },
      {
        ORBITCHAT_PACKAGE_STARTUP_SMOKE: "1",
      },
      buildId,
    );
    await afterPack(
      { appOutDir, electronPlatformName: platform },
      {
        ORBITCHAT_PACKAGE_STARTUP_SMOKE: "1",
      },
      buildId,
    );

    assert.equal(
      await readFile(path.join(resources, startupSmokeMarker), "utf8"),
      startupSmokeMarkerContent(buildId),
    );
    assert.deepEqual(
      (await readdir(resources)).sort(),
      platform === "win32" ? ["app-update.yml", startupSmokeMarker] : [startupSmokeMarker],
    );
    if (platform === "win32") {
      const updateConfig = yaml.load(
        await readFile(path.join(resources, "app-update.yml"), "utf8"),
      );
      assert.equal(updateConfig.publisherName, "OrbitChat");
      assert.equal(updateConfig.updaterCacheDirName, "updates");
    }
  }
});

test("release verification rejects smoke packages and opt-in verification requires the marker", async (t) => {
  const output = await temporaryOutput(t);
  const paths = await preparePackageOutput("windows", output);
  const buildId = randomUUID();
  await writeNonEmpty(path.join(paths.artifactDirectory, "OrbitChat-Setup-0.1.0.exe"));
  await writeUnpackedApplication(paths);
  await writeFile(paths.startupSmokeMarker, startupSmokeMarkerContent(buildId));

  await assert.rejects(() => verifyPackageOutput("windows", output), /forbidden in release/);
  assert.equal(
    (
      await verifyPackageOutput("windows", output, {
        allowStartupSmoke: true,
        expectedStartupSmokeBuildId: buildId,
      })
    ).length,
    1,
  );
  await rm(paths.startupSmokeMarker);
  await assert.rejects(
    () =>
      verifyPackageOutput("windows", output, {
        allowStartupSmoke: true,
        expectedStartupSmokeBuildId: buildId,
      }),
    /missing its expected marker/,
  );
});

test("verification rejects an empty package", async (t) => {
  const output = await temporaryOutput(t);
  const paths = await preparePackageOutput("windows", output);
  await writeFile(path.join(paths.artifactDirectory, "OrbitChat-Setup-0.1.0.exe"), "");
  await writeUnpackedApplication(paths);

  await assert.rejects(() => verifyPackageOutput("windows", output), /empty or not a regular file/);
});

test("release workflow signs and verifies the installed application before the installer", async () => {
  const workflow = await readFile(
    new URL("../../.github/workflows/windows-release-signing.yml", import.meta.url),
    "utf8",
  );

  assert.match(workflow, /signing-work\/win-unpacked\/OrbitChat\.exe/);
  assert.match(workflow, /--prepackaged packaging-input\/win-unpacked/);
  assert.match(workflow, /Get-ChildItem payload-expanded -Filter 'OrbitChat\.exe'/);
  assert.match(workflow, /Installer does not contain the verified signed application executable/);
  assert.ok(
    workflow.indexOf("signing-work/win-unpacked/OrbitChat.exe") <
      workflow.indexOf("--prepackaged packaging-input/win-unpacked"),
    "the application must be signed before it is packaged into NSIS",
  );
});

async function readdirNames(directory) {
  return (await import("node:fs/promises")).readdir(directory);
}
