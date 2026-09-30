import { createHash, generateKeyPairSync, sign } from "node:crypto";
import { createServer } from "node:http";
import { mkdtemp, mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  UpdateController,
  type NsisUpdateBackend,
  type UpdateScheduler,
} from "../../src/main/updater/controller";
import {
  canonicalJson,
  type UpdateDistribution,
  type UpdateManifestPayload,
} from "../../src/main/updater/manifest";
import type { UpdateState } from "../../src/shared/update";

const sourceUrl = "https://updates.example.test/releases/";
const { privateKey, publicKey } = generateKeyPairSync("ed25519");
const publicKeyBase64 = publicKey.export({ format: "der", type: "spki" }).toString("base64");
const fixedNow = new Date("2026-09-29T12:00:00.000Z");
const packageBytes = Buffer.from("deterministic updater package fixture");
const temporaryDirectories: string[] = [];

afterEach(async () => {
  await Promise.all(
    temporaryDirectories
      .splice(0)
      .map((directory) => rm(directory, { recursive: true, force: true })),
  );
});

function createPayload(releaseVersion = "0.1.0-rc.1"): UpdateManifestPayload {
  const sha256 = createHash("sha256").update(packageBytes).digest("hex");
  const sha512 = createHash("sha512").update(packageBytes).digest("base64");
  const name = `OrbitChat-${releaseVersion}`;
  return {
    schemaVersion: 1,
    releaseVersion,
    minimumSupportedVersion: "0.1.0-rc.0",
    publishedAt: "2026-09-29T00:00:00.000Z",
    expiresAt: "2026-10-28T00:00:00.000Z",
    channel: "prerelease",
    artifacts: {
      "windows-nsis": {
        distribution: "windows-nsis",
        url: sourceUrl + name + ".exe",
        sha256,
        sha512,
        size: packageBytes.length,
      },
      "linux-appimage": {
        distribution: "linux-appimage",
        url: sourceUrl + name + ".AppImage",
        sha256,
        sha512,
        size: packageBytes.length,
      },
      "linux-deb": {
        distribution: "linux-deb",
        url: sourceUrl + name + ".deb",
        sha256,
        sha512,
        size: packageBytes.length,
      },
      "linux-pacman": {
        distribution: "linux-pacman",
        url: sourceUrl + name + ".pkg.tar.zst",
        sha256,
        sha512,
        size: packageBytes.length,
      },
    },
  };
}

function signPayload(payload: UpdateManifestPayload): Buffer {
  return Buffer.from(
    JSON.stringify({
      keyId: "release-2026",
      payload,
      signature: sign(null, Buffer.from(canonicalJson(payload)), privateKey).toString("base64"),
    }),
  );
}

async function createScenario(
  distribution: UpdateDistribution = "linux-appimage",
  releaseVersion = "0.1.0-rc.1",
) {
  const userDataPath = await mkdtemp(path.join(tmpdir(), "orbitchat-update-controller-"));
  temporaryDirectories.push(userDataPath);
  const payload = createPayload(releaseVersion);
  const calls: string[] = [];
  let manifestStatus = 200;
  const fetcher = async (input: RequestInfo | URL): Promise<Response> => {
    const requestUrl =
      input instanceof URL ? input.href : input instanceof Request ? input.url : String(input);
    calls.push(requestUrl);
    if (requestUrl === new URL("update-manifest.json", sourceUrl).href)
      return new Response(new Uint8Array(signPayload(payload)), { status: manifestStatus });
    if (Object.values(payload.artifacts).some((artifact) => artifact.url === requestUrl))
      return new Response(new Uint8Array(packageBytes), {
        status: 200,
        headers: { "content-length": String(packageBytes.length) },
      });
    return new Response(null, { status: 404 });
  };

  return {
    userDataPath,
    payload,
    calls,
    options: (overrides: Partial<ConstructorParameters<typeof UpdateController>[0]> = {}) => ({
      sourceUrl,
      trustedKeys: { "release-2026": publicKeyBase64 },
      currentVersion: "0.1.0-rc.0",
      distribution,
      userDataPath,
      fetcher,
      now: () => fixedNow,
      showVerifiedPackage: vi.fn(async () => undefined),
      beginUpdateRestart: vi.fn(),
      ...overrides,
    }),
    setStatus: (status: number) => {
      manifestStatus = status;
    },
  };
}

