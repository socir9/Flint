import { lstat, mkdtemp, readdir, realpath, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";

export const startupSmokeArgument = "--orbitchat-package-startup-smoke";
export const startupSmokeProfileEnvironment = "ORBITCHAT_PACKAGE_STARTUP_SMOKE_USER_DATA";
export const startupSmokeReadyPrefix = "ORBITCHAT_PACKAGE_STARTUP_SMOKE_READY ";
const profilePrefix = "orbitchat-package-startup-smoke-";
const allowedEnvironmentNames = new Set(
  [
    "APPDATA",
    "COMSPEC",
    "DBUS_SESSION_BUS_ADDRESS",
    "DESKTOP_SESSION",
    "DISPLAY",
    "HOME",
    "HOMEDRIVE",
    "HOMEPATH",
    "LANG",
    "LANGUAGE",
    "LC_ALL",
    "LC_MESSAGES",
    "LOCALAPPDATA",
    "PATH",
    "SYSTEMROOT",
    "USERPROFILE",
    "WAYLAND_DISPLAY",
    "WINDIR",
    "XAUTHORITY",
    "XDG_CURRENT_DESKTOP",
    "XDG_DATA_DIRS",
    "XDG_RUNTIME_DIR",
    "XDG_SESSION_TYPE",
  ].map((name) => name.toUpperCase()),
);

export async function createStartupSmokeProfile() {
  const requestedTemporaryRoot = path.resolve(tmpdir());
  const temporaryRoot = await realpath(requestedTemporaryRoot);
  if (!samePath(requestedTemporaryRoot, temporaryRoot))
    throw new Error("Temporary directory resolves through a symlink or reparse redirect");

  const profilePath = await mkdtemp(path.join(temporaryRoot, profilePrefix));
  const details = await lstat(profilePath);
  const identity = identityOf(details);
  try {
    if (!details.isDirectory() || details.isSymbolicLink())
      throw new Error("Temporary profile was replaced during creation");
    await assertFreshStartupSmokeProfile(profilePath);
    return { path: profilePath, identity };
  } catch (error) {
    try {
      await cleanupStartupSmokeProfile(profilePath, identity);
    } catch (cleanupError) {
      throw new AggregateError(
        [error, cleanupError],
        "Could not safely clean failed profile creation",
      );
    }
    throw error;
  }
}

export async function assertFreshStartupSmokeProfile(profilePath) {
  const resolvedProfile = path.resolve(profilePath);
  const temporaryRoot = await realpath(path.resolve(tmpdir()));
  const details = await lstat(resolvedProfile);
  if (
    !details.isDirectory() ||
    details.isSymbolicLink() ||
    !samePath(await realpath(resolvedProfile), resolvedProfile) ||
    !samePath(path.dirname(resolvedProfile), temporaryRoot) ||
    !path.basename(resolvedProfile).startsWith(profilePrefix) ||
    (await readdir(resolvedProfile)).length !== 0
  )
    throw new Error("Startup smoke profile is not a fresh isolated directory");
  return identityOf(details);
}

export async function cleanupStartupSmokeProfile(profilePath, expectedIdentity) {
  const resolvedProfile = path.resolve(profilePath);
  const details = await lstat(resolvedProfile);
  if (
    !details.isDirectory() ||
    details.isSymbolicLink() ||
    !samePath(await realpath(resolvedProfile), resolvedProfile) ||
    !samePath(path.dirname(resolvedProfile), await realpath(path.resolve(tmpdir()))) ||
    !path.basename(resolvedProfile).startsWith(profilePrefix) ||
    !sameIdentity(identityOf(details), expectedIdentity)
  )
    throw new Error("Refusing to remove a replaced or redirected startup smoke profile");
  await rm(resolvedProfile, { recursive: true, force: false, maxRetries: 5, retryDelay: 200 });
}

export function createStartupSmokeEnvironment(source, profilePath) {
  const environment = {};
  for (const [name, value] of Object.entries(source)) {
    if (value !== undefined && allowedEnvironmentNames.has(name.toUpperCase()))
      environment[name] = value;
  }

  const temporaryRoot = path.dirname(profilePath);
  setEnvironmentValue(environment, process.platform === "win32" ? "TEMP" : "TMPDIR", temporaryRoot);
  if (process.platform === "win32") setEnvironmentValue(environment, "TMP", temporaryRoot);
  environment[startupSmokeProfileEnvironment] = profilePath;
  return environment;
}

export function assertStartupSmokeArguments(args) {
  if (args.some((argument) => !/^--ozone-platform=(?:x11|wayland)$/u.test(argument)))
    throw new Error("Unsupported package startup smoke argument");
}

export function assertStartupSmokeReadiness(ready) {
  if (
    !ready ||
    ready.packaged !== true ||
    ready.hidden !== true ||
    ready.sandbox !== true ||
    ready.contextIsolation !== true ||
    ready.nodeIntegration !== false ||
    ready.webSecurity !== true ||
    ready.rendererLoaded !== true ||
    ready.resourcesResolved !== true
  )
    throw new Error("Packaged application startup or security evidence mismatch");
}

function identityOf(details) {
  return { dev: details.dev, ino: details.ino, birthtimeMs: details.birthtimeMs };
}

function sameIdentity(first, second) {
  return (
    first.dev === second.dev && first.ino === second.ino && first.birthtimeMs === second.birthtimeMs
  );
}

function samePath(first, second) {
  return path.relative(first, second) === "" && path.relative(second, first) === "";
}

function setEnvironmentValue(environment, name, value) {
  for (const key of Object.keys(environment)) {
    if (key.toUpperCase() === name.toUpperCase()) delete environment[key];
  }
  environment[name] = value;
}
