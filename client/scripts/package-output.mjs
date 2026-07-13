import { mkdir, readdir, rm, stat } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import path from "node:path";

const defaultOutputRoot = fileURLToPath(new URL("../../dist/", import.meta.url));

const targets = {
  linux: {
    artifactDirectory: "linux",
    extensions: [".AppImage", ".deb"],
    unpackedDirectory: "linux-unpacked",
    executable: "orbitchat",
  },
  windows: {
    artifactDirectory: "windows",
    extensions: [".exe"],
    unpackedDirectory: "win-unpacked",
    executable: "OrbitChat.exe",
  },
};

function targetConfiguration(target) {
  const configuration = targets[target];
  if (!configuration) {
    throw new Error(`Unsupported package target: ${target}`);
  }
  return configuration;
}

export function packagePaths(target, outputRoot = defaultOutputRoot) {
  const configuration = targetConfiguration(target);
  const artifactDirectory = path.join(outputRoot, configuration.artifactDirectory);
  const unpackedDirectory = path.join(outputRoot, configuration.unpackedDirectory);
  return {
    ...configuration,
    artifactDirectory,
    unpackedDirectory,
    applicationArchive: path.join(unpackedDirectory, "resources", "app.asar"),
    proprietaryLicense: path.join(unpackedDirectory, "resources", "LICENSE"),
    thirdPartyNotices: path.join(unpackedDirectory, "resources", "THIRD_PARTY_NOTICES.md"),
    executablePath: path.join(unpackedDirectory, configuration.executable),
  };
}

export async function preparePackageOutput(target, outputRoot = defaultOutputRoot) {
  const paths = packagePaths(target, outputRoot);
  await Promise.all([
    rm(paths.artifactDirectory, { recursive: true, force: true }),
    rm(paths.unpackedDirectory, { recursive: true, force: true }),
  ]);
  await mkdir(paths.artifactDirectory, { recursive: true });
  return paths;
}

async function requireNonEmptyFile(filePath, description) {
  let details;
  try {
    details = await stat(filePath);
  } catch (error) {
    throw new Error(`${description} was not produced: ${filePath}`, { cause: error });
  }
  if (!details.isFile() || details.size <= 0) {
    throw new Error(`${description} is empty or not a regular file: ${filePath}`);
  }
}

export async function verifyPackageOutput(target, outputRoot = defaultOutputRoot) {
  const paths = packagePaths(target, outputRoot);
  const entries = await readdir(paths.artifactDirectory, { withFileTypes: true });
  const artifacts = [];

  for (const extension of paths.extensions) {
    const matching = entries.filter((entry) => entry.isFile() && entry.name.endsWith(extension));
    if (matching.length === 0) {
      throw new Error(`No ${extension} package was produced in ${paths.artifactDirectory}`);
    }
    for (const entry of matching) {
      const artifactPath = path.join(paths.artifactDirectory, entry.name);
      await requireNonEmptyFile(artifactPath, `${extension} package`);
      artifacts.push(artifactPath);
    }
  }

  await requireNonEmptyFile(paths.executablePath, "unpacked application executable");
  await requireNonEmptyFile(paths.applicationArchive, "packaged application ASAR");
  await requireNonEmptyFile(paths.proprietaryLicense, "packaged proprietary LICENSE");
  await requireNonEmptyFile(paths.thirdPartyNotices, "packaged third-party notices");
  return artifacts;
}
