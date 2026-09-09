/** Electron 38+ already selects Wayland for XDG_SESSION_TYPE=wayland.
 * Cover launchers which supply only WAYLAND_DISPLAY, preserving user overrides.
 */
export function supplementalOzonePlatform(
  platform: NodeJS.Platform,
  environment: NodeJS.ProcessEnv,
  explicitPlatform: boolean,
): "wayland" | undefined {
  if (platform !== "linux" || explicitPlatform) return undefined;
  if (environment.XDG_SESSION_TYPE === "wayland") return undefined;
  return environment.WAYLAND_DISPLAY ? "wayland" : undefined;
}

/** Select the secure portal path only for the native Wayland session.
 * An explicit X11 override remains on the existing desktop source path.
 */
export function usesWaylandPortal(
  platform: NodeJS.Platform,
  environment: NodeJS.ProcessEnv,
  ozonePlatform: string,
): boolean {
  if (platform !== "linux" || ozonePlatform === "x11") return false;
  return (
    ozonePlatform === "wayland" ||
    environment.XDG_SESSION_TYPE === "wayland" ||
    Boolean(environment.WAYLAND_DISPLAY)
  );
}
