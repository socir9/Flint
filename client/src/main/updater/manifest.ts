import { createPublicKey, verify, type KeyObject } from "node:crypto";

import semver from "semver";
import { z } from "zod";

export const MAX_UPDATE_MANIFEST_BYTES = 256 * 1024;
export const MAX_UPDATE_ARTIFACT_BYTES = 2 * 1024 * 1024 * 1024;
export const MAX_UPDATE_MANIFEST_VALIDITY_MS = 30 * 24 * 60 * 60 * 1000;

export const updateDistributionSchema = z.enum([
  "windows-nsis",
  "linux-appimage",
  "linux-deb",
  "linux-pacman",
]);

const base64Sha512Schema = z
  .string()
  .regex(/^[A-Za-z0-9+/]{86}==$|^[A-Za-z0-9+/]{87}=$/u)
  .refine((value) => {
    const decoded = Buffer.from(value, "base64");
    return decoded.byteLength === 64 && decoded.toString("base64") === value;
  });

const artifactFields = {
  url: z.string().url().max(2048),
  sha256: z.string().regex(/^[a-f0-9]{64}$/u),
  sha512: base64Sha512Schema,
  size: z.number().int().positive().max(MAX_UPDATE_ARTIFACT_BYTES),
};

export const updateArtifactSchema = z
  .object({
    distribution: updateDistributionSchema,
    ...artifactFields,
  })
  .strict();

export const updateManifestPayloadSchema = z
  .object({
    schemaVersion: z.literal(1),
    releaseVersion: z.string().max(64).refine(isValidSemverVersion),
    minimumSupportedVersion: z.string().max(64).refine(isValidSemverVersion),
    publishedAt: z.string().datetime({ offset: true }),
    expiresAt: z.string().datetime({ offset: true }),
    channel: z.enum(["stable", "prerelease"]),
    artifacts: z
      .object({
        "windows-nsis": z
          .object({ ...artifactFields, distribution: z.literal("windows-nsis") })
          .strict(),
        "linux-appimage": z
          .object({ ...artifactFields, distribution: z.literal("linux-appimage") })
          .strict(),
        "linux-deb": z.object({ ...artifactFields, distribution: z.literal("linux-deb") }).strict(),
        "linux-pacman": z
          .object({ ...artifactFields, distribution: z.literal("linux-pacman") })
          .strict(),
      })
      .strict(),
  })
  .strict()
  .superRefine((manifest, context) => {
    const releaseVersionValid = isValidSemverVersion(manifest.releaseVersion);
    const minimumVersionValid = isValidSemverVersion(manifest.minimumSupportedVersion);
    if (
      releaseVersionValid &&
      minimumVersionValid &&
      !semver.lte(manifest.minimumSupportedVersion, manifest.releaseVersion)
    ) {
      context.addIssue({
        code: "custom",
        path: ["minimumSupportedVersion"],
        message: "Minimum supported version must not exceed release version",
      });
    }
    const releaseIsPrerelease =
      releaseVersionValid && semver.prerelease(manifest.releaseVersion) !== null;
    if (manifest.channel === "stable" && releaseIsPrerelease) {
      context.addIssue({
        code: "custom",
        path: ["channel"],
        message: "Stable channel cannot publish a prerelease version",
      });
    }
    if (manifest.channel === "prerelease" && releaseVersionValid && !releaseIsPrerelease) {
      context.addIssue({
        code: "custom",
        path: ["channel"],
        message: "Prerelease channel requires a prerelease version",
      });
    }
  });

const signedManifestEnvelopeSchema = z
  .object({
    keyId: z.string().regex(/^[A-Za-z0-9._-]{1,64}$/u),
    payload: z.unknown(),
    signature: z.string().regex(/^[A-Za-z0-9+/]{86}==$|^[A-Za-z0-9+/]{87}=$/u),
  })
  .strict();

export type UpdateDistribution = z.infer<typeof updateDistributionSchema>;
export type UpdateManifestPayload = z.infer<typeof updateManifestPayloadSchema>;
export type UpdateArtifact = z.infer<typeof updateArtifactSchema>;

export interface TrustedUpdateKey {
  readonly publicKey: string;
}

export type UpdateManifestErrorCode =
  | "source"
  | "network"
  | "too-large"
  | "invalid-json"
  | "invalid-envelope"
  | "unknown-key"
  | "invalid-signature"
  | "invalid-schema"
  | "expired"
  | "invalid-artifact-url"
  | "invalid-version";

export class UpdateManifestError extends Error {
  constructor(
    readonly code: UpdateManifestErrorCode,
    message: string,
  ) {
    super(message);
    this.name = "UpdateManifestError";
  }
}

