import { resolveApiBaseUrl, resolveMediaOrigins } from "../../src/shared/api-endpoint";

/** Normal desktop launches connect to the hosted service; local development is explicit. */
export function nativeServiceConfig(environment: Record<string, string | undefined> = process.env) {
  const mode =
    environment.NODE_ENV === "development" || environment.NODE_ENV === "test"
      ? "development"
      : "production";
  const baseUrl = resolveApiBaseUrl(mode, environment.ORBITCHAT_API_BASE_URL);
  const mediaOrigins = resolveMediaOrigins(
    mode,
    baseUrl,
    environment.ORBITCHAT_PUBLIC_CONNECT_ORIGINS_JSON,
  );
  return { mode, baseUrl, mediaOrigins };
}