function createNsisBackend(
  payload: UpdateManifestPayload,
  userDataPath: string,
  fileUrl = payload.artifacts["windows-nsis"].url,
  isAdminRightsRequired = false,
): NsisUpdateBackend & { apply: ReturnType<typeof vi.fn> } {
  const artifact = payload.artifacts["windows-nsis"];
  const apply = vi.fn();
  return {
    checkForUpdate: async () => ({
      isUpdateAvailable: true,
      updateInfo: {
        version: payload.releaseVersion,
        releaseDate: payload.publishedAt,
        files: [{ url: fileUrl, size: artifact.size, sha512: artifact.sha512 }],
        path: fileUrl,
        sha512: artifact.sha512,
        isAdminRightsRequired,
      },
    }),
    downloadUpdate: async (_signal, onProgress) => {
      const directory = path.join(userDataPath, "updates");
      await mkdir(directory, { recursive: true });
      const filePath = path.join(directory, "OrbitChat-Setup.exe");
      await writeFile(filePath, packageBytes);
      onProgress({
        total: packageBytes.length,
        delta: packageBytes.length,
        transferred: packageBytes.length,
        percent: 100,
        bytesPerSecond: packageBytes.length,
      });
      return filePath;
    },
    cancelDownload: vi.fn(),
    quitAndInstall: apply,
    apply,
  };
}

