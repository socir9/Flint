export function isElectronTestMode(environment: NodeJS.ProcessEnv = process.env): boolean {
  return environment.ELECTRON_TEST_MODE === "1";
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