export interface ManifestVerificationOptions {
  readonly sourceUrl: string;
  readonly trustedKeys: Readonly<Record<string, TrustedUpdateKey>>;
  readonly allowLocalHttpForTests?: boolean;
  readonly now?: Date;
}

export function verifySignedUpdateManifest(
  manifestBytes: Uint8Array,
  options: ManifestVerificationOptions,
): UpdateManifestPayload {
  if (manifestBytes.byteLength > MAX_UPDATE_MANIFEST_BYTES)
    throw new UpdateManifestError("too-large", "Update manifest exceeds the size limit");

  const source = parseUpdateSourceUrl(options.sourceUrl, options.allowLocalHttpForTests === true);
  if (!source.pathname.endsWith("/")) source.pathname += "/";
  let decoded: unknown;
  try {
    decoded = JSON.parse(Buffer.from(manifestBytes).toString("utf8"));
  } catch {
    throw new UpdateManifestError("invalid-json", "Update manifest is not valid JSON");
  }

  const envelopeResult = signedManifestEnvelopeSchema.safeParse(decoded);
  if (!envelopeResult.success)
    throw new UpdateManifestError("invalid-envelope", "Update manifest envelope is invalid");

  const trustedKey = options.trustedKeys[envelopeResult.data.keyId];
  if (!trustedKey)
    throw new UpdateManifestError("unknown-key", "Update manifest uses an unknown signing key");

  const signature = Buffer.from(envelopeResult.data.signature, "base64");
  let publicKey: KeyObject;
  try {
    publicKey = createPublicKey({
      key: Buffer.from(trustedKey.publicKey, "base64"),
      format: "der",
      type: "spki",
    });
  } catch {
    throw new UpdateManifestError("unknown-key", "Trusted update key is invalid");
  }
  if (
    publicKey.asymmetricKeyType !== "ed25519" ||
    !verify(null, Buffer.from(canonicalJson(envelopeResult.data.payload)), publicKey, signature)
  )
    throw new UpdateManifestError("invalid-signature", "Update manifest signature is invalid");

  const payloadResult = updateManifestPayloadSchema.safeParse(envelopeResult.data.payload);
  if (!payloadResult.success)
    throw new UpdateManifestError("invalid-schema", "Update manifest schema is invalid");
  const nowMs = (options.now ?? new Date()).getTime();
  const publishedAtMs = Date.parse(payloadResult.data.publishedAt);
  const expiresAtMs = Date.parse(payloadResult.data.expiresAt);
  if (
    publishedAtMs > nowMs + 5 * 60 * 1000 ||
    expiresAtMs <= nowMs ||
    expiresAtMs <= publishedAtMs ||
    expiresAtMs - publishedAtMs > MAX_UPDATE_MANIFEST_VALIDITY_MS
  )
    throw new UpdateManifestError(
      "expired",
      "Update manifest is expired or outside its validity window",
    );

  for (const artifact of Object.values(payloadResult.data.artifacts)) {
    let artifactUrl: URL;
    try {
      artifactUrl = new URL(artifact.url);
    } catch {
      throw new UpdateManifestError("invalid-artifact-url", "Update artifact URL is invalid");
    }
    const allowedProtocol =
      artifactUrl.protocol === "https:" ||
      (options.allowLocalHttpForTests === true &&
        artifactUrl.protocol === "http:" &&
        isLoopback(artifactUrl.hostname));
    if (
      !allowedProtocol ||
      artifactUrl.origin !== source.origin ||
      !artifactUrl.pathname.startsWith(source.pathname) ||
      artifactUrl.username ||
      artifactUrl.password ||
      artifactUrl.search ||
      artifactUrl.hash
    )
      throw new UpdateManifestError(
        "invalid-artifact-url",
        "Update artifact URL violates the configured source policy",
      );
  }

  return payloadResult.data;
}

export function compareUpdateVersions(
  currentVersion: string,
  manifest: Pick<UpdateManifestPayload, "releaseVersion" | "minimumSupportedVersion">,
): "available" | "up-to-date" | "incompatible" {
  if (!isValidSemverVersion(currentVersion))
    throw new UpdateManifestError("invalid-version", "Installed application version is invalid");
  if (semver.lt(currentVersion, manifest.minimumSupportedVersion)) return "incompatible";
  return semver.gt(manifest.releaseVersion, currentVersion) ? "available" : "up-to-date";
}

