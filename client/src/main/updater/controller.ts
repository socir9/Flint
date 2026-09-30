import type { ProgressInfo, UpdateInfo } from "electron-updater";
import path from "node:path";
import { clearInterval, clearTimeout, setInterval, setTimeout } from "node:timers";

import {
  updateStateSchema,
  type UpdateDistribution,
  type UpdateErrorCode,
  type UpdateState,
} from "../../shared/update.js";
import {
  compareUpdateVersions,
  fetchSignedUpdateManifest,
  type ManifestVerificationOptions,
  type UpdateArtifact,
  type UpdateManifestPayload,
  UpdateManifestError,
} from "./manifest.js";
import {
  cleanupStaleUpdateStaging,
  downloadVerifiedArtifact,
  UpdateDownloadError,
  verifyStagedArtifact,
} from "./download.js";
import { NsisUpdateConfigurationError } from "./nsis-updater.js";
import { FileVersionFloorStore, UpdateRollbackError } from "./version-floor.js";

export interface NsisUpdateCheck {
  readonly isUpdateAvailable: boolean;
  readonly updateInfo: UpdateInfo;
}

export interface NsisUpdateBackend {
  checkForUpdate(): Promise<NsisUpdateCheck | null>;
  downloadUpdate(
    signal: AbortSignal,
    onProgress: (progress: ProgressInfo) => void,
  ): Promise<string>;
  cancelDownload(): void;
  quitAndInstall(): void;
}

export interface UpdateControllerOptions extends Omit<
  ManifestVerificationOptions,
  "sourceUrl" | "trustedKeys" | "now"
> {
  readonly sourceUrl: string | null;
  readonly trustedKeys: Readonly<Record<string, string>>;
  readonly currentVersion: string;
  readonly distribution: UpdateDistribution | "development" | "unsupported";
  readonly userDataPath: string;
  readonly nsisUpdater?: NsisUpdateBackend;
  readonly fetcher?: typeof fetch;
  readonly now?: () => Date;
  readonly scheduler?: UpdateScheduler;
  readonly showVerifiedPackage: (filePath: string) => Promise<void>;
  readonly beginUpdateRestart: () => void;
  readonly autoCheckDelayMs?: number;
  readonly autoCheckIntervalMs?: number;
}

export interface UpdateScheduler {
  setTimeout(callback: () => void, delayMs: number): NodeJS.Timeout;
  clearTimeout(handle: NodeJS.Timeout): void;
  setInterval(callback: () => void, delayMs: number): NodeJS.Timeout;
  clearInterval(handle: NodeJS.Timeout): void;
}

interface SelectedUpdate {
  readonly manifest: UpdateManifestPayload;
  readonly artifact: UpdateArtifact;
}

interface StagedUpdate {
  readonly artifact: UpdateArtifact;
  readonly filePath: string;
  readonly size: number;
}

const defaultAutoCheckDelayMs = 5_000;
const defaultAutoCheckIntervalMs = 6 * 60 * 60 * 1000;

export class UpdateController {
  private state: UpdateState;
  private selectedUpdate: SelectedUpdate | null = null;
  private stagedUpdate: StagedUpdate | null = null;
  private downloadAbortController: AbortController | null = null;
  private checkPromise: Promise<UpdateState> | null = null;
  private automaticCheckTimer: NodeJS.Timeout | null = null;
  private automaticCheckInterval: NodeJS.Timeout | null = null;
  private readonly listeners = new Set<(state: UpdateState) => void>();
  private readonly versionFloor: FileVersionFloorStore;
  private readonly scheduler: UpdateScheduler;

  constructor(private readonly options: UpdateControllerOptions) {
    this.versionFloor = new FileVersionFloorStore(options.userDataPath);
    this.scheduler = options.scheduler ?? { setTimeout, clearTimeout, setInterval, clearInterval };
    this.state = updateStateSchema.parse({
      status: "idle",
      currentVersion: options.currentVersion,
      distribution: options.distribution,
      lastCheckedAt: null,
    });
  }

  getState(): UpdateState {
    return this.state;
  }

