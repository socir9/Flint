import { createHash, randomUUID, timingSafeEqual } from "node:crypto";
import { constants } from "node:fs";
import { lstat, mkdir, mkdtemp, open, readdir, realpath, rename, rm } from "node:fs/promises";
import path from "node:path";
import { Readable } from "node:stream";

import type { UpdateArtifact, UpdateDistribution } from "./manifest.js";
import { parseUpdateSourceUrl } from "./manifest.js";

export interface UpdateDownloadProgress {
  readonly downloadedBytes: number;
  readonly totalBytes: number;
}

export interface DownloadVerifiedArtifactOptions {
  readonly sourceUrl: string;
  readonly userDataPath: string;
  readonly artifact: UpdateArtifact;
  readonly releaseVersion: string;
  readonly distribution: UpdateDistribution;
  readonly signal?: AbortSignal;
  readonly fetcher?: typeof fetch;
  readonly allowLocalHttpForTests?: boolean;
  readonly timeoutMs?: number;
  readonly onProgress?: (progress: UpdateDownloadProgress) => void;
}

export interface StagedUpdateArtifact {
  readonly filePath: string;
  readonly size: number;
  readonly sha256: string;
}

export type UpdateDownloadErrorCode =
  | "network"
  | "http-status"
  | "redirect-policy"
  | "timeout"
  | "cancelled"
  | "size-mismatch"
  | "hash-mismatch"
  | "staging"
  | "stream";

export class UpdateDownloadError extends Error {
  constructor(
    readonly code: UpdateDownloadErrorCode,
    message: string,
  ) {
    super(message);
    this.name = "UpdateDownloadError";
  }
}

const maximumRedirects = 3;

export async function downloadVerifiedArtifact(
  options: DownloadVerifiedArtifactOptions,
): Promise<StagedUpdateArtifact> {
  const fetcher = options.fetcher ?? fetch;
  const source = parseUpdateSourceUrl(options.sourceUrl, options.allowLocalHttpForTests === true);
  const artifactUrl = parseArtifactUrl(
    options.artifact.url,
    source,
    options.allowLocalHttpForTests,
  );
  const updatesDirectory = await createUpdatesDirectory(options.userDataPath);
  const stagingDirectory = await mkdtemp(path.join(updatesDirectory, ".orbitchat-update-"));
  const stagingIdentity = await lstat(stagingDirectory);
  let fileHandle;
  let preserveStaging = false;
  const fileName = `${options.distribution}-${options.releaseVersion}-${randomUUID()}${extensionFor(options.distribution)}`;
  const finalPath = path.join(stagingDirectory, fileName);
  const partialPath = `${finalPath}.part`;
  let timedOut = false;
  const timeoutController = new AbortController();
  const timeout = setTimeout(() => {
    timedOut = true;
    timeoutController.abort();
  }, options.timeoutMs ?? 60_000);
  const signal = options.signal
    ? AbortSignal.any([options.signal, timeoutController.signal])
    : timeoutController.signal;
  let downloadedArtifact: StagedUpdateArtifact | undefined;
  let operationError: UpdateDownloadError | undefined;
  let cleanupError: unknown;

  try {
    const response = await requestSameOrigin(
      artifactUrl,
      source,
      fetcher,
      signal,
      options.allowLocalHttpForTests === true,
    );
    if (response.status !== 200 || !response.body)
      throw new UpdateDownloadError(
        "http-status",
        `Update download returned HTTP ${response.status}`,
      );
    const contentLength = response.headers.get("content-length");
    if (contentLength !== null) {
      const declaredLength = Number(contentLength);
      if (!Number.isSafeInteger(declaredLength) || declaredLength !== options.artifact.size)
        throw new UpdateDownloadError(
          "size-mismatch",
          "Update download size did not match the manifest",
        );
    }

    fileHandle = await open(
      partialPath,
      constants.O_CREAT | constants.O_EXCL | constants.O_WRONLY | (constants.O_NOFOLLOW ?? 0),
      0o600,
    );
    const hash = createHash("sha256");
    let downloadedBytes = 0;
    for await (const chunk of Readable.fromWeb(response.body as never)) {
      if (signal.aborted)
        throw new UpdateDownloadError(
          timedOut ? "timeout" : "cancelled",
          timedOut ? "Update download timed out" : "Update download was cancelled",
        );
      const bytes = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk as Uint8Array);
      downloadedBytes += bytes.byteLength;
      if (downloadedBytes > options.artifact.size)
        throw new UpdateDownloadError(
          "size-mismatch",
          "Update download exceeded the manifest size",
        );
      hash.update(bytes);
      await fileHandle.write(bytes);
      options.onProgress?.({
        downloadedBytes,
        totalBytes: options.artifact.size,
      });
    }
    if (signal.aborted)
      throw new UpdateDownloadError(
        timedOut ? "timeout" : "cancelled",
        timedOut ? "Update download timed out" : "Update download was cancelled",
      );
    if (downloadedBytes !== options.artifact.size)
      throw new UpdateDownloadError("size-mismatch", "Update download was truncated");

    const actualHash = hash.digest();
    const expectedHash = Buffer.from(options.artifact.sha256, "hex");
    if (
      actualHash.byteLength !== expectedHash.byteLength ||
      !timingSafeEqual(actualHash, expectedHash)
    )
      throw new UpdateDownloadError(
        "hash-mismatch",
        "Update download SHA-256 did not match the manifest",
      );

    await fileHandle.sync();
    await fileHandle.close();
    fileHandle = undefined;
    await rename(partialPath, finalPath);
    await verifyStagedArtifact(finalPath, options.artifact);
    preserveStaging = true;
    downloadedArtifact = {
      filePath: finalPath,
      size: downloadedBytes,
      sha256: actualHash.toString("hex"),
    };
  } catch (error) {
    if (error instanceof UpdateDownloadError) operationError = error;
    else if (signal.aborted)
      operationError = new UpdateDownloadError(
        timedOut ? "timeout" : "cancelled",
        timedOut ? "Update download timed out" : "Update download was cancelled",
      );
    else if (error instanceof TypeError)
      operationError = new UpdateDownloadError(
        "network",
        "Could not connect to the authorized update source",
      );
    else
      operationError = new UpdateDownloadError(
        "stream",
        "Update download could not be staged safely",
      );
  } finally {
    clearTimeout(timeout);
    await fileHandle?.close().catch(() => undefined);
    if (!preserveStaging) {
      try {
        await removeUnpreservedStagingDirectory(stagingDirectory, stagingIdentity);
      } catch (error) {
        cleanupError = error;
      }
    }
  }
  if (cleanupError instanceof Error) throw cleanupError;
  if (cleanupError !== undefined)
    throw new UpdateDownloadError("staging", "Update staging could not be safely cleaned");
  if (operationError) throw operationError;
  if (!downloadedArtifact)
    throw new UpdateDownloadError("staging", "Update download did not produce a verified artifact");
  return downloadedArtifact;
}