export function canonicalJson(value: unknown): string {
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map(canonicalJson).join(",")}]`;
  const record = value as Record<string, unknown>;
  return `{${Object.keys(record)
    .sort()
    .map((key) => `${JSON.stringify(key)}:${canonicalJson(record[key])}`)
    .join(",")}}`;
}

export function parseUpdateSourceUrl(value: string, allowLocalHttpForTests = false): URL {
  let source: URL;
  try {
    source = new URL(value);
  } catch {
    throw new UpdateManifestError("source", "Update source URL is invalid");
  }
  const allowedProtocol =
    source.protocol === "https:" ||
    (allowLocalHttpForTests && source.protocol === "http:" && isLoopback(source.hostname));
  if (!allowedProtocol || source.username || source.password || source.search || source.hash)
    throw new UpdateManifestError("source", "Update source must use an authorized HTTPS URL");
  if (!source.pathname.endsWith("/")) source.pathname += "/";
  return source;
}

function isLoopback(hostname: string): boolean {
  return hostname === "localhost" || hostname === "127.0.0.1" || hostname === "[::1]";
}

function isValidSemverVersion(value: string): boolean {
  try {
    return semver.valid(value) !== null;
  } catch {
    return false;
  }
}

export interface FetchSignedManifestOptions extends ManifestVerificationOptions {
  readonly fetcher?: typeof fetch;
  readonly signal?: AbortSignal;
  readonly allowLocalHttpForTests?: boolean;
  readonly timeoutMs?: number;
}

export async function fetchSignedUpdateManifest(
  options: FetchSignedManifestOptions,
): Promise<UpdateManifestPayload> {
  const source = parseUpdateSourceUrl(options.sourceUrl, options.allowLocalHttpForTests === true);
  if (!source.pathname.endsWith("/")) source.pathname += "/";
  let url = new URL("update-manifest.json", source);
  const fetcher = options.fetcher ?? fetch;
  const timeoutController = new AbortController();
  let timedOut = false;
  const timeout = setTimeout(() => {
    timedOut = true;
    timeoutController.abort();
  }, options.timeoutMs ?? 15_000);
  const signal = options.signal
    ? AbortSignal.any([options.signal, timeoutController.signal])
    : timeoutController.signal;

  try {
    let response: Response | undefined;
    for (let redirects = 0; redirects <= 3; redirects += 1) {
      response = await fetcher(url, {
        method: "GET",
        redirect: "manual",
        signal,
        headers: { accept: "application/json" },
      });
      if (![301, 302, 303, 307, 308].includes(response.status)) break;
      const location = response.headers.get("location");
      await response.body?.cancel();
      if (!location || redirects === 3)
        throw new UpdateManifestError("source", "Update manifest source redirected too many times");
      const redirected = new URL(location, url);
      const redirectAllowed =
        redirected.origin === source.origin &&
        redirected.pathname.startsWith(source.pathname) &&
        !redirected.search &&
        !redirected.hash &&
        (redirected.protocol === "https:" ||
          (options.allowLocalHttpForTests === true &&
            redirected.protocol === "http:" &&
            isLoopback(redirected.hostname))) &&
        !redirected.username &&
        !redirected.password;
      if (!redirectAllowed)
        throw new UpdateManifestError("source", "Update manifest redirect violates source policy");
      url = redirected;
    }

    if (!response || response.status !== 200 || !response.body)
      throw new UpdateManifestError("network", "Update manifest could not be fetched");
    const contentLength = response.headers.get("content-length");
    if (contentLength !== null) {
      const declaredLength = Number(contentLength);
      if (!Number.isSafeInteger(declaredLength) || declaredLength > MAX_UPDATE_MANIFEST_BYTES)
        throw new UpdateManifestError("too-large", "Update manifest exceeds the size limit");
    }

    const chunks: Buffer[] = [];
    let totalBytes = 0;
    const reader = response.body.getReader();
    while (true) {
      if (signal.aborted) {
        await reader.cancel().catch(() => undefined);
        throw new UpdateManifestError(
          "network",
          timedOut ? "Update manifest request timed out" : "Update manifest request was cancelled",
        );
      }
      const result = await reader.read();
      if (result.done) break;
      totalBytes += result.value.byteLength;
      if (totalBytes > MAX_UPDATE_MANIFEST_BYTES) {
        await reader.cancel().catch(() => undefined);
        throw new UpdateManifestError("too-large", "Update manifest exceeds the size limit");
      }
      chunks.push(Buffer.from(result.value));
    }
    return verifySignedUpdateManifest(Buffer.concat(chunks), options);
  } catch (error) {
    if (error instanceof UpdateManifestError) throw error;
    if (signal.aborted)
      throw new UpdateManifestError(
        "network",
        timedOut ? "Update manifest request timed out" : "Update manifest request was cancelled",
      );
    throw new UpdateManifestError("network", "Could not connect to the authorized update source");
  } finally {
    clearTimeout(timeout);
  }
}
