import { lstat, mkdir, readFile, readdir, rename, rm, stat } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import path from "node:path";

const defaultOutputRoot = fileURLToPath(new URL("../../dist/", import.meta.url));
const startupSmokeMarker = "orbitchat-package-startup-smoke";
const startupSmokeMarkerPrefix = "OrbitChat package startup smoke v1\n";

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
    flatArtifactPattern: /^OrbitChat-Setup-.*\.exe$/,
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
    startupSmokeMarker: path.join(unpackedDirectory, "resources", startupSmokeMarker),
    proprietaryLicense: path.join(unpackedDirectory, "resources", "LICENSE"),
    thirdPartyNotices: path.join(unpackedDirectory, "resources", "THIRD_PARTY_NOTICES.md"),
    executablePath: path.join(unpackedDirectory, configuration.executable),
  };
}

export async function preparePackageOutput(target, outputRoot = defaultOutputRoot) {
  const paths = packagePaths(target, outputRoot);
  const rootEntries = await readdir(outputRoot, { withFileTypes: true }).catch((error) => {
    if (error.code === "ENOENT") return [];
    throw error;
  });
  const staleFlatArtifacts = paths.flatArtifactPattern
    ? rootEntries
        .filter((entry) => entry.isFile() && paths.flatArtifactPattern.test(entry.name))
        .map((entry) => rm(path.join(outputRoot, entry.name), { force: true }))
    : [];
  await Promise.all([
    rm(paths.artifactDirectory, { recursive: true, force: true }),
    rm(paths.unpackedDirectory, { recursive: true, force: true }),
    ...staleFlatArtifacts,
  ]);
  await mkdir(paths.artifactDirectory, { recursive: true });
  return paths;
}

export async function stagePackageOutput(target, outputRoot = defaultOutputRoot) {
  const paths = packagePaths(target, outputRoot);
  if (!paths.flatArtifactPattern) return [];

  const entries = await readdir(outputRoot, { withFileTypes: true });
  const artifacts = entries.filter(
    (entry) => entry.isFile() && paths.flatArtifactPattern.test(entry.name),
  );
  if (artifacts.length === 0) {
    throw new Error(`No package was produced in ${outputRoot}`);
  }

  await mkdir(paths.artifactDirectory, { recursive: true });
  return Promise.all(
    artifacts.map(async (entry) => {
      const destination = path.join(paths.artifactDirectory, entry.name);
      await rename(path.join(outputRoot, entry.name), destination);
      return destination;
    }),
  );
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

export async function verifyPackageOutput(
  target,
  outputRoot = defaultOutputRoot,
  { allowStartupSmoke = false, expectedStartupSmokeBuildId } = {},
) {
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
  let markerContent;
  try {
    const marker = await lstat(paths.startupSmokeMarker);
    if (!marker.isFile() || marker.isSymbolicLink())
      throw new Error("Package startup smoke marker is not a regular file");
    markerContent = await readFile(paths.startupSmokeMarker, "utf8");
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
  }
  const expectedMarkerContent = expectedStartupSmokeBuildId
    ? `${startupSmokeMarkerPrefix}${expectedStartupSmokeBuildId}\n`
    : undefined;
  if (allowStartupSmoke && markerContent !== expectedMarkerContent)
    throw new Error("Opt-in startup smoke package is missing its expected marker");
  if (!allowStartupSmoke && markerContent !== undefined)
    throw new Error("Startup smoke marker is forbidden in release package output");
  return artifacts;
}