  subscribe(listener: (state: UpdateState) => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  startAutomaticChecks(): () => void {
    if (
      !this.options.sourceUrl ||
      this.options.distribution === "development" ||
      this.options.distribution === "unsupported"
    )
      return () => undefined;
    this.automaticCheckTimer = this.scheduler.setTimeout(() => {
      this.automaticCheckTimer = null;
      void this.checkForUpdates();
      this.automaticCheckInterval = this.scheduler.setInterval(
        () => void this.checkForUpdates(),
        this.options.autoCheckIntervalMs ?? defaultAutoCheckIntervalMs,
      );
      this.automaticCheckInterval.unref?.();
    }, this.options.autoCheckDelayMs ?? defaultAutoCheckDelayMs);
    this.automaticCheckTimer.unref?.();
    return () => this.stopAutomaticChecks();
  }

  stopAutomaticChecks(): void {
    if (this.automaticCheckTimer) this.scheduler.clearTimeout(this.automaticCheckTimer);
    if (this.automaticCheckInterval) this.scheduler.clearInterval(this.automaticCheckInterval);
    this.automaticCheckTimer = null;
    this.automaticCheckInterval = null;
  }

  checkForUpdates(): Promise<UpdateState> {
    if (this.checkPromise) return this.checkPromise;
    this.checkPromise = this.checkForUpdatesInternal().finally(() => {
      this.checkPromise = null;
    });
    return this.checkPromise;
  }

  async downloadUpdate(): Promise<UpdateState> {
    if (this.state.status !== "available" || !this.selectedUpdate) return this.state;
    if (this.downloadAbortController) return this.state;

    const selected = this.selectedUpdate;
    const abortController = new AbortController();
    this.downloadAbortController = abortController;
    this.publish({
      status: "downloading",
      currentVersion: this.options.currentVersion,
      availableVersion: selected.manifest.releaseVersion,
      distribution: this.options.distribution,
      lastCheckedAt: this.state.lastCheckedAt,
      downloadedBytes: 0,
      totalBytes: selected.artifact.size,
      progressPercent: 0,
    });

    try {
      let staged: StagedUpdate;
      if (this.options.distribution === "windows-nsis") {
        const updater = this.options.nsisUpdater;
        if (!updater) throw new Error("NSIS updater is unavailable");
        const filePath = await updater.downloadUpdate(abortController.signal, (progress) => {
          const downloadedBytes = Math.max(0, Math.floor(progress.transferred));
          const totalBytes = selected.artifact.size;
          this.publish({
            status: "downloading",
            currentVersion: this.options.currentVersion,
            availableVersion: selected.manifest.releaseVersion,
            distribution: this.options.distribution,
            lastCheckedAt: this.state.lastCheckedAt,
            downloadedBytes: Math.min(downloadedBytes, totalBytes),
            totalBytes,
            progressPercent: Math.max(
              0,
              Math.min(100, Math.floor((downloadedBytes / totalBytes) * 100)),
            ),
          });
        });
        assertInsideUpdateStaging(this.options.userDataPath, filePath);
        await verifyStagedArtifact(filePath, selected.artifact);
        staged = { artifact: selected.artifact, filePath, size: selected.artifact.size };
      } else {
        const downloaded = await downloadVerifiedArtifact({
          sourceUrl: this.options.sourceUrl!,
          userDataPath: this.options.userDataPath,
          artifact: selected.artifact,
          releaseVersion: selected.manifest.releaseVersion,
          distribution: selected.artifact.distribution,
          ...(this.options.fetcher ? { fetcher: this.options.fetcher } : {}),
          ...(this.options.allowLocalHttpForTests !== undefined
            ? { allowLocalHttpForTests: this.options.allowLocalHttpForTests }
            : {}),
          onProgress: (progress) => {
            this.publish({
              status: "downloading",
              currentVersion: this.options.currentVersion,
              availableVersion: selected.manifest.releaseVersion,
              distribution: this.options.distribution,
              lastCheckedAt: this.state.lastCheckedAt,
              downloadedBytes: progress.downloadedBytes,
              totalBytes: progress.totalBytes,
              progressPercent: Math.max(
                0,
                Math.min(100, Math.floor((progress.downloadedBytes / progress.totalBytes) * 100)),
              ),
            });
          },
          signal: abortController.signal,
        });
        staged = { artifact: selected.artifact, ...downloaded };
      }

      this.stagedUpdate = staged;
      this.publish({
        status: "downloaded",
        currentVersion: this.options.currentVersion,
        availableVersion: selected.manifest.releaseVersion,
        distribution: this.options.distribution,
        lastCheckedAt: this.state.lastCheckedAt,
        size: staged.size,
      });
      return this.publishReadyToApply(selected.manifest.releaseVersion, staged.size);
    } catch (error) {
      if (abortController.signal.aborted) {
        this.publishAvailable(selected.manifest.releaseVersion);
      } else {
        this.publishFailure(
          this.downloadErrorCode(error),
          "The update could not be downloaded and verified. Your current installation is unchanged.",
          true,
        );
      }
      return this.state;
    } finally {
      this.downloadAbortController = null;
    }
  }

  async applyUpdate(): Promise<UpdateState> {
    if (this.state.status !== "ready-to-apply" || !this.selectedUpdate || !this.stagedUpdate)
      return this.state;
    const staged = this.stagedUpdate;
    try {
      await verifyStagedArtifact(staged.filePath, staged.artifact);
      if (this.options.distribution === "windows-nsis") {
        if (!this.options.nsisUpdater) throw new Error("NSIS updater is unavailable");
        this.publish({
          status: "applying",
          currentVersion: this.options.currentVersion,
          availableVersion: this.selectedUpdate.manifest.releaseVersion,
          distribution: this.options.distribution,
          lastCheckedAt: this.state.lastCheckedAt,
        });
        this.options.beginUpdateRestart();
        this.options.nsisUpdater.quitAndInstall();
        return this.state;
      }

      await this.options.showVerifiedPackage(staged.filePath);
      return this.state;
    } catch {
      return this.publishFailure(
        "apply",
        "The verified update could not be handed off. Your current installation remains available.",
        true,
      );
    }
  }

  async cancelUpdate(): Promise<void> {
    if (!this.downloadAbortController) return;
    this.downloadAbortController.abort();
    this.options.nsisUpdater?.cancelDownload();
  }

  async cleanupStaleStaging(): Promise<void> {
    if (this.options.distribution === "windows-nsis") return;
    await cleanupStaleUpdateStaging(this.options.userDataPath);
    this.stagedUpdate = null;
  }

  private async checkForUpdatesInternal(): Promise<UpdateState> {
    if (this.state.status === "downloading" || this.state.status === "applying") return this.state;
    const lastCheckedAt = (this.options.now?.() ?? new Date()).toISOString();
    if (!this.options.sourceUrl || Object.keys(this.options.trustedKeys).length === 0)
      return this.publishFailure(
        "source-unavailable",
        "Update checks are not configured for this installation.",
        false,
        lastCheckedAt,
      );
    if (this.options.distribution === "development" || this.options.distribution === "unsupported")
      return this.publishFailure(
        "unsupported-distribution",
        "Updates are unavailable for this installation type.",
        false,
        lastCheckedAt,
      );

    this.publish({
      status: "checking",
      currentVersion: this.options.currentVersion,
      distribution: this.options.distribution,
      lastCheckedAt: this.state.lastCheckedAt,
    });
    try {
      await this.versionFloor.raise(this.options.currentVersion);
      const sourceUrl = this.options.sourceUrl;
      if (!sourceUrl) throw new UpdateManifestError("source", "Update source is not configured");
      const trustedKeys = Object.fromEntries(
        Object.entries(this.options.trustedKeys).map(([keyId, publicKey]) => [
          keyId,
          { publicKey },
        ]),
      );
      const manifest = await fetchSignedUpdateManifest({
        sourceUrl,
        trustedKeys,
        now: this.options.now?.() ?? new Date(),
        ...(this.options.fetcher ? { fetcher: this.options.fetcher } : {}),
        ...(this.options.allowLocalHttpForTests !== undefined
          ? { allowLocalHttpForTests: this.options.allowLocalHttpForTests }
          : {}),
      });
      await this.versionFloor.assertNotOlder(manifest.releaseVersion);
      await this.versionFloor.raise(manifest.releaseVersion);
      const comparison = compareUpdateVersions(this.options.currentVersion, manifest);
      if (comparison === "incompatible")
        return this.publishFailure(
          "incompatible",
          "This installation is older than the update source supports.",
          false,
          lastCheckedAt,
        );
      if (comparison === "up-to-date") {
        this.selectedUpdate = null;
        this.stagedUpdate = null;
        return this.publish({
          status: "up-to-date",
          currentVersion: this.options.currentVersion,
          distribution: this.options.distribution,
          lastCheckedAt,
        });
      }

      const artifact = manifest.artifacts[this.options.distribution];
      if (this.options.distribution === "windows-nsis")
        await this.assertNsisFeedMatchesManifest(manifest, artifact, sourceUrl);
      this.selectedUpdate = { manifest, artifact };
      this.stagedUpdate = null;
      return this.publish({
        status: "available",
        currentVersion: this.options.currentVersion,
        availableVersion: manifest.releaseVersion,
        distribution: this.options.distribution,
        lastCheckedAt,
      });
    } catch (error) {
      const code = this.checkErrorCode(error);
      const message =
        code === "signature-invalid"
          ? "The update release signature could not be trusted."
          : code === "rollback"
            ? "The update source returned an older signed release."
            : code === "network"
              ? "Could not reach the authorized update source."
              : "Update metadata could not be verified.";
      return this.publishFailure(code, message, code === "network", lastCheckedAt);
    }
  }

  private async assertNsisFeedMatchesManifest(
    manifest: UpdateManifestPayload,
    artifact: UpdateArtifact,
    sourceUrl: string,
  ): Promise<void> {
    const updater = this.options.nsisUpdater;
    if (!updater) throw new UpdateManifestError("source", "NSIS updater is unavailable");
    const result = await updater.checkForUpdate();
    if (!result?.isUpdateAvailable || result.updateInfo.version !== manifest.releaseVersion)
      throw new UpdateManifestError(
        "invalid-schema",
        "NSIS update metadata does not match the signed release",
      );
    if (
      "isAdminRightsRequired" in result.updateInfo &&
      result.updateInfo.isAdminRightsRequired === true
    )
      throw new UpdateManifestError(
        "invalid-schema",
        "NSIS update metadata cannot request administrative rights",
      );

    const matches = result.updateInfo.files.filter((file) => {
      let url: URL;
      try {
        url = new URL(file.url, sourceUrl);
      } catch {
        return false;
      }
      return (
        url.href === artifact.url && file.size === artifact.size && file.sha512 === artifact.sha512
      );
    });
    if (matches.length !== 1)
      throw new UpdateManifestError(
        "invalid-schema",
        "NSIS package metadata does not match the signed artifact",
      );
  }

  private publishReadyToApply(version: string, size: number): UpdateState {
    const isWindows = this.options.distribution === "windows-nsis";
    const instruction = isWindows
      ? "OrbitChat will close and install the verified update, then restart."
      : this.options.distribution === "linux-appimage"
        ? "The verified AppImage is ready. Open its folder and replace or launch it manually; the current image is unchanged."
        : this.options.distribution === "linux-deb"
          ? "The verified deb is ready. Install it with your system package manager; OrbitChat will not request administrator access."
          : "The verified pacman package is ready. Update it with pacman; OrbitChat will not request privilege escalation.";
    return this.publish({
      status: "ready-to-apply",
      currentVersion: this.options.currentVersion,
      availableVersion: version,
      distribution: this.options.distribution,
      lastCheckedAt: this.state.lastCheckedAt,
      size,
      applyAction: isWindows ? "restart-and-install" : "show-verified-package",
      instruction,
    });
  }

  private publishAvailable(version: string): UpdateState {
    return this.publish({
      status: "available",
      currentVersion: this.options.currentVersion,
      availableVersion: version,
      distribution: this.options.distribution,
      lastCheckedAt: this.state.lastCheckedAt,
    });
  }

  private publishFailure(
    errorCode: UpdateErrorCode,
    message: string,
    retryable: boolean,
    lastCheckedAt = this.state.lastCheckedAt,
  ): UpdateState {
    return this.publish({
      status: "failed",
      currentVersion: this.options.currentVersion,
      distribution: this.options.distribution,
      lastCheckedAt,
      errorCode,
      message,
      retryable,
    });
  }

  private publish(state: UpdateState): UpdateState {
    this.state = updateStateSchema.parse(state);
    for (const listener of this.listeners) listener(this.state);
    return this.state;
  }

  private checkErrorCode(error: unknown): UpdateErrorCode {
    if (error instanceof UpdateRollbackError) return "rollback";
    if (error instanceof NsisUpdateConfigurationError) return "manifest-invalid";
    if (!(error instanceof UpdateManifestError)) return "network";
    if (error.code === "invalid-signature" || error.code === "unknown-key")
      return "signature-invalid";
    if (error.code === "network") return "network";
    return "manifest-invalid";
  }

  private downloadErrorCode(error: unknown): UpdateErrorCode {
    if (error instanceof NsisUpdateConfigurationError) return "signature-invalid";
    if (!(error instanceof UpdateDownloadError)) return "download";
    if (error.code === "hash-mismatch" || error.code === "size-mismatch") return "integrity";
    if (error.code === "network" || error.code === "timeout") return "network";
    return "download";
  }
}

function assertInsideUpdateStaging(userDataPath: string, filePath: string): void {
  const userData = path.resolve(userDataPath);
  const updatesRoot = path.join(userData, "updates");
  const relative = path.relative(updatesRoot, path.resolve(filePath));
  if (path.isAbsolute(relative) || relative === ".." || relative.startsWith(`..${path.sep}`))
    throw new UpdateDownloadError(
      "staging",
      "NSIS update file is outside the application update cache",
    );
}