describe("update controller", () => {
  it("keeps source-free builds disabled without making network requests", async () => {
    const scenario = await createScenario();
    const controller = new UpdateController(scenario.options({ sourceUrl: null, trustedKeys: {} }));
    const state = await controller.checkForUpdates();
    expect(state.status).toBe("failed");
    if (state.status === "failed") expect(state.errorCode).toBe("source-unavailable");
    expect(scenario.calls).toEqual([]);
  });

  it("cleans crash-leftover staging when a new controller starts without in-memory state", async () => {
    const scenario = await createScenario();
    const updatesDirectory = path.join(scenario.userDataPath, "updates");
    const staleDirectory = path.join(updatesDirectory, ".orbitchat-update-crash-leftover");
    const unrelatedFile = path.join(updatesDirectory, "user-note.txt");
    await mkdir(staleDirectory, { recursive: true });
    await writeFile(path.join(staleDirectory, "partial.deb.part"), "incomplete");
    await writeFile(unrelatedFile, "preserve");
    const controller = new UpdateController(scenario.options());

    await controller.cleanupStaleStaging();

    expect(await readdir(updatesDirectory)).toEqual(["user-note.txt"]);
  });

  it("does not restore a staged update after a process restart before apply", async () => {
    const scenario = await createScenario("linux-appimage");
    const firstProcess = new UpdateController(scenario.options());
    expect((await firstProcess.checkForUpdates()).status).toBe("available");
    expect((await firstProcess.downloadUpdate()).status).toBe("ready-to-apply");

    const restartedProcess = new UpdateController(scenario.options());
    await restartedProcess.cleanupStaleStaging();

    expect(restartedProcess.getState().status).toBe("idle");
    expect((await restartedProcess.applyUpdate()).status).toBe("idle");
    expect(await readdir(path.join(scenario.userDataPath, "updates"))).toEqual([
      "manifest-version.json",
    ]);
  });

  it("checks the signed source and exposes only a newer compatible release", async () => {
    const scenario = await createScenario();
    const controller = new UpdateController(scenario.options());
    const states: UpdateState[] = [];
    controller.subscribe((state) => states.push(state));
    const state = await controller.checkForUpdates();
    expect(state.status).toBe("available");
    if (state.status === "available") expect(state.availableVersion).toBe("0.1.0-rc.1");
    expect(states.map((item) => item.status)).toEqual(["checking", "available"]);
    expect(scenario.calls).toEqual([new URL("update-manifest.json", sourceUrl).href]);
  });

  it("fetches a signed manifest and artifact over loopback HTTP and hands off verified bytes", async () => {
    const payload = createPayload();
    const server = createServer((request, response) => {
      const pathname = new URL(request.url ?? "/", "http://127.0.0.1").pathname;
      if (pathname === "/releases/update-manifest.json") {
        const body = signPayload(localPayload);
        response.writeHead(200, {
          "content-type": "application/json",
          "content-length": String(body.byteLength),
        });
        response.end(body);
        return;
      }
      const artifact = localPayload.artifacts["linux-appimage"];
      if (pathname === new URL(artifact.url).pathname) {
        response.writeHead(200, {
          "content-type": "application/octet-stream",
          "content-length": String(packageBytes.byteLength),
        });
        response.end(packageBytes);
        return;
      }
      response.writeHead(404).end();
    });
    await new Promise<void>((resolve, reject) => {
      server.once("error", reject);
      server.listen(0, "127.0.0.1", resolve);
    });
    const address = server.address() as AddressInfo;
    const localSourceUrl = `http://127.0.0.1:${address.port}/releases/`;
    const localPayload: UpdateManifestPayload = {
      ...payload,
      artifacts: {
        "windows-nsis": {
          ...payload.artifacts["windows-nsis"],
          url: new URL("OrbitChat-0.1.0-rc.1.exe", localSourceUrl).href,
        },
        "linux-appimage": {
          ...payload.artifacts["linux-appimage"],
          url: new URL("OrbitChat-0.1.0-rc.1.AppImage", localSourceUrl).href,
        },
        "linux-deb": {
          ...payload.artifacts["linux-deb"],
          url: new URL("OrbitChat-0.1.0-rc.1.deb", localSourceUrl).href,
        },
        "linux-pacman": {
          ...payload.artifacts["linux-pacman"],
          url: new URL("OrbitChat-0.1.0-rc.1.pkg.tar.zst", localSourceUrl).href,
        },
      },
    };
    const userDataPath = await mkdtemp(path.join(tmpdir(), "orbitchat-update-http-"));
    temporaryDirectories.push(userDataPath);
    const showVerifiedPackage = vi.fn(async (filePath: string) => {
      expect(await readFile(filePath)).toEqual(packageBytes);
    });
    const controller = new UpdateController({
      sourceUrl: localSourceUrl,
      trustedKeys: { "release-2026": publicKeyBase64 },
      currentVersion: "0.1.0-rc.0",
      distribution: "linux-appimage",
      userDataPath,
      allowLocalHttpForTests: true,
      showVerifiedPackage,
      beginUpdateRestart: vi.fn(),
    });

    try {
      expect((await controller.checkForUpdates()).status).toBe("available");
      expect((await controller.downloadUpdate()).status).toBe("ready-to-apply");
      await controller.applyUpdate();
      expect(showVerifiedPackage).toHaveBeenCalledOnce();
    } finally {
      await new Promise<void>((resolve, reject) => {
        server.close((error) => (error ? reject(error) : resolve()));
      });
    }
  });

  it("downloads and verifies a deb but only reveals it for package-manager handoff", async () => {
    const scenario = await createScenario("linux-deb");
    const options = scenario.options();
    const showVerifiedPackage = vi.fn(async () => undefined);
    const controller = new UpdateController({ ...options, showVerifiedPackage });
    await controller.checkForUpdates();
    const ready = await controller.downloadUpdate();
    expect(ready.status).toBe("ready-to-apply");
    if (ready.status === "ready-to-apply") {
      expect(ready.applyAction).toBe("show-verified-package");
      expect(ready.instruction).toMatch(/system package manager/);
    }
    expect(scenario.calls).toContain(scenario.payload.artifacts["linux-deb"].url);
    await controller.applyUpdate();
    expect(showVerifiedPackage).toHaveBeenCalledWith(expect.stringContaining(".deb"));
  });

  it("keeps the installed version usable and retries after a package handoff failure", async () => {
    const scenario = await createScenario("linux-deb");
    const showVerifiedPackage = vi.fn(async () => undefined);
    showVerifiedPackage.mockRejectedValueOnce(new Error("file manager is unavailable"));
    const controller = new UpdateController({ ...scenario.options(), showVerifiedPackage });
    await controller.checkForUpdates();
    await controller.downloadUpdate();

    const failed = await controller.applyUpdate();
    expect(failed).toMatchObject({
      status: "failed",
      currentVersion: "0.1.0-rc.0",
      errorCode: "apply",
      retryable: true,
    });

    expect((await controller.checkForUpdates()).status).toBe("available");
    expect((await controller.downloadUpdate()).status).toBe("ready-to-apply");
    expect((await controller.applyUpdate()).status).toBe("ready-to-apply");
    expect(showVerifiedPackage).toHaveBeenCalledTimes(2);
    expect(controller.getState().currentVersion).toBe("0.1.0-rc.0");
  });

  it("hands off a verified pacman package without restarting or escalating privileges", async () => {
    const scenario = await createScenario("linux-pacman");
    const showVerifiedPackage = vi.fn(async () => undefined);
    const beginUpdateRestart = vi.fn();
    const controller = new UpdateController({
      ...scenario.options(),
      showVerifiedPackage,
      beginUpdateRestart,
    });
    await controller.checkForUpdates();

    const ready = await controller.downloadUpdate();
    expect(ready).toMatchObject({
      status: "ready-to-apply",
      distribution: "linux-pacman",
      applyAction: "show-verified-package",
    });
    if (ready.status === "ready-to-apply") expect(ready.instruction).toMatch(/pacman/u);

    await controller.applyUpdate();
    expect(showVerifiedPackage).toHaveBeenCalledWith(expect.stringContaining(".pkg.tar.zst"));
    expect(beginUpdateRestart).not.toHaveBeenCalled();
  });

  it("rejects a mutated staged artifact and can recover with a fresh download", async () => {
    const scenario = await createScenario("linux-appimage");
    const showVerifiedPackage = vi.fn(async () => undefined);
    const controller = new UpdateController({ ...scenario.options(), showVerifiedPackage });
    await controller.checkForUpdates();
    await controller.downloadUpdate();

    const updatesDirectory = path.join(scenario.userDataPath, "updates");
    const stagingDirectory = (await readdir(updatesDirectory)).find((entry) =>
      entry.startsWith(".orbitchat-update-"),
    );
    expect(stagingDirectory).toBeDefined();
    const stagedDirectory = path.join(updatesDirectory, stagingDirectory!);
    const stagedFile = (await readdir(stagedDirectory))[0];
    expect(stagedFile).toBeDefined();
    const modifiedBytes = Buffer.from(packageBytes);
    modifiedBytes[0] = (modifiedBytes[0] ?? 0) ^ 0xff;
    await writeFile(path.join(stagedDirectory, stagedFile!), modifiedBytes);

    const rejected = await controller.applyUpdate();
    expect(rejected).toMatchObject({
      status: "failed",
      currentVersion: "0.1.0-rc.0",
      errorCode: "apply",
      retryable: true,
    });
    expect(showVerifiedPackage).not.toHaveBeenCalled();

    expect((await controller.checkForUpdates()).status).toBe("available");
    expect((await controller.downloadUpdate()).status).toBe("ready-to-apply");
    await controller.applyUpdate();
    expect(showVerifiedPackage).toHaveBeenCalledOnce();
    expect(controller.getState().currentVersion).toBe("0.1.0-rc.0");
  });

  it("uses signed metadata matching and controlled restart for NSIS", async () => {
    const scenario = await createScenario("windows-nsis");
    const options = scenario.options();
    const updater = createNsisBackend(scenario.payload, scenario.userDataPath);
    const beginUpdateRestart = vi.fn();
    const controller = new UpdateController({
      ...options,
      nsisUpdater: updater,
      beginUpdateRestart,
    });
    expect((await controller.checkForUpdates()).status).toBe("available");
    expect((await controller.downloadUpdate()).status).toBe("ready-to-apply");
    expect((await controller.applyUpdate()).status).toBe("applying");
    expect(beginUpdateRestart).toHaveBeenCalledOnce();
    expect(updater.apply).toHaveBeenCalledOnce();
  });

  it("rejects an NSIS feed whose URL differs from the signed manifest", async () => {
    const scenario = await createScenario("windows-nsis");
    const options = scenario.options();
    const updater = createNsisBackend(
      scenario.payload,
      scenario.userDataPath,
      sourceUrl + "attacker.exe",
    );
    const download = vi.spyOn(updater, "downloadUpdate");
    const controller = new UpdateController({ ...options, nsisUpdater: updater });
    const state = await controller.checkForUpdates();
    expect(state.status).toBe("failed");
    if (state.status === "failed") expect(state.errorCode).toBe("manifest-invalid");
    expect(download).not.toHaveBeenCalled();
  });

  it("rejects unsigned NSIS metadata that requests administrative rights", async () => {
    const scenario = await createScenario("windows-nsis");
    const updater = createNsisBackend(
      scenario.payload,
      scenario.userDataPath,
      scenario.payload.artifacts["windows-nsis"].url,
      true,
    );
    const download = vi.spyOn(updater, "downloadUpdate");
    const controller = new UpdateController({ ...scenario.options(), nsisUpdater: updater });

    expect(await controller.checkForUpdates()).toMatchObject({
      status: "failed",
      errorCode: "manifest-invalid",
    });
    expect(download).not.toHaveBeenCalled();
    expect(updater.apply).not.toHaveBeenCalled();
  });

  it("rejects rollback and recovers after a retryable network error", async () => {
    const rollback = await createScenario("linux-appimage", "0.1.0-rc.0");
    const rollbackController = new UpdateController(
      rollback.options({ currentVersion: "0.1.0-rc.1" }),
    );
    const rollbackState = await rollbackController.checkForUpdates();
    expect(rollbackState.status).toBe("failed");
    if (rollbackState.status === "failed") expect(rollbackState.errorCode).toBe("rollback");

    const retry = await createScenario();
    retry.setStatus(503);
    const controller = new UpdateController(retry.options());
    const failed = await controller.checkForUpdates();
    expect(failed.status).toBe("failed");
    if (failed.status === "failed") expect(failed.retryable).toBe(true);
    retry.setStatus(200);
    expect((await controller.checkForUpdates()).status).toBe("available");
  });

  it("rejects a signed release from a key not trusted by the build", async () => {
    const scenario = await createScenario();
    const controller = new UpdateController(
      scenario.options({ trustedKeys: { "wrong-release-key": publicKeyBase64 } }),
    );

    expect(await controller.checkForUpdates()).toMatchObject({
      status: "failed",
      errorCode: "signature-invalid",
    });
  });

  it("does not check or download for an unsupported installation", async () => {
    const scenario = await createScenario();
    const controller = new UpdateController(scenario.options({ distribution: "unsupported" }));

    expect(await controller.checkForUpdates()).toMatchObject({
      status: "failed",
      errorCode: "unsupported-distribution",
      retryable: false,
    });
    expect(scenario.calls).toEqual([]);
  });

  it("reports an equal signed version as up to date", async () => {
    const scenario = await createScenario("linux-appimage", "0.1.0-rc.0");
    const controller = new UpdateController(scenario.options());

    expect((await controller.checkForUpdates()).status).toBe("up-to-date");
    expect((await controller.downloadUpdate()).status).toBe("up-to-date");
    expect(scenario.calls).toEqual([new URL("update-manifest.json", sourceUrl).href]);
  });

  it("schedules delayed check-only automatic work deterministically", async () => {
    const scenario = await createScenario();
    let fireCheck: (() => void) | undefined;
    let intervalDelay = 0;
    const scheduler = {
      setTimeout: (callback: () => void) => {
        fireCheck = callback;
        return { unref: vi.fn() } as unknown as NodeJS.Timeout;
      },
      clearTimeout: vi.fn(),
      setInterval: (_callback: () => void, delayMs: number) => {
        intervalDelay = delayMs;
        return { unref: vi.fn() } as unknown as NodeJS.Timeout;
      },
      clearInterval: vi.fn(),
    } satisfies UpdateScheduler;
    const controller = new UpdateController(
      scenario.options({ autoCheckDelayMs: 5_000, autoCheckIntervalMs: 60_000, scheduler }),
    );
    const stop = controller.startAutomaticChecks();
    expect(scenario.calls).toEqual([]);
    fireCheck?.();
    await controller.checkForUpdates();
    expect(controller.getState().status).toBe("available");
    expect(intervalDelay).toBe(60_000);
    expect(scenario.calls).toEqual([new URL("update-manifest.json", sourceUrl).href]);
    stop();
    expect(scheduler.clearInterval).toHaveBeenCalledOnce();
  });
});
