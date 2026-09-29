export function isElectronTestMode(
  isPackaged: boolean,
  environment: NodeJS.ProcessEnv = process.env,
): boolean {
  return !isPackaged && environment.ELECTRON_TEST_MODE === "1";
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