async function removeUnpreservedStagingDirectory(
  stagingDirectory: string,
  stagingIdentity: Awaited<ReturnType<typeof lstat>>,
): Promise<void> {
  let current: Awaited<ReturnType<typeof lstat>>;
  try {
    current = await lstat(stagingDirectory);
  } catch (error) {
    if (hasErrorCode(error, "ENOENT")) return;
    throw error;
  }
  if (
    !current.isDirectory() ||
    current.isSymbolicLink() ||
    current.dev !== stagingIdentity.dev ||
    current.ino !== stagingIdentity.ino ||
    current.birthtimeMs !== stagingIdentity.birthtimeMs
  )
    throw new UpdateDownloadError(
      "staging",
      "Refusing to clean a replaced update staging directory",
    );
  await rm(stagingDirectory, { recursive: true, force: false });
}

function hasErrorCode(error: unknown, code: string): boolean {
  return typeof error === "object" && error !== null && "code" in error && error.code === code;
}

export async function verifyStagedArtifact(
  filePath: string,
  artifact: Pick<UpdateArtifact, "size" | "sha256">,
): Promise<void> {
  const details = await lstat(filePath);
  if (!details.isFile() || details.isSymbolicLink())
    throw new UpdateDownloadError("staging", "Staged update is not a regular file");
  const descriptor = await open(filePath, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0));
  try {
    const opened = await descriptor.stat();
    if (!opened.isFile() || opened.size !== artifact.size || opened.ino !== details.ino)
      throw new UpdateDownloadError(
        "size-mismatch",
        "Staged update file changed before verification",
      );
    const hash = createHash("sha256");
    for await (const chunk of descriptor.createReadStream({ autoClose: false }))
      hash.update(Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk));
    const afterRead = await descriptor.stat();
    if (afterRead.ino !== opened.ino || afterRead.size !== opened.size)
      throw new UpdateDownloadError("staging", "Staged update changed during verification");
    const actualHash = hash.digest();
    const expectedHash = Buffer.from(artifact.sha256, "hex");
    if (
      actualHash.byteLength !== expectedHash.byteLength ||
      !timingSafeEqual(actualHash, expectedHash)
    )
      throw new UpdateDownloadError(
        "hash-mismatch",
        "Staged update SHA-256 did not match the manifest",
      );
  } finally {
    await descriptor.close();
  }
}

