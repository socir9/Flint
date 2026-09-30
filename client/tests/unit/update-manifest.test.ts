import { createHash, generateKeyPairSync, sign } from "node:crypto";
import { createServer, type IncomingMessage, type Server, type ServerResponse } from "node:http";
import { once } from "node:events";
import { afterEach, describe, expect, it } from "vitest";

import {
  canonicalJson,
  compareUpdateVersions,
  fetchSignedUpdateManifest,
  MAX_UPDATE_ARTIFACT_BYTES,
  MAX_UPDATE_MANIFEST_BYTES,
  UpdateManifestError,
  verifySignedUpdateManifest,
  type UpdateManifestPayload,
} from "../../src/main/updater/manifest";

const sourceUrl = "https://updates.example.test/orbitchat/";
const { privateKey, publicKey } = generateKeyPairSync("ed25519");
const publicKeyBase64 = publicKey.export({ format: "der", type: "spki" }).toString("base64");

function validPayload(): UpdateManifestPayload {
  const digest = createHash("sha256").update("update-fixture").digest("hex");
  const sha512 = createHash("sha512").update("update-fixture").digest("base64");
  return {
    schemaVersion: 1,
    releaseVersion: "0.1.0-rc.1",
    minimumSupportedVersion: "0.1.0-rc.0",
    publishedAt: "2026-09-29T00:00:00.000Z",
    expiresAt: "2026-10-28T00:00:00.000Z",
    channel: "prerelease",
    artifacts: {
      "windows-nsis": {
        distribution: "windows-nsis",
        url: sourceUrl + "OrbitChat-Setup-0.1.0-rc.1.exe",
        sha256: digest,
        sha512,
        size: 14,
      },
      "linux-appimage": {
        distribution: "linux-appimage",
        url: sourceUrl + "orbitchat_0.1.0-rc.1_x86_64.AppImage",
        sha256: digest,
        sha512,
        size: 14,
      },
      "linux-deb": {
        distribution: "linux-deb",
        url: sourceUrl + "orbitchat_0.1.0-rc.1_amd64.deb",
        sha256: digest,
        sha512,
        size: 14,
      },
      "linux-pacman": {
        distribution: "linux-pacman",
        url: sourceUrl + "orbitchat_0.1.0-rc.1_x86_64.pkg.tar.zst",
        sha256: digest,
        sha512,
        size: 14,
      },
    },
  };
}

function signedEnvelope(payload: unknown, key = privateKey, keyId = "release-2026") {
  return Buffer.from(
    JSON.stringify({
      keyId,
      payload,
      signature: sign(null, Buffer.from(canonicalJson(payload)), key).toString("base64"),
    }),
  );
}

const trustedKeys = { "release-2026": { publicKey: publicKeyBase64 } };
const servers: Server[] = [];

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
});

async function startManifestServer(
  handler: (request: IncomingMessage, response: ServerResponse) => void,
): Promise<string> {
  const server = createServer(handler);
  servers.push(server);
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const address = server.address() as { port: number };
  return `http://127.0.0.1:${address.port}`;
}

