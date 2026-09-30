import path from "node:path";
import { pathToFileURL } from "node:url";

export const packagedRendererScheme = "orbitchat";
export const packagedRendererOrigin = "orbitchat://app";
export const packagedRendererUrl = `${packagedRendererOrigin}/index.html`;

export interface ProtocolRegistration {
  registerSchemesAsPrivileged(
    schemes: Array<{
      scheme: string;
      privileges: {
        standard: boolean;
        secure: boolean;
        supportFetchAPI: boolean;
        corsEnabled: boolean;
      };
    }>,
  ): void;
}

export interface PackagedRendererRequest {
  readonly url: string;
  readonly method: string;
}

export function registerPackagedRendererScheme(protocol: ProtocolRegistration): void {
  protocol.registerSchemesAsPrivileged([
    {
      scheme: packagedRendererScheme,
      privileges: {
        standard: true,
        secure: true,
        supportFetchAPI: true,
        corsEnabled: true,
      },
    },
  ]);
}

export function createPackagedRendererHandler(
  rendererRoot: string,
  fetchFile: (fileUrl: string) => Promise<Response>,
): (request: PackagedRendererRequest) => Promise<Response> {
  const canonicalRoot = path.resolve(rendererRoot);
  return async (request) => {
    if (request.method !== "GET" && request.method !== "HEAD")
      return new Response("Method not allowed", { status: 405, headers: { allow: "GET, HEAD" } });

    let requestedUrl: URL;
    let decodedPath: string;
    try {
      requestedUrl = new URL(request.url);
      decodedPath = decodeURIComponent(requestedUrl.pathname);
    } catch {
      return new Response("Invalid renderer URL", { status: 400 });
    }
    if (
      requestedUrl.protocol !== `${packagedRendererScheme}:` ||
      requestedUrl.host !== "app" ||
      requestedUrl.username ||
      requestedUrl.password ||
      requestedUrl.search ||
      requestedUrl.hash ||
      decodedPath.includes("\\") ||
      decodedPath.includes("\0")
    )
      return new Response("Untrusted renderer URL", { status: 403 });

    const segments = decodedPath.split("/").filter(Boolean);
    if (segments.some((segment) => segment === "." || segment === ".."))
      return new Response("Renderer path traversal rejected", { status: 403 });
    const filePath = path.resolve(
      canonicalRoot,
      ...(segments.length === 0 ? ["index.html"] : segments),
    );
    const relativePath = path.relative(canonicalRoot, filePath);
    if (
      path.isAbsolute(relativePath) ||
      relativePath === ".." ||
      relativePath.startsWith(`..${path.sep}`)
    )
      return new Response("Renderer path traversal rejected", { status: 403 });

    try {
      return await fetchFile(pathToFileURL(filePath).href);
    } catch {
      return new Response("Renderer resource not found", { status: 404 });
    }
  };
}
