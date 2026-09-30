import { existsSync, lstatSync, readFileSync, readdirSync, realpathSync } from "node:fs";
import path from "node:path";

import type { UpdateDistribution } from "./manifest.js";

export type DetectedUpdateDistribution = UpdateDistribution | "development" | "unsupported";

export interface DistributionProbe {
  readonly isPackaged: boolean;
  readonly platform: NodeJS.Platform;
  readonly architecture: string;
  readonly executablePath: string;
  readonly environment: Readonly<NodeJS.ProcessEnv>;
}

export interface DistributionFileSystem {
  exists(filePath: string): boolean;
  isRegularFile(filePath: string): boolean;
  isDirectory(filePath: string): boolean;
  readDirectory(directoryPath: string): string[];
  readText(filePath: string): string;
  realPath(filePath: string): string;
}

const nodeFileSystem: DistributionFileSystem = {
  exists: existsSync,
  isRegularFile: (filePath) => {
    const details = lstatSync(filePath);
    return details.isFile() && !details.isSymbolicLink();
  },
  isDirectory: (directoryPath) => {
    const details = lstatSync(directoryPath);
    return details.isDirectory() && !details.isSymbolicLink();
  },
  readDirectory: readdirSync,
  readText: (filePath) => readFileSync(filePath, "utf8"),
  realPath: realpathSync.native,
};

export function detectUpdateDistribution(
  probe: DistributionProbe,
  fileSystem: DistributionFileSystem = nodeFileSystem,
): DetectedUpdateDistribution {
  if (!probe.isPackaged) return "development";
  if (probe.architecture !== "x64") return "unsupported";

  if (probe.platform === "win32")
    return hasNsisUninstaller(probe.executablePath, fileSystem) ? "windows-nsis" : "unsupported";
  if (probe.platform !== "linux") return "unsupported";

  const detected: UpdateDistribution[] = [];
  if (isAppImageRuntime(probe, fileSystem)) detected.push("linux-appimage");
  if (isDebInstallation(fileSystem)) detected.push("linux-deb");
  if (isPacmanInstallation(fileSystem)) detected.push("linux-pacman");
  return detected.length === 1 ? detected[0]! : "unsupported";
}

function hasNsisUninstaller(executablePath: string, fileSystem: DistributionFileSystem): boolean {
  const windowsPath = path.win32;
  try {
    const installDirectory = windowsPath.dirname(fileSystem.realPath(executablePath));
    return fileSystem.readDirectory(installDirectory).some((name) => {
      if (!/^uninstall.*\.exe$/iu.test(name)) return false;
      const candidate = windowsPath.join(installDirectory, name);
      return fileSystem.isRegularFile(candidate) && fileSystem.realPath(candidate) === candidate;
    });
  } catch {
    return false;
  }
}

function isAppImageRuntime(probe: DistributionProbe, fileSystem: DistributionFileSystem): boolean {
  const linuxPath = path.posix;
  const appImagePath = probe.environment.APPIMAGE;
  const appDirectory = probe.environment.APPDIR;
  if (
    !appImagePath ||
    !appDirectory ||
    !linuxPath.isAbsolute(appImagePath) ||
    !linuxPath.isAbsolute(appDirectory)
  )
    return false;

  try {
    const canonicalImage = fileSystem.realPath(appImagePath);
    const canonicalAppDirectory = fileSystem.realPath(appDirectory);
    const canonicalExecutable = fileSystem.realPath(probe.executablePath);
    return (
      linuxPath.basename(canonicalImage).endsWith(".AppImage") &&
      fileSystem.isRegularFile(canonicalImage) &&
      fileSystem.isDirectory(canonicalAppDirectory) &&
      fileSystem.exists(linuxPath.join(canonicalAppDirectory, "AppRun")) &&
      containsPath(linuxPath, canonicalAppDirectory, canonicalExecutable)
    );
  } catch {
    return false;
  }
}

function isDebInstallation(fileSystem: DistributionFileSystem): boolean {
  const packageFiles = "/var/lib/dpkg/info/orbitchat-client.list";
  try {
    return (
      fileSystem.isRegularFile(packageFiles) &&
      fileSystem.readText(packageFiles).split(/\r?\n/u).includes("/opt/OrbitChat/orbitchat")
    );
  } catch {
    return false;
  }
}

function isPacmanInstallation(fileSystem: DistributionFileSystem): boolean {
  const linuxPath = path.posix;
  const database = "/var/lib/pacman/local";
  try {
    if (!fileSystem.isDirectory(database)) return false;
    return fileSystem.readDirectory(database).some((entry) => {
      if (!/^orbitchat-[^/]+$/u.test(entry)) return false;
      const packageDirectory = linuxPath.join(database, entry);
      const descriptionPath = linuxPath.join(packageDirectory, "desc");
      const filesPath = linuxPath.join(packageDirectory, "files");
      if (!fileSystem.isRegularFile(descriptionPath) || !fileSystem.isRegularFile(filesPath))
        return false;
      const description = fileSystem.readText(descriptionPath);
      const files = fileSystem.readText(filesPath);
      return (
        /^%NAME%\norbitchat\n/mu.test(description) && /^opt\/OrbitChat\/orbitchat$/mu.test(files)
      );
    });
  } catch {
    return false;
  }
}

function containsPath(pathApi: typeof path.posix, parent: string, child: string): boolean {
  const relative = pathApi.relative(parent, child);
  return (
    relative === "" ||
    (!pathApi.isAbsolute(relative) && relative !== ".." && !relative.startsWith(`..${pathApi.sep}`))
  );
}
