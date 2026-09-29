import {
  constants,
  closeSync,
  fstatSync,
  lstatSync,
  openSync,
  readFileSync,
  readdirSync,
  realpathSync,
  type Stats,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

export const PACKAGE_STARTUP_SMOKE_ARGUMENT = "--orbitchat-package-startup-smoke";
export const PACKAGE_STARTUP_SMOKE_MARKER = "orbitchat-package-startup-smoke";
export const PACKAGE_STARTUP_SMOKE_PROFILE_ENV = "ORBITCHAT_PACKAGE_STARTUP_SMOKE_USER_DATA";
const packageStartupSmokeProfilePrefix = "orbitchat-package-startup-smoke-";

export interface PackageStartupSmokeProfileIdentity {
  dev: number;
  ino: number;
  birthtimeMs: number;
}

export function isElectronTestMode(
  isPackaged: boolean,
  environment: NodeJS.ProcessEnv = process.env,
): boolean {
  return !isPackaged && environment.ELECTRON_TEST_MODE === "1";
}

export function hasPackageStartupSmokeArgument(args: readonly string[]): boolean {
  return args.includes(PACKAGE_STARTUP_SMOKE_ARGUMENT);
}

export function isPackageStartupSmokeMode(
  isPackaged: boolean,
  resourcesPath: string,
  productionUserDataPath: string,
  args: readonly string[],
  embeddedBuildId: string | null,
  environment: NodeJS.ProcessEnv = process.env,
): boolean {
  if (
    !isPackaged ||
    !embeddedBuildId ||
    !/^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/iu.test(
      embeddedBuildId,
    ) ||
    environment.ELECTRON_TEST_MODE === "1" ||
    !hasPackageStartupSmokeArgument(args)
  )
    return false;

  const profile = environment[PACKAGE_STARTUP_SMOKE_PROFILE_ENV];
  if (!profile || !hasTrustedPackageStartupSmokeMarker(resourcesPath, embeddedBuildId))
    return false;
  return getFreshPackageStartupSmokeProfileIdentity(profile, productionUserDataPath) !== null;
}

export function getFreshPackageStartupSmokeProfileIdentity(
  profilePath: string,
  productionUserDataPath: string,
): PackageStartupSmokeProfileIdentity | null {
  const details = getSafePackageStartupSmokeProfileDetails(
    profilePath,
    productionUserDataPath,
    true,
  );
  return details ? profileIdentity(details) : null;
}

export function isPackageStartupSmokeProfileIdentityUnchanged(
  profilePath: string,
  productionUserDataPath: string,
  expected: PackageStartupSmokeProfileIdentity | null,
): boolean {
  if (!expected) return false;
  const details = getSafePackageStartupSmokeProfileDetails(
    profilePath,
    productionUserDataPath,
    false,
  );
  return details !== null && sameProfileIdentity(profileIdentity(details), expected);
}

export function packageStartupSmokeMarkerContent(buildId: string): string {
  return `OrbitChat package startup smoke v1\n${buildId}\n`;
}

function hasTrustedPackageStartupSmokeMarker(resourcesPath: string, buildId: string): boolean {
  const markerPath = path.join(resourcesPath, PACKAGE_STARTUP_SMOKE_MARKER);
  let descriptor: number | undefined;
  try {
    descriptor = openSync(markerPath, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0));
    const opened = fstatSync(descriptor);
    const linked = lstatSync(markerPath);
    if (
      !opened.isFile() ||
      !linked.isFile() ||
      linked.isSymbolicLink() ||
      !isCanonicalPath(markerPath) ||
      !sameMarkerIdentity(opened, linked)
    )
      return false;

    const content = readFileSync(descriptor, "utf8");
    const afterRead = fstatSync(descriptor);
    const linkedAfterRead = lstatSync(markerPath);
    return (
      sameMarkerIdentity(opened, afterRead) &&
      sameMarkerIdentity(opened, linkedAfterRead) &&
      !linkedAfterRead.isSymbolicLink() &&
      isCanonicalPath(markerPath) &&
      content === packageStartupSmokeMarkerContent(buildId)
    );
  } catch {
    return false;
  } finally {
    if (descriptor !== undefined) closeSync(descriptor);
  }
}

