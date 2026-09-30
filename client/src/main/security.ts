import type { IpcMainInvokeEvent } from "electron";
import { packagedRendererScheme } from "./packaged-renderer-protocol.js";

export const allowedExternalOrigins = new Set(["https://orbitchat.example"]);

export function isAllowedExternalUrl(candidate: string): boolean {
  try {
    const parsed = new URL(candidate);
    return (
      parsed.protocol === "https:" &&
      allowedExternalOrigins.has(parsed.origin) &&
      !parsed.username &&
      !parsed.password
    );
  } catch {
    return false;
  }
}

export function isTrustedRendererUrl(
  candidate: string,
  trustedEntries: ReadonlySet<string>,
): boolean {
  try {
    const parsed = new URL(candidate);
    return [...trustedEntries].some((entry) => {
      const trusted = new URL(entry);
      if (trusted.protocol === "file:") {
        return (
          parsed.protocol === trusted.protocol &&
          parsed.host === trusted.host &&
          parsed.pathname === trusted.pathname &&
          parsed.search === trusted.search
        );
      }
      if (trusted.protocol === `${packagedRendererScheme}:`)
        return (
          parsed.protocol === trusted.protocol &&
          parsed.host === trusted.host &&
          !parsed.username &&
          !parsed.password &&
          !parsed.search
        );
      return parsed.origin === trusted.origin;
    });
  } catch {
    return false;
  }
}

export function assertTrustedIpcSender(
  event: Pick<IpcMainInvokeEvent, "senderFrame">,
  trustedEntries: ReadonlySet<string>,
): void {
  const senderUrl = event.senderFrame?.url;
  if (!senderUrl || !isTrustedRendererUrl(senderUrl, trustedEntries)) {
    throw new Error("Untrusted IPC sender");
  }
}

export function shouldAllowDevTools(isPackaged: boolean, testMode: boolean): boolean {
  return !isPackaged && !testMode;
}

export function isAllowedRendererPermission(input: {
  permission: string;
  requestingUrl: string;
  isMainFrame: boolean;
  testMode: boolean;
  syntheticMedia?: boolean;
  isolatedDisplay?: boolean;
  trustedEntries: ReadonlySet<string>;
}): boolean {
  if (!input.isMainFrame) return false;
  if (
    input.testMode &&
    !(input.syntheticMedia && input.permission === "media") &&
    !(input.isolatedDisplay && input.permission === "display-capture")
  )
    return false;
  if (!isTrustedRendererUrl(input.requestingUrl, input.trustedEntries)) return false;
  return ["display-capture", "media", "speaker-selection"].includes(input.permission);
}
