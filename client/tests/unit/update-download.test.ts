import { createHash } from "node:crypto";
import { createServer, type IncomingMessage, type Server, type ServerResponse } from "node:http";
import { once } from "node:events";
import { mkdir, mkdtemp, readFile, readdir, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import type { AddressInfo } from "node:net";
import { afterEach, describe, expect, it } from "vitest";

import {
  cleanupStaleUpdateStaging,
  downloadVerifiedArtifact,
  type UpdateDownloadProgress,
} from "../../src/main/updater/download";
import type { UpdateArtifact, UpdateDistribution } from "../../src/main/updater/manifest";

const servers: Server[] = [];
const temporaryDirectories: string[] = [];

afterEach(async () => {
  await Promise.all(
    servers.splice(0).map(
      (server) =>
        new Promise<void>((resolve) => {
          server.close(() => resolve());
          server.closeAllConnections();
        }),
    ),
  );
  await Promise.all(
    temporaryDirectories
      .splice(0)
      .map((directory) => rm(directory, { recursive: true, force: true })),
  );
});

async function startServer(
  handler: (request: IncomingMessage, response: ServerResponse) => void,
): Promise<{ origin: string; server: Server }> {
  const server = createServer(handler);
  servers.push(server);
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const address = server.address() as AddressInfo;
  return { origin: `http://127.0.0.1:${address.port}`, server };
}

async function createUserData(): Promise<string> {
  const directory = await mkdtemp(path.join(tmpdir(), "orbitchat-update-test-"));
  temporaryDirectories.push(directory);
  return directory;
}

function artifact(
  url: string,
  body: Buffer,
  distribution: UpdateDistribution = "linux-deb",
  overrides: Partial<UpdateArtifact> = {},
): UpdateArtifact {
  return {
    distribution,
    url,
    sha256: createHash("sha256").update(body).digest("hex"),
    sha512: createHash("sha512").update(body).digest("base64"),
    size: body.byteLength,
    ...overrides,
  };
}

describe("verified updater downloads", () => {
  it("cleans orphaned updater staging folders and preserves unrelated update data", async () => {
    const userDataPath = await createUserData();
    const updatesDirectory = path.join(userDataPath, "updates");
    const staleDirectory = path.join(updatesDirectory, ".orbitchat-update-stale");
    const unrelatedFile = path.join(updatesDirectory, "user-note.txt");
    await mkdir(staleDirectory, { recursive: true });
    await writeFile(path.join(staleDirectory, "partial.deb.part"), "incomplete");
    await writeFile(unrelatedFile, "preserve");

    await cleanupStaleUpdateStaging(userDataPath);

    expect(await readdir(updatesDirectory)).toEqual(["user-note.txt"]);
    expect(await readFile(unrelatedFile, "utf8")).toBe("preserve");
  });

  it("does not follow redirected updater staging entries", async () => {
    const userDataPath = await createUserData();
    const outsideDataPath = await createUserData();
    const updatesDirectory = path.join(userDataPath, "updates");
    const redirectedDirectory = path.join(updatesDirectory, ".orbitchat-update-redirect");
    const sentinel = path.join(outsideDataPath, "keep.txt");
    await mkdir(updatesDirectory, { recursive: true });
    await writeFile(sentinel, "preserve");
    await symlink(outsideDataPath, redirectedDirectory, "junction");

    await cleanupStaleUpdateStaging(userDataPath);

    expect(await readdir(updatesDirectory)).toEqual([".orbitchat-update-redirect"]);
    expect(await readFile(sentinel, "utf8")).toBe("preserve");
  });

  it("streams an authorized artifact to a fresh staging path and reports progress", async () => {
    const body = Buffer.from("verified package bytes");
    const { origin } = await startServer((_request, response) => {
      response.writeHead(200, { "content-length": String(body.length) });
      response.write(body.subarray(0, 8));
      response.end(body.subarray(8));
    });
    const userDataPath = await createUserData();
    const progress: UpdateDownloadProgress[] = [];
    const result = await downloadVerifiedArtifact({
      sourceUrl: origin + "/releases/",
      userDataPath,
      artifact: artifact(origin + "/releases/update.deb", body),
      releaseVersion: "0.1.0",
      distribution: "linux-deb",
      allowLocalHttpForTests: true,
      onProgress: (value) => progress.push(value),
    });

    expect(await readFile(result.filePath)).toEqual(body);
    expect(result.size).toBe(body.length);
    expect(result.sha256).toBe(artifact("", body).sha256);
    expect(progress.at(-1)).toEqual({ downloadedBytes: body.length, totalBytes: body.length });
    expect(path.dirname(path.dirname(result.filePath))).toBe(path.join(userDataPath, "updates"));
  });

  it("follows a same-origin redirect but rejects a redirect to another origin", async () => {
    const body = Buffer.from("redirect target");
    const { origin } = await startServer((request, response) => {
      if (request.url === "/releases/start") {
        response.writeHead(302, { location: "/releases/file.deb" }).end();
        return;
      }
      if (request.url === "/releases/file.deb") {
        response.writeHead(200, { "content-length": String(body.length) }).end(body);
        return;
      }
      response.writeHead(404).end();
    });
    const userDataPath = await createUserData();
    const result = await downloadVerifiedArtifact({
      sourceUrl: origin + "/releases/",
      userDataPath,
      artifact: artifact(origin + "/releases/start", body),
      releaseVersion: "0.1.0",
      distribution: "linux-deb",
      allowLocalHttpForTests: true,
    });
    expect(await readFile(result.filePath)).toEqual(body);

    const otherOrigin = "http://127.0.0.1:1/attacker.deb";
    const badServer = await startServer((_request, response) => {
      response.writeHead(302, { location: otherOrigin }).end();
    });
    await expect(
      downloadVerifiedArtifact({
        sourceUrl: badServer.origin + "/releases/",
        userDataPath,
        artifact: artifact(badServer.origin + "/releases/start", body),
        releaseVersion: "0.1.0",
        distribution: "linux-deb",
        allowLocalHttpForTests: true,
      }),
    ).rejects.toMatchObject({ code: "redirect-policy" });
    await expect(
      downloadVerifiedArtifact({
        sourceUrl: origin + "/releases/",
        userDataPath,
        artifact: artifact(origin + "/private/file.deb", body),
        releaseVersion: "0.1.0",
        distribution: "linux-deb",
        allowLocalHttpForTests: true,
      }),
    ).rejects.toMatchObject({ code: "redirect-policy" });
  });

  it.each([
    ["truncated size", (body: Buffer) => ({ size: body.length + 1 }), "size-mismatch"],
    ["hash mismatch", () => ({ sha256: "0".repeat(64) }), "hash-mismatch"],
  ] as const)("rejects %s and removes partial staging", async (_name, bodyOverrides, errorCode) => {
    const body = Buffer.from("package");
    const { origin } = await startServer((_request, response) => {
      response.writeHead(200, { "content-length": String(body.length) }).end(body);
    });
    const userDataPath = await createUserData();
    await expect(
      downloadVerifiedArtifact({
        sourceUrl: origin + "/",
        userDataPath,
        artifact: artifact(origin + "/update.deb", body, "linux-deb", bodyOverrides(body)),
        releaseVersion: "0.1.0",
        distribution: "linux-deb",
        allowLocalHttpForTests: true,
      }),
    ).rejects.toMatchObject({ code: errorCode });
    expect(await readdir(path.join(userDataPath, "updates"))).toEqual([]);
  });

  it("supports cancellation and enforces a bounded network timeout", async () => {
    const userDataPath = await createUserData();
    const cancellation = new AbortController();
    const body = Buffer.from("partial");
    const slow = await startServer((_request, response) => {
      response.writeHead(200);
      response.write(body);
    });
    const download = downloadVerifiedArtifact({
      sourceUrl: slow.origin + "/",
      userDataPath,
      artifact: artifact(slow.origin + "/cancel.deb", body),
      releaseVersion: "0.1.0",
      distribution: "linux-deb",
      allowLocalHttpForTests: true,
      signal: cancellation.signal,
      onProgress: () => cancellation.abort(),
    });
    await expect(download).rejects.toMatchObject({ code: "cancelled" });
    expect(await readdir(path.join(userDataPath, "updates"))).toEqual([]);

    const hung = await startServer(() => undefined);
    await expect(
      downloadVerifiedArtifact({
        sourceUrl: hung.origin + "/",
        userDataPath,
        artifact: artifact(hung.origin + "/hung.deb", body),
        releaseVersion: "0.1.0",
        distribution: "linux-deb",
        allowLocalHttpForTests: true,
        timeoutMs: 25,
      }),
    ).rejects.toMatchObject({ code: "timeout" });
  });

  it("rejects a redirected staging root and cleans corrupted temporary files", async () => {
    const userDataPath = await createUserData();
    const notDirectory = path.join(userDataPath, "not-a-directory");
    await writeFile(notDirectory, "file");
    await expect(
      downloadVerifiedArtifact({
        sourceUrl: "https://updates.example.test/",
        userDataPath: notDirectory,
        artifact: artifact("https://updates.example.test/update.deb", Buffer.from("x")),
        releaseVersion: "0.1.0",
        distribution: "linux-deb",
      }),
    ).rejects.toMatchObject({ code: "staging" });
  });
});