function getSafePackageStartupSmokeProfileDetails(
  profile: string,
  productionUserDataPath: string,
  requireEmpty: boolean,
): Stats | null {
  if (!path.isAbsolute(profile)) return null;
  try {
    const temporaryRoot = path.resolve(tmpdir());
    const profilePath = path.resolve(profile);
    const profileDetails = lstatSync(profilePath);
    if (
      !profileDetails.isDirectory() ||
      profileDetails.isSymbolicLink() ||
      !isCanonicalPath(temporaryRoot) ||
      !isCanonicalPath(profilePath) ||
      !samePath(path.dirname(profilePath), temporaryRoot) ||
      !path.basename(profilePath).startsWith(packageStartupSmokeProfilePrefix) ||
      (requireEmpty && readdirSync(profilePath).length !== 0) ||
      pathsOverlap(profilePath, path.resolve(productionUserDataPath))
    )
      return null;

    const canonicalProductionPath = canonicalPathIfPresent(productionUserDataPath);
    if (canonicalProductionPath && pathsOverlap(profilePath, canonicalProductionPath)) return null;
    return profileDetails;
  } catch {
    return null;
  }
}

function profileIdentity(details: Stats): PackageStartupSmokeProfileIdentity {
  return { dev: details.dev, ino: details.ino, birthtimeMs: details.birthtimeMs };
}

function sameProfileIdentity(
  first: PackageStartupSmokeProfileIdentity,
  second: PackageStartupSmokeProfileIdentity,
): boolean {
  return (
    first.dev === second.dev && first.ino === second.ino && first.birthtimeMs === second.birthtimeMs
  );
}

function sameMarkerIdentity(first: Stats, second: Stats): boolean {
  return (
    first.ino === second.ino &&
    first.size === second.size &&
    first.birthtimeMs === second.birthtimeMs
  );
}

export function isTestTrayEnabled(
  isPackaged: boolean,
  environment: NodeJS.ProcessEnv = process.env,
): boolean {
  return (
    isElectronTestMode(isPackaged, environment) &&
    environment.CI === "1" &&
    environment.ORBITCHAT_TEST_TRAY === "1"
  );
}

function isCanonicalPath(candidate: string): boolean {
  return samePath(path.resolve(candidate), realpathSync.native(candidate));
}

function canonicalPathIfPresent(candidate: string): string | undefined {
  try {
    return realpathSync.native(candidate);
  } catch {
    return undefined;
  }
}

function samePath(first: string, second: string): boolean {
  const relative = path.relative(first, second);
  const reverse = path.relative(second, first);
  return relative === "" && reverse === "";
}

function pathsOverlap(first: string, second: string): boolean {
  return containsPath(first, second) || containsPath(second, first);
}

function containsPath(parent: string, child: string): boolean {
  const relative = path.relative(parent, child);
  return (
    relative === "" ||
    (!path.isAbsolute(relative) && relative !== ".." && !relative.startsWith(`..${path.sep}`))
  );
}

export function rendererDevelopmentUrl(
  environment: NodeJS.ProcessEnv = process.env,
): string | undefined {
  const candidate = environment.ORBITCHAT_RENDERER_URL;
  if (!candidate) return undefined;
  const parsed = new URL(candidate);
  if (parsed.protocol !== "http:" || !["127.0.0.1", "localhost"].includes(parsed.hostname)) {
    throw new Error("Development renderer URL must use loopback HTTP");
  }
  return parsed.href;
}

export function hasRemoteDebuggingArgument(args: readonly string[]): boolean {
  return args.some((argument) => /^--remote-debugging-(?:port|pipe)(?:=|$)/u.test(argument));
}

/** Only the versioned Linux container creates this marker; never enables host capture. */
export function isIsolatedDisplayTest(
  environment: NodeJS.ProcessEnv,
  platform: NodeJS.Platform,
  markerExists: boolean,
): boolean {
  return (
    platform === "linux" &&
    markerExists &&
    environment.CI === "1" &&
    environment.ELECTRON_TEST_MODE === "1" &&
    ((environment.ORBITCHAT_TEST_DISPLAY === "isolated-x11" &&
      /^:[0-9]+(?:\.[0-9]+)?$/.test(environment.DISPLAY ?? "")) ||
      (environment.ORBITCHAT_TEST_DISPLAY === "isolated-wayland" &&
        environment.XDG_SESSION_TYPE === "wayland" &&
        /^wayland-[0-9]+$/.test(environment.WAYLAND_DISPLAY ?? "")))
  );
}
