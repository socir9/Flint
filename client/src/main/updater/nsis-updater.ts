import {
  CancellationToken,
  NsisUpdater,
  type ProgressInfo,
  type UpdateInfo,
} from "electron-updater";
import type { App } from "electron";
import { lstat, readFile } from "node:fs/promises";
import path from "node:path";
import yaml from "js-yaml";

const trustedPublisher = "OrbitChat";
const trustedUpdaterCacheDirectory = "updates";

type AuthenticodeVerifier = (publisherNames: string[], filePath: string) => Promise<string | null>;

export class NsisUpdateConfigurationError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "NsisUpdateConfigurationError";
  }
}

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

export class ElectronNsisUpdateBackend implements NsisUpdateBackend {
  private readonly updater: NsisUpdater;
  private cancellationToken: CancellationToken | null = null;
  private readonly updateConfigPath: string;
  private readonly verifyAuthenticode: AuthenticodeVerifier;

  constructor(
    app: App,
    sourceUrl: string,
    userDataPath: string,
    resourcesPath: string,
    verifyAuthenticode?: AuthenticodeVerifier,
  ) {
    this.updateConfigPath = path.join(resourcesPath, "app-update.yml");
    const appAdapter: NonNullable<ConstructorParameters<typeof NsisUpdater>[1]> = {
      version: app.getVersion(),
      name: app.getName(),
      isPackaged: app.isPackaged,
      appUpdateConfigPath: this.updateConfigPath,
      userDataPath,
      baseCachePath: userDataPath,
      whenReady: () => app.whenReady(),
      relaunch: () => app.relaunch(),
      quit: () => app.quit(),
      onQuit: (handler) => app.once("quit", (_event, exitCode) => handler(exitCode)),
    };
    const options: NonNullable<ConstructorParameters<typeof NsisUpdater>[0]> = {
      provider: "generic",
      url: sourceUrl,
    };
    this.updater = new NsisUpdater(options, appAdapter);
    this.verifyAuthenticode =
      verifyAuthenticode ?? this.updater.verifyUpdateCodeSignature.bind(this.updater);
    const updaterInternals = this.updater as unknown as {
      verifySignature: (filePath: string) => Promise<string | null>;
    };
    updaterInternals.verifySignature = async (filePath) => {
      try {
        await this.assertTrustedUpdateConfiguration();
      } catch (error) {
        return error instanceof Error ? error.message : "NSIS publisher configuration is invalid";
      }
      return this.verifyAuthenticode([trustedPublisher], filePath);
    };
    this.updater.autoDownload = false;
    this.updater.autoInstallOnAppQuit = false;
    this.updater.autoRunAppAfterInstall = false;
    this.updater.allowDowngrade = false;
    this.updater.disableWebInstaller = true;
    this.updater.disableDifferentialDownload = true;
    this.updater.logger = null;
    this.updater.requestHeaders = null;
  }

  async checkForUpdate(): Promise<NsisUpdateCheck | null> {
    await this.assertTrustedUpdateConfiguration();
    const result = await this.updater.checkForUpdates();
    if (!result) return null;
    return { isUpdateAvailable: result.isUpdateAvailable, updateInfo: result.updateInfo };
  }

  async downloadUpdate(
    signal: AbortSignal,
    onProgress: (progress: ProgressInfo) => void,
  ): Promise<string> {
    await this.assertTrustedUpdateConfiguration();
    if (this.cancellationToken) throw new Error("An NSIS update download is already active");
    const cancellationToken = new CancellationToken();
    this.cancellationToken = cancellationToken;
    const cancel = () => cancellationToken.cancel();
    const progress = (value: ProgressInfo) => onProgress(value);
    if (signal.aborted) cancellationToken.cancel();
    else signal.addEventListener("abort", cancel, { once: true });
    this.updater.on("download-progress", progress);
    try {
      const paths = await this.updater.downloadUpdate(cancellationToken);
      const installer = paths.find((filePath) => path.extname(filePath).toLowerCase() === ".exe");
      if (!installer) throw new Error("Updater did not produce a full NSIS installer");
      return installer;
    } finally {
      signal.removeEventListener("abort", cancel);
      this.updater.removeListener("download-progress", progress);
      cancellationToken.dispose();
      if (this.cancellationToken === cancellationToken) this.cancellationToken = null;
    }
  }

  cancelDownload(): void {
    this.cancellationToken?.cancel();
  }

  quitAndInstall(): void {
    this.updater.quitAndInstall(false, false);
  }

  private async assertTrustedUpdateConfiguration(): Promise<void> {
    let details;
    let configuration: unknown;
    try {
      details = await lstat(this.updateConfigPath);
      if (!details.isFile() || details.isSymbolicLink())
        throw new NsisUpdateConfigurationError(
          "NSIS publisher configuration is not a regular file",
        );
      configuration = yaml.load(await readFile(this.updateConfigPath, "utf8"));
    } catch (error) {
      if (error instanceof NsisUpdateConfigurationError) throw error;
      throw new NsisUpdateConfigurationError("NSIS publisher configuration is missing or invalid");
    }

    const settings = configuration as Record<string, unknown>;
    if (
      configuration === null ||
      typeof configuration !== "object" ||
      Array.isArray(configuration) ||
      settings.publisherName !== trustedPublisher ||
      settings.updaterCacheDirName !== trustedUpdaterCacheDirectory
    )
      throw new NsisUpdateConfigurationError(
        "NSIS publisher or updater cache configuration is missing or invalid",
      );
  }
}
