import { mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterEach, describe, expect, it } from "vitest";

import { FileVersionFloorStore } from "../../src/main/updater/version-floor";

const temporaryDirectories: string[] = [];

afterEach(async () => {
  await Promise.all(
    temporaryDirectories
      .splice(0)
      .map((directory) => rm(directory, { recursive: true, force: true })),
  );
});

async function temporaryUserData() {
  const directory = await mkdtemp(path.join(tmpdir(), "orbitchat-update-floor-"));
  temporaryDirectories.push(directory);
  return directory;
}

describe("signed-manifest version floor", () => {
  it("persists a monotonic version floor across controller restarts", async () => {
    const userData = await temporaryUserData();
    const store = new FileVersionFloorStore(userData);
    expect(await store.read()).toBeNull();
    await store.assertNotOlder("0.1.0-rc.0");
    await store.raise("0.1.0-rc.1");

    const afterRestart = new FileVersionFloorStore(userData);
    expect(await afterRestart.read()).toBe("0.1.0-rc.1");
    await afterRestart.assertNotOlder("0.1.0-rc.1");
    await expect(afterRestart.assertNotOlder("0.1.0-rc.0")).rejects.toThrow(
      /older than a previously/,
    );
    await afterRestart.raise("0.1.0");
    expect(await afterRestart.read()).toBe("0.1.0");
  });

  it("fails closed for a malformed floor and a redirected update state directory", async () => {
    const userData = await temporaryUserData();
    const store = new FileVersionFloorStore(userData);
    const updateDirectory = path.join(userData, "updates");
    const floorPath = path.join(updateDirectory, "manifest-version.json");
    await import("node:fs/promises").then(({ mkdir }) => mkdir(updateDirectory));
    await writeFile(floorPath, "not-json");
    await expect(store.read()).rejects.toThrow(/version floor is invalid/);

    const redirectedUserData = await temporaryUserData();
    const target = await temporaryUserData();
    const link = path.join(
      path.dirname(redirectedUserData),
      `orbitchat-update-user-data-${randomUUID()}`,
    );
    temporaryDirectories.push(link);
    await symlink(target, link, process.platform === "win32" ? "junction" : "dir");
    await expect(new FileVersionFloorStore(link).read()).rejects.toThrow(
      /Application data directory is redirected/,
    );
  });
});
