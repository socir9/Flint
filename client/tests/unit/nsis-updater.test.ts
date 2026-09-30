import type { App } from "electron";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  ElectronNsisUpdateBackend,
  NsisUpdateConfigurationError,
} from "../../src/main/updater/nsis-updater";

interface UpdaterInternals {
  checkForUpdates(): Promise<unknown>;
  downloadUpdate(): Promise<unknown>;
  verifySignature(filePath: string): Promise<string | null>;
}

const temporaryDirectories: string[] = [];

afterEach(async () => {
  await Promise.all(
    temporaryDirectories
      .splice(0)
      .map((directory) => rm(directory, { recursive: true, force: true })),
  );
});

async function createFixture(configuration?: string) {
  const root = await mkdtemp(path.join(tmpdir(), "orbitchat-nsis-updater-"));
  temporaryDirectories.push(root);
  const resourcesPath = path.join(root, "resources");
  const userDataPath = path.join(root, "user-data");
  await Promise.all([
    mkdir(resourcesPath, { recursive: true }),
    mkdir(userDataPath, { recursive: true }),
  ]);
  if (configuration !== undefined)
    await writeFile(path.join(resourcesPath, "app-update.yml"), configuration, "utf8");

  const app = {
    getVersion: () => "0.1.0",
    getName: () => "OrbitChat",
    isPackaged: true,
    whenReady: async () => undefined,
    relaunch: () => undefined,
    quit: () => undefined,
    once: vi.fn(),
  } as unknown as App;

  return { root, resourcesPath, userDataPath, app };
}

function internalUpdater(backend: ElectronNsisUpdateBackend): UpdaterInternals {
  return (backend as unknown as { updater: UpdaterInternals }).updater;
}

describe("NSIS publisher verification", () => {
  it("passes only the configured OrbitChat publisher to the upstream Authenticode verifier", async () => {
    const fixture = await createFixture("publisherName: OrbitChat\nupdaterCacheDirName: updates\n");
    const verifyAuthenticode = vi.fn(async () => null);
    const backend = new ElectronNsisUpdateBackend(
      fixture.app,
      "https://updates.example.test/releases/",
      fixture.userDataPath,
      fixture.resourcesPath,
      verifyAuthenticode,
    );
    const filePath = path.join(fixture.root, "OrbitChat-Setup.exe");

    await expect(internalUpdater(backend).verifySignature(filePath)).resolves.toBeNull();
    expect(verifyAuthenticode).toHaveBeenCalledWith(["OrbitChat"], filePath);
  });

  it.each([
    ["missing config", undefined],
    ["wrong publisher", "publisherName: Other\nupdaterCacheDirName: updates\n"],
    ["wrong cache directory", "publisherName: OrbitChat\nupdaterCacheDirName: cache\n"],
  ])("fails closed on %s before feed or download", async (_name, configuration) => {
    const fixture = await createFixture(configuration);
    const verifyAuthenticode = vi.fn(async () => null);
    const backend = new ElectronNsisUpdateBackend(
      fixture.app,
      "https://updates.example.test/releases/",
      fixture.userDataPath,
      fixture.resourcesPath,
      verifyAuthenticode,
    );
    const updater = internalUpdater(backend);
    const checkForUpdates = vi.spyOn(updater, "checkForUpdates");
    const downloadUpdate = vi.spyOn(updater, "downloadUpdate");

    await expect(backend.checkForUpdate()).rejects.toBeInstanceOf(NsisUpdateConfigurationError);
    await expect(internalUpdater(backend).verifySignature("not-used.exe")).resolves.toMatch(
      /configuration is missing or invalid/u,
    );
    await expect(
      backend.downloadUpdate(new AbortController().signal, vi.fn()),
    ).rejects.toBeInstanceOf(NsisUpdateConfigurationError);
    expect(checkForUpdates).not.toHaveBeenCalled();
    expect(downloadUpdate).not.toHaveBeenCalled();
    expect(verifyAuthenticode).not.toHaveBeenCalled();
  });
});
