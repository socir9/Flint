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
