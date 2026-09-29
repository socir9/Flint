import assert from "node:assert/strict";
import { lstat, mkdir, mkdtemp, readdir, rm, symlink } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

import {
  assertFreshStartupSmokeProfile,
  assertStartupSmokeArguments,
  assertStartupSmokeReadiness,
  cleanupStartupSmokeProfile,
  createStartupSmokeEnvironment,
  createStartupSmokeProfile,
  startupSmokeProfileEnvironment,
} from "./package-startup-smoke-support.mjs";

test("creates a fresh private profile and removes only its original directory", async () => {
  const profile = await createStartupSmokeProfile();
  assert.deepEqual(await readdir(profile.path), []);
  assert.equal((await lstat(profile.path)).isSymbolicLink(), false);
  await assertFreshStartupSmokeProfile(profile.path);

  await cleanupStartupSmokeProfile(profile.path, profile.identity);
  await assert.rejects(lstat(profile.path), { code: "ENOENT" });
});

test("refuses symlinked profiles and leaves a replaced directory untouched", async (t) => {
  const profile = await createStartupSmokeProfile();
  const target = await mkdtemp(path.join(tmpdir(), "orbitchat-profile-target-"));
  const link = path.join(
    path.dirname(profile.path),
    `orbitchat-package-startup-smoke-${randomUUID()}`,
  );
  t.after(async () => {
    await rm(link, { recursive: true, force: true });
    await rm(target, { recursive: true, force: true });
    await rm(profile.path, { recursive: true, force: true });
  });

  await symlink(target, link, process.platform === "win32" ? "junction" : "dir");
  await assert.rejects(assertFreshStartupSmokeProfile(link), /fresh isolated directory/);
  await cleanupStartupSmokeProfile(profile.path, profile.identity);
  await mkdir(profile.path);
  await assert.rejects(
    cleanupStartupSmokeProfile(profile.path, profile.identity),
    /Refusing to remove a replaced/,
  );
  assert.equal((await lstat(profile.path)).isDirectory(), true);
});

test("startup smoke readiness requires a hidden, sandboxed, trusted packaged renderer", () => {
  const ready = {
    packaged: true,
    hidden: true,
    sandbox: true,
    contextIsolation: true,
    nodeIntegration: false,
    webSecurity: true,
    rendererLoaded: true,
    resourcesResolved: true,
  };
  assert.doesNotThrow(() => assertStartupSmokeReadiness(ready));
  for (const [name, value] of [
    ["packaged", false],
    ["hidden", false],
    ["sandbox", false],
    ["contextIsolation", false],
    ["nodeIntegration", true],
    ["webSecurity", false],
    ["rendererLoaded", false],
    ["resourcesResolved", false],
  ])
    assert.throws(() => assertStartupSmokeReadiness({ ...ready, [name]: value }));
});

test("smoke child receives only required OS environment and its isolated profile", () => {
  const profile = path.join(tmpdir(), "orbitchat-package-startup-smoke-example");
  const environment = createStartupSmokeEnvironment(
    {
      PATH: "system-path",
      DISPLAY: ":99",
      TEMP: "untrusted-temp",
      TMPDIR: "untrusted-temp",
      ELECTRON_TEST_MODE: "1",
      ELECTRON_RUN_AS_NODE: "1",
      ORBITCHAT_PACKAGE_STARTUP_SMOKE: "1",
      ORBITCHAT_TEST_USER_DATA: "production-profile",
      GITHUB_TOKEN: "must-not-pass",
    },
    profile,
  );

  assert.equal(environment.PATH, "system-path");
  assert.equal(environment.DISPLAY, ":99");
  assert.equal(environment[startupSmokeProfileEnvironment], profile);
  if (process.platform === "win32") {
    assert.equal(environment.TEMP, tmpdir());
    assert.equal(environment.TMP, tmpdir());
  } else {
    assert.equal(environment.TMPDIR, tmpdir());
  }
  assert.equal(environment.ELECTRON_TEST_MODE, undefined);
  assert.equal(environment.ELECTRON_RUN_AS_NODE, undefined);
  assert.equal(environment.ORBITCHAT_PACKAGE_STARTUP_SMOKE, undefined);
  assert.equal(environment.ORBITCHAT_TEST_USER_DATA, undefined);
  assert.equal(environment.GITHUB_TOKEN, undefined);
});

test("startup smoke accepts only the display-platform argument needed by package tests", () => {
  assert.doesNotThrow(() => assertStartupSmokeArguments([]));
  assert.doesNotThrow(() => assertStartupSmokeArguments(["--ozone-platform=x11"]));
  assert.doesNotThrow(() => assertStartupSmokeArguments(["--ozone-platform=wayland"]));
  for (const argument of ["--no-sandbox", "--remote-debugging-port=9222", "--inspect", "--help"])
    assert.throws(() => assertStartupSmokeArguments([argument]));
});
