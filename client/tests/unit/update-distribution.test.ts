import path from "node:path";
import { describe, expect, it } from "vitest";

import {
  detectUpdateDistribution,
  type DistributionFileSystem,
  type DistributionProbe,
} from "../../src/main/updater/distribution";

function fixture(probe: Partial<DistributionProbe> = {}) {
  const files = new Map<string, string>();
  const directories = new Set<string>();
  const links = new Map<string, string>();
  const fileSystem: DistributionFileSystem = {
    exists: (filePath) => files.has(filePath) || directories.has(filePath),
    isRegularFile: (filePath) => files.has(filePath) && !links.has(filePath),
    isDirectory: (directoryPath) => directories.has(directoryPath) && !links.has(directoryPath),
    readDirectory: (directoryPath) => {
      const prefix = directoryPath.replaceAll("\\", "/").replace(/\/$/u, "") + "/";
      return [...directories, ...files.keys()]
        .filter((candidate) => candidate.replaceAll("\\", "/").startsWith(prefix))
        .map((candidate) => candidate.replaceAll("\\", "/").slice(prefix.length).split("/")[0]!)
        .filter((name, index, names) => names.indexOf(name) === index);
    },
    readText: (filePath) => {
      const value = files.get(filePath);
      if (value === undefined) throw new Error("Missing fixture file");
      return value;
    },
    realPath: (filePath) => links.get(filePath) ?? filePath,
  };
  const base: DistributionProbe = {
    isPackaged: true,
    platform: "linux",
    architecture: "x64",
    executablePath: "/opt/OrbitChat/orbitchat",
    environment: {},
  };
  return {
    fileSystem,
    files,
    directories,
    links,
    probe: { ...base, ...probe },
  };
}

describe("update distribution detection", () => {
  it("distinguishes development and unsupported platforms/architectures", () => {
    expect(
      detectUpdateDistribution(fixture({ isPackaged: false }).probe, fixture().fileSystem),
    ).toBe("development");
    const mac = fixture({ platform: "darwin" });
    expect(detectUpdateDistribution(mac.probe, mac.fileSystem)).toBe("unsupported");
    const arm = fixture({ architecture: "arm64" });
    expect(detectUpdateDistribution(arm.probe, arm.fileSystem)).toBe("unsupported");
  });

  it("detects NSIS only when the packaged executable has its uninstaller", () => {
    const installRoot = "C:\\Users\\test\\AppData\\Local\\Programs\\OrbitChat";
    const probe = fixture({
      platform: "win32",
      executablePath: path.win32.join(installRoot, "OrbitChat.exe"),
    });
    probe.files.set(path.win32.join(installRoot, "Uninstall OrbitChat.exe"), "installer");
    probe.links.set(probe.probe.executablePath, probe.probe.executablePath);
    probe.links.delete(probe.probe.executablePath);
    expect(detectUpdateDistribution(probe.probe, probe.fileSystem)).toBe("windows-nsis");
    probe.files.clear();
    expect(detectUpdateDistribution(probe.probe, probe.fileSystem)).toBe("unsupported");
  });

  it("detects AppImage only when runtime variables identify the mounted running image", () => {
    const probe = fixture({
      environment: {
        APPIMAGE: "/home/test/OrbitChat.AppImage",
        APPDIR: "/tmp/.mount_orbit",
      },
      executablePath: "/tmp/.mount_orbit/usr/bin/orbitchat",
    });
    probe.files.set("/home/test/OrbitChat.AppImage", "image");
    probe.directories.add("/tmp/.mount_orbit");
    probe.files.set("/tmp/.mount_orbit/AppRun", "launcher");
    expect(detectUpdateDistribution(probe.probe, probe.fileSystem)).toBe("linux-appimage");
    expect(
      detectUpdateDistribution(
        { ...probe.probe, environment: { APPIMAGE: "/home/test/OrbitChat.AppImage" } },
        probe.fileSystem,
      ),
    ).toBe("unsupported");
  });

  it("detects deb from dpkg ownership metadata rather than process.platform alone", () => {
    const probe = fixture();
    probe.files.set(
      "/var/lib/dpkg/info/orbitchat-client.list",
      "/usr/share/applications/OrbitChat.desktop\n/opt/OrbitChat/orbitchat\n",
    );
    expect(detectUpdateDistribution(probe.probe, probe.fileSystem)).toBe("linux-deb");
  });

  it("detects pacman from the local package database and installed file list", () => {
    const probe = fixture();
    const packageDirectory = "/var/lib/pacman/local/orbitchat-0.1.0_rc.0-1";
    probe.directories.add("/var/lib/pacman/local");
    probe.directories.add(packageDirectory);
    probe.files.set(
      path.posix.join(packageDirectory, "desc"),
      "%NAME%\norbitchat\n\n%VERSION%\n0.1.0_rc.0-1\n",
    );
    probe.files.set(
      path.posix.join(packageDirectory, "files"),
      "%FILES%\nopt/OrbitChat/orbitchat\nusr/bin/orbitchat\n",
    );
    expect(detectUpdateDistribution(probe.probe, probe.fileSystem)).toBe("linux-pacman");
  });

  it("fails closed when multiple package-manager signals conflict", () => {
    const probe = fixture();
    probe.files.set("/var/lib/dpkg/info/orbitchat-client.list", "/opt/OrbitChat/orbitchat\n");
    const packageDirectory = "/var/lib/pacman/local/orbitchat-0.1.0-1";
    probe.directories.add("/var/lib/pacman/local");
    probe.directories.add(packageDirectory);
    probe.files.set(path.posix.join(packageDirectory, "desc"), "%NAME%\norbitchat\n");
    probe.files.set(path.posix.join(packageDirectory, "files"), "opt/OrbitChat/orbitchat\n");
    expect(detectUpdateDistribution(probe.probe, probe.fileSystem)).toBe("unsupported");
  });
});