export async function cleanupStaleUpdateStaging(userDataPath: string): Promise<void> {
  const userData = path.resolve(userDataPath);
  const updatesDirectory = path.join(userData, "updates");
  try {
    const userDataIdentity = await lstat(userData);
    if (
      !userDataIdentity.isDirectory() ||
      userDataIdentity.isSymbolicLink() ||
      (await realpath(userData)) !== userData
    )
      return;

    const updatesIdentity = await lstat(updatesDirectory);
    if (
      !updatesIdentity.isDirectory() ||
      updatesIdentity.isSymbolicLink() ||
      (await realpath(updatesDirectory)) !== updatesDirectory
    )
      return;

    const entries = await readdir(updatesDirectory, { withFileTypes: true });
    for (const entry of entries) {
      if (
        !entry.name.startsWith(".orbitchat-update-") ||
        !entry.isDirectory() ||
        entry.isSymbolicLink()
      )
        continue;

      const stagingDirectory = path.join(updatesDirectory, entry.name);
      const stagingIdentity = await lstat(stagingDirectory);
      if (
        !stagingIdentity.isDirectory() ||
        stagingIdentity.isSymbolicLink() ||
        (await realpath(stagingDirectory)) !== stagingDirectory
      )
        continue;

      const currentUpdatesIdentity = await lstat(updatesDirectory);
      const currentStagingIdentity = await lstat(stagingDirectory);
      if (
        currentUpdatesIdentity.dev !== updatesIdentity.dev ||
        currentUpdatesIdentity.ino !== updatesIdentity.ino ||
        currentStagingIdentity.dev !== stagingIdentity.dev ||
        currentStagingIdentity.ino !== stagingIdentity.ino ||
        currentStagingIdentity.birthtimeMs !== stagingIdentity.birthtimeMs ||
        (await realpath(updatesDirectory)) !== updatesDirectory ||
        (await realpath(stagingDirectory)) !== stagingDirectory
      )
        continue;

      await rm(stagingDirectory, { recursive: true, force: false });
    }
  } catch (error) {
    if (hasErrorCode(error, "ENOENT")) return;
  }
}

function parseArtifactUrl(value: string, source: URL, allowLocalHttpForTests = false): URL {
  let url: URL;
  try {
    url = new URL(value);
  } catch {
    throw new UpdateDownloadError("redirect-policy", "Update artifact URL is invalid");
  }
  const allowsHttp = allowLocalHttpForTests && isLoopback(url.hostname);
  if (
    url.origin !== source.origin ||
    !url.pathname.startsWith(
      source.pathname.endsWith("/") ? source.pathname : `${source.pathname}/`,
    ) ||
    (url.protocol !== "https:" && !(allowsHttp && url.protocol === "http:")) ||
    url.username ||
    url.password ||
    url.search ||
    url.hash
  )
    throw new UpdateDownloadError(
      "redirect-policy",
      "Update artifact is outside the authorized source",
    );
  return url;
}

async function requestSameOrigin(
  startUrl: URL,
  source: URL,
  fetcher: typeof fetch,
  signal: AbortSignal,
  allowLocalHttpForTests: boolean,
): Promise<Response> {
  let url = startUrl;
  for (let redirects = 0; redirects <= maximumRedirects; redirects += 1) {
    const response = await fetcher(url, {
      method: "GET",
      redirect: "manual",
      signal,
      headers: { accept: "application/octet-stream" },
    });
    if (![301, 302, 303, 307, 308].includes(response.status)) return response;
    const location = response.headers.get("location");
    await response.body?.cancel();
    if (!location || redirects === maximumRedirects)
      throw new UpdateDownloadError("redirect-policy", "Update source redirected too many times");
    url = parseArtifactUrl(new URL(location, url).href, source, allowLocalHttpForTests);
  }
  throw new UpdateDownloadError("redirect-policy", "Update source redirected too many times");
}

async function createUpdatesDirectory(userDataPath: string): Promise<string> {
  const userData = path.resolve(userDataPath);
  const userDataDetails = await lstat(userData);
  if (!userDataDetails.isDirectory() || userDataDetails.isSymbolicLink())
    throw new UpdateDownloadError("staging", "Application data directory is not a safe directory");
  if ((await realpath(userData)) !== userData)
    throw new UpdateDownloadError("staging", "Application data directory is redirected");

  const updates = path.join(userData, "updates");
  await mkdir(updates, { recursive: true, mode: 0o700 });
  const details = await lstat(updates);
  if (!details.isDirectory() || details.isSymbolicLink() || (await realpath(updates)) !== updates)
    throw new UpdateDownloadError("staging", "Update staging directory is redirected");
  return updates;
}

function extensionFor(distribution: UpdateDistribution): string {
  switch (distribution) {
    case "windows-nsis":
      return ".exe";
    case "linux-appimage":
      return ".AppImage";
    case "linux-deb":
      return ".deb";
    case "linux-pacman":
      return ".pkg.tar.zst";
  }
}

function isLoopback(hostname: string): boolean {
  return hostname === "localhost" || hostname === "127.0.0.1" || hostname === "[::1]";
}