describe("signed update manifest", () => {
  it("accepts a valid Ed25519 envelope with all supported distributions", () => {
    const payload = validPayload();
    expect(verifySignedUpdateManifest(signedEnvelope(payload), { sourceUrl, trustedKeys })).toEqual(
      payload,
    );
  });

  it("rejects payload substitution and unknown keys", () => {
    const payload = validPayload();
    const envelope = JSON.parse(signedEnvelope(payload).toString("utf8")) as {
      keyId: string;
      payload: UpdateManifestPayload;
      signature: string;
    };
    envelope.payload.releaseVersion = "9.9.9";
    expect(() =>
      verifySignedUpdateManifest(Buffer.from(JSON.stringify(envelope)), { sourceUrl, trustedKeys }),
    ).toThrowError(UpdateManifestError);
    expect(() =>
      verifySignedUpdateManifest(signedEnvelope(payload, privateKey, "unknown-key"), {
        sourceUrl,
        trustedKeys,
      }),
    ).toThrowError(/unknown signing key/);
  });

  it("rejects malformed signatures, malformed JSON, and oversized metadata", () => {
    const envelope = JSON.parse(signedEnvelope(validPayload()).toString("utf8")) as {
      keyId: string;
      payload: UpdateManifestPayload;
      signature: string;
    };
    envelope.signature = "not-base64";
    expect(() =>
      verifySignedUpdateManifest(Buffer.from(JSON.stringify(envelope)), { sourceUrl, trustedKeys }),
    ).toThrowError(UpdateManifestError);
    expect(() =>
      verifySignedUpdateManifest(Buffer.from("{"), { sourceUrl, trustedKeys }),
    ).toThrowError(/not valid JSON/);
    expect(() =>
      verifySignedUpdateManifest(Buffer.alloc(MAX_UPDATE_MANIFEST_BYTES + 1), {
        sourceUrl,
        trustedKeys,
      }),
    ).toThrowError(/size limit/);
  });

  it("rejects unknown schemas, extra fields, and malformed semantic versions", () => {
    const unknownSchema = { ...validPayload(), schemaVersion: 2 };
    expect(() =>
      verifySignedUpdateManifest(signedEnvelope(unknownSchema), { sourceUrl, trustedKeys }),
    ).toThrowError(/schema/);
    const extraField = { ...validPayload(), arbitraryUrl: "https://attacker.test/file" };
    expect(() =>
      verifySignedUpdateManifest(signedEnvelope(extraField), { sourceUrl, trustedKeys }),
    ).toThrowError(/schema/);
    const malformedVersion = { ...validPayload(), releaseVersion: "1.0" };
    expect(() =>
      verifySignedUpdateManifest(signedEnvelope(malformedVersion), { sourceUrl, trustedKeys }),
    ).toThrowError(/schema/);
  });

  it("rejects expired, future-dated, and excessively long-lived signed manifests", () => {
    const now = new Date("2026-09-29T12:00:00.000Z");
    for (const payload of [
      { ...validPayload(), expiresAt: "2026-09-28T00:00:00.000Z" },
      { ...validPayload(), publishedAt: "2026-09-30T00:00:00.000Z" },
      { ...validPayload(), expiresAt: "2026-11-01T00:00:00.000Z" },
    ])
      expect(() =>
        verifySignedUpdateManifest(signedEnvelope(payload), { sourceUrl, trustedKeys, now }),
      ).toThrowError(/validity window/);
  });

  it("rejects missing hashes, unsupported distributions, unsafe URLs, and oversized packages", () => {
    const noHash = validPayload();
    noHash.artifacts["windows-nsis"].sha256 = "bad";
    expect(() =>
      verifySignedUpdateManifest(signedEnvelope(noHash), { sourceUrl, trustedKeys }),
    ).toThrowError(/schema/);

    const unsupported = validPayload() as UpdateManifestPayload & { artifacts: object };
    (unsupported.artifacts as Record<string, unknown>).rpm = {
      distribution: "linux-rpm",
      url: sourceUrl + "orbitchat.rpm",
      sha256: "0".repeat(64),
      sha512: createHash("sha512").update("x").digest("base64"),
      size: 1,
    };
    expect(() =>
      verifySignedUpdateManifest(signedEnvelope(unsupported), { sourceUrl, trustedKeys }),
    ).toThrowError(/schema/);

    const unsafeUrl = validPayload();
    unsafeUrl.artifacts["linux-deb"].url = "https://updates.example.test/private/update.deb";
    expect(() =>
      verifySignedUpdateManifest(signedEnvelope(unsafeUrl), { sourceUrl, trustedKeys }),
    ).toThrowError(/source policy/);

    const oversized = validPayload();
    oversized.artifacts["linux-pacman"].size = MAX_UPDATE_ARTIFACT_BYTES + 1;
    expect(() =>
      verifySignedUpdateManifest(signedEnvelope(oversized), { sourceUrl, trustedKeys }),
    ).toThrowError(/schema/);
  });

  it("allows only loopback HTTP in explicit test configuration", () => {
    const payload = validPayload();
    for (const artifact of Object.values(payload.artifacts))
      artifact.url = artifact.url.replace("https://updates.example.test", "http://127.0.0.1:34567");
    expect(() =>
      verifySignedUpdateManifest(signedEnvelope(payload), {
        sourceUrl: "http://127.0.0.1:34567/orbitchat/",
        trustedKeys,
      }),
    ).toThrowError(/HTTPS/);
    expect(
      verifySignedUpdateManifest(signedEnvelope(payload), {
        sourceUrl: "http://127.0.0.1:34567/orbitchat/",
        trustedKeys,
        allowLocalHttpForTests: true,
      }),
    ).toEqual(payload);
  });

  it("fetches a valid signed manifest and follows a same-origin redirect", async () => {
    const payload = validPayload();
    const origin = await startManifestServer((request, response) => {
      if (request.url === "/releases/update-manifest.json") {
        response.writeHead(302, { location: "/releases/signed.json" }).end();
        return;
      }
      if (request.url === "/releases/signed.json") {
        response.writeHead(200, { "content-length": String(envelope.length) }).end(envelope);
        return;
      }
      response.writeHead(404).end();
    });
    for (const artifact of Object.values(payload.artifacts))
      artifact.url = artifact.url.replace(
        "https://updates.example.test/orbitchat/",
        origin + "/releases/",
      );
    const envelope = signedEnvelope(payload);

    await expect(
      fetchSignedUpdateManifest({
        sourceUrl: origin + "/releases",
        trustedKeys,
        allowLocalHttpForTests: true,
      }),
    ).resolves.toEqual(payload);
  });

  it("rejects cross-origin redirects, 404, invalid JSON, oversized metadata, and timeout", async () => {
    const redirectOrigin = await startManifestServer((_request, response) => {
      response.writeHead(302, { location: "http://127.0.0.1:1/private.json" }).end();
    });
    await expect(
      fetchSignedUpdateManifest({
        sourceUrl: redirectOrigin + "/releases/",
        trustedKeys,
        allowLocalHttpForTests: true,
      }),
    ).rejects.toMatchObject({ code: "source" });

    const responseOrigin = await startManifestServer((request, response) => {
      if (request.url === "/not-found/update-manifest.json") response.writeHead(404).end();
      else if (request.url === "/invalid/update-manifest.json")
        response.writeHead(200, { "content-type": "application/json" }).end("{");
      else
        response.writeHead(200, { "content-length": String(MAX_UPDATE_MANIFEST_BYTES + 1) }).end();
    });
    await expect(
      fetchSignedUpdateManifest({
        sourceUrl: responseOrigin + "/not-found/",
        trustedKeys,
        allowLocalHttpForTests: true,
      }),
    ).rejects.toMatchObject({ code: "network" });
    await expect(
      fetchSignedUpdateManifest({
        sourceUrl: responseOrigin + "/invalid/",
        trustedKeys,
        allowLocalHttpForTests: true,
      }),
    ).rejects.toMatchObject({ code: "invalid-json" });
    await expect(
      fetchSignedUpdateManifest({
        sourceUrl: responseOrigin + "/large/",
        trustedKeys,
        allowLocalHttpForTests: true,
      }),
    ).rejects.toMatchObject({ code: "too-large" });

    const hangingOrigin = await startManifestServer(() => undefined);
    await expect(
      fetchSignedUpdateManifest({
        sourceUrl: hangingOrigin + "/releases/",
        trustedKeys,
        allowLocalHttpForTests: true,
        timeoutMs: 25,
      }),
    ).rejects.toThrow(/timed out/);
  });

  it("rejects same-origin manifest redirects outside the configured base path", async () => {
    const redirectOrigin = await startManifestServer((_request, response) => {
      response.writeHead(302, { location: "/private/update-manifest.json" }).end();
    });
    await expect(
      fetchSignedUpdateManifest({
        sourceUrl: redirectOrigin + "/releases/",
        trustedKeys,
        allowLocalHttpForTests: true,
      }),
    ).rejects.toMatchObject({ code: "source" });
  });
});

describe("update version policy", () => {
  it.each([
    ["newer stable", "0.1.0-rc.0", "0.1.0", "0.1.0-rc.0", "available"],
    ["newer prerelease", "0.1.0-rc.0", "0.1.0-rc.1", "0.1.0-rc.0", "available"],
    ["same release", "0.1.0", "0.1.0", "0.1.0", "up-to-date"],
    ["older release", "0.2.0", "0.1.9", "0.1.0", "up-to-date"],
    ["minimum version unsupported", "0.1.0-rc.0", "0.1.0", "0.1.0", "incompatible"],
  ] as const)(
    "classifies %s",
    (_name, currentVersion, releaseVersion, minimumSupportedVersion, expected) => {
      expect(
        compareUpdateVersions(currentVersion, {
          releaseVersion,
          minimumSupportedVersion,
        }),
      ).toBe(expected);
    },
  );

  it("rejects malformed installed versions", () => {
    expect(() =>
      compareUpdateVersions("not-semver", {
        releaseVersion: "1.0.0",
        minimumSupportedVersion: "0.1.0",
      }),
    ).toThrowError(/Installed application version is invalid/);
  });
});
