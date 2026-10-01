export const developmentApiBaseUrl = "http://127.0.0.1:8000/api/v1/";
export const productionApiBaseUrl = "https://ghostdrive.zapto.org/api/v1/";
export const productionPublicConnectOrigins = [
  "https://ghostdrive.zapto.org:9443",
  "wss://ghostdrive.zapto.org:9447",
] as const;

export interface RendererCspSources {
  readonly connect: string[];
  readonly images: string[];
}

export function resolveApiBaseUrl(mode: string, configuredBaseUrl?: string): string {
  const configured = configuredBaseUrl?.trim();
  const value =
    configured || (mode === "production" ? productionApiBaseUrl : developmentApiBaseUrl);
  let url: URL;
  try {
    url = new URL(value);
  } catch {
    throw new Error("VITE_API_BASE_URL must be an absolute HTTP(S) URL.");
  }

  if (
    (url.protocol !== "http:" && url.protocol !== "https:") ||
    url.username ||
    url.password ||
    url.search ||
    url.hash
  )
    throw new Error("VITE_API_BASE_URL must be a credential-free HTTP(S) base URL.");

  if (mode === "production") {
    if (url.protocol !== "https:") throw new Error("Production API URLs must use HTTPS.");
    if (isLoopbackHostname(url.hostname))
      throw new Error("Production API URLs cannot target localhost or a loopback address.");
  } else if (url.protocol === "http:" && !isLoopbackHostname(url.hostname)) {
    throw new Error("Development HTTP API URLs must use a loopback host; use HTTPS for staging.");
  }

  if (!url.pathname.endsWith("/")) url.pathname += "/";
  return url.href;
}

export function resolvePublicConnectOrigins(mode: string, configuredOrigins?: string): string[] {
  const value = configuredOrigins?.trim();
  if (!value) return [];

  let decoded: unknown;
  try {
    decoded = JSON.parse(value);
  } catch {
    throw new Error("VITE_PUBLIC_CONNECT_ORIGINS_JSON must be a JSON array of origins.");
  }
  if (!Array.isArray(decoded) || decoded.some((entry) => typeof entry !== "string"))
    throw new Error("VITE_PUBLIC_CONNECT_ORIGINS_JSON must be a JSON array of origins.");

  return decoded.map((entry: string) => {
    let origin: URL;
    try {
      origin = new URL(entry);
    } catch {
      throw new Error("Public connect origins must be absolute URLs.");
    }
    const isSecure = origin.protocol === "https:" || origin.protocol === "wss:";
    const isDevelopmentLoopback =
      mode !== "production" &&
      (origin.protocol === "http:" || origin.protocol === "ws:") &&
      isLoopbackHostname(origin.hostname);
    if (
      (!isSecure && !isDevelopmentLoopback) ||
      (isLoopbackHostname(origin.hostname) && mode === "production") ||
      origin.username ||
      origin.password ||
      origin.pathname !== "/" ||
      origin.search ||
      origin.hash
    )
      throw new Error("Public connect origins must be secure origin-only URLs.");
    return origin.origin;
  });
}

export function resolveMediaOrigins(
  mode: string,
  configuredBaseUrl?: string,
  configuredPublicOrigins?: string,
): ReadonlySet<string> {
  const apiUrl = new URL(resolveApiBaseUrl(mode, configuredBaseUrl));
  const defaults =
    mode === "production" && apiUrl.origin === new URL(productionApiBaseUrl).origin
      ? JSON.stringify(productionPublicConnectOrigins)
      : mode !== "production"
        ? '["wss://media.orbitchat.example"]'
        : undefined;
  return new Set(
    resolvePublicConnectOrigins(mode, configuredPublicOrigins?.trim() || defaults).filter(
      (origin) => origin.startsWith("wss://"),
    ),
  );
}

export function resolveRendererCspSources(
  mode: string,
  configuredBaseUrl?: string,
  configuredPublicOrigins?: string,
): RendererCspSources {
  const apiUrl = new URL(resolveApiBaseUrl(mode, configuredBaseUrl));
  const realtimeUrl = new URL("realtime", apiUrl);
  realtimeUrl.protocol = realtimeUrl.protocol === "https:" ? "wss:" : "ws:";
  const defaultPublicOrigins =
    mode === "production" && apiUrl.origin === new URL(productionApiBaseUrl).origin
      ? JSON.stringify(productionPublicConnectOrigins)
      : mode !== "production"
        ? '["wss://media.orbitchat.example"]'
        : undefined;
  const publicOrigins = resolvePublicConnectOrigins(
    mode,
    configuredPublicOrigins?.trim() || defaultPublicOrigins,
  );
  const connect = new Set([apiUrl.origin, realtimeUrl.origin, ...publicOrigins]);
  const images = new Set([
    apiUrl.origin,
    ...publicOrigins.filter((origin) => origin.startsWith("https://")),
  ]);
  if (mode !== "production") {
    connect.add("http://127.0.0.1:*");
    connect.add("ws://127.0.0.1:*");
  }
  return { connect: [...connect], images: [...images] };
}

function isLoopbackHostname(hostname: string): boolean {
  const normalized = hostname.toLowerCase().replace(/^\[|\]$/gu, "");
  return (
    normalized === "localhost" ||
    normalized.endsWith(".localhost") ||
    normalized === "::1" ||
    normalized === "0.0.0.0" ||
    /^127(?:\.\d{1,3}){3}$/u.test(normalized)
  );
}
