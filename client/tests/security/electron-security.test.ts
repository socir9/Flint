import { readFileSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { describe, expect, it } from "vitest";

import { hasRemoteDebuggingArgument, rendererDevelopmentUrl } from "../../src/main/environment";
import {
  createPackagedRendererHandler,
  packagedRendererOrigin,
  registerPackagedRendererScheme,
} from "../../src/main/packaged-renderer-protocol";
import { resolveRendererCspSources } from "../../src/shared/api-endpoint";
import {
  isAllowedExternalUrl,
  isAllowedRendererPermission,
  isTrustedRendererUrl,
  shouldAllowDevTools,
} from "../../src/main/security";

describe("Electron security baseline", () => {
  it("keeps packaged startup smoke on production renderer and IPC capabilities", () => {
    const main = readFileSync(path.join(process.cwd(), "src/main/index.ts"), "utf8");
    const preload = readFileSync(path.join(process.cwd(), "src/preload/index.ts"), "utf8");
    expect(main).toContain('const testMode = runtimeMode === "test"');
    expect(main).toContain("const syntheticMedia =");
    expect(main).toContain('if (runtimeMode !== "production")');
    expect(main).toContain("isAllowedRendererPermission({");
    expect(main).not.toMatch(/ipcMain\.(?:handle|on)\([^\n]*startupSmoke/iu);
    expect(preload).not.toMatch(/startupSmoke|ORBITCHAT_PACKAGE_STARTUP_SMOKE/iu);
    expect(preload).not.toMatch(/exposeInMainWorld\([^)]*(?:fs|shell|child_process)/iu);
  });

  it("configures a sandboxed, isolated renderer without Node access", () => {
    const source = readFileSync(path.join(process.cwd(), "src/main/index.ts"), "utf8");
    expect(source).toContain("contextIsolation: true");
    expect(source).toContain("nodeIntegration: false");
    expect(source).toContain("sandbox: true");
    expect(source).toContain("webSecurity: true");
    expect(source).toContain("allowRunningInsecureContent: false");
  });

  it("keeps the preload surface narrow", () => {
    const source = readFileSync(path.join(process.cwd(), "src/preload/index.ts"), "utf8");
    expect(source).toContain('exposeInMainWorld("orbitChat", api)');
    expect(source).not.toMatch(/exposeInMainWorld\([^)]*ipcRenderer/u);
    expect(source).not.toContain("sendSync");
    expect(source).not.toContain('exposeInMainWorld("ipcRenderer"');
    expect(source).toContain("desktopPushToTalkReleasedSchema");
    expect(source).toContain("removeListener(ipcChannels.desktopAction, handler)");
    expect(source).toContain("emptyPayloadSchema.safeParse(payload)");
    expect(source).toContain("removeListener(ipcChannels.desktopWindowBlur, handler)");
    expect(source).not.toMatch(/exposeInMainWorld\([^)]*(?:fs|require|execute)/u);
  });

  it("validates the PTT release acknowledgement after trusted-sender enforcement", () => {
    const source = readFileSync(path.join(process.cwd(), "src/main/ipc.ts"), "utf8");
    const handler = source.indexOf("handle(ipcChannels.desktopPushToTalkReleased");
    const trustedSenderGuard = source.indexOf(
      "assertTrustedIpcSender(event, options.trustedEntries)",
    );
    expect(handler).toBeGreaterThanOrEqual(0);
    expect(trustedSenderGuard).toBeGreaterThanOrEqual(0);
    expect(
      source.indexOf("parsePayload(desktopPushToTalkReleasedSchema, payload)", handler),
    ).toBeGreaterThan(handler);
  });

  it("ships a restrictive renderer CSP", () => {
    const html = readFileSync(path.join(process.cwd(), "src/renderer/index.html"), "utf8");
    expect(html).toContain("default-src 'self'");
    expect(html).toContain("object-src 'none'");
    expect(html).toContain("frame-src 'none'");
    expect(html).toContain("__ORBITCHAT_CONNECT_ORIGINS__");
    expect(html).not.toContain("127.0.0.1");
    expect(resolveRendererCspSources("production").connect).toEqual([
      "https://ghostdrive.zapto.org",
      "wss://ghostdrive.zapto.org",
      "https://ghostdrive.zapto.org:9443",
      "wss://ghostdrive.zapto.org:9447",
    ]);
    expect(html).not.toContain("connect-src *");
    expect(html).not.toContain("'unsafe-eval'");
    expect(html).not.toContain("'unsafe-inline'");
  });

  it.each([
    ["https://orbitchat.example/help", true],
    ["https://orbitchat.example.attacker.test", false],
    ["http://orbitchat.example/help", false],
    ["javascript:alert(1)", false],
    ["not a url", false],
  ])("validates external URL %s", (url, expected) => {
    expect(isAllowedExternalUrl(url)).toBe(expected);
  });

  it("requires exact packaged entries but allows paths on a trusted dev origin", () => {
    const entries = new Set([
      "file:///opt/orbitchat/index.html",
      packagedRendererOrigin,
      "http://127.0.0.1:5173/",
    ]);
    expect(isTrustedRendererUrl("file:///opt/orbitchat/index.html", entries)).toBe(true);
    expect(isTrustedRendererUrl("file:///opt/orbitchat/index.html#/welcome", entries)).toBe(true);
    expect(isTrustedRendererUrl("file:///opt/orbitchat/index.html?unsafe=1", entries)).toBe(false);
    expect(isTrustedRendererUrl("file:///opt/orbitchat/evil.html", entries)).toBe(false);
    expect(isTrustedRendererUrl("orbitchat://app/index.html", entries)).toBe(true);
    expect(isTrustedRendererUrl("orbitchat://app/index.html#/welcome", entries)).toBe(true);
    expect(isTrustedRendererUrl("orbitchat://app/index.html?unsafe=1", entries)).toBe(false);
    expect(isTrustedRendererUrl("orbitchat://attacker/index.html", entries)).toBe(false);
    expect(isTrustedRendererUrl("other://attacker/index.html", entries)).toBe(false);
    expect(isTrustedRendererUrl("http://127.0.0.1:5173/settings", entries)).toBe(true);
    expect(isTrustedRendererUrl("http://127.0.0.1:5174/", entries)).toBe(false);
    expect(isTrustedRendererUrl("broken", entries)).toBe(false);
  });

  it("registers a secure standard scheme and serves only renderer-root files", async () => {
    let registered: unknown;
    registerPackagedRendererScheme({
      registerSchemesAsPrivileged: (schemes) => {
        registered = schemes;
      },
    });
    expect(registered).toEqual([
      {
        scheme: "orbitchat",
        privileges: { standard: true, secure: true, supportFetchAPI: true, corsEnabled: true },
      },
    ]);

    const rendererRoot = path.resolve("test-renderer-root");
    const served: string[] = [];
    const handler = createPackagedRendererHandler(rendererRoot, async (fileUrl) => {
      served.push(fileUrl);
      return new Response(fileUrl);
    });
    const page = await handler({ url: "orbitchat://app/", method: "GET" });
    expect(await page.text()).toBe(pathToFileURL(path.join(rendererRoot, "index.html")).href);
    expect(await handler({ url: "orbitchat://attacker/index.html", method: "GET" })).toMatchObject({
      status: 403,
    });
    expect(
      await handler({ url: "orbitchat://app/%2e%2e%2fsecret.txt", method: "GET" }),
    ).toMatchObject({ status: 403 });
    expect(await handler({ url: "orbitchat://app/index.html", method: "POST" })).toMatchObject({
      status: 405,
    });
    expect(served).toHaveLength(1);
  });

  it("allows devtools only in unpackaged non-test development", () => {
    expect(shouldAllowDevTools(false, false)).toBe(true);
    expect(shouldAllowDevTools(true, false)).toBe(false);
    expect(shouldAllowDevTools(false, true)).toBe(false);
    expect(shouldAllowDevTools(true, true)).toBe(false);
  });

  it("permits only trusted main-frame media requests outside test mode", () => {
    const trustedEntries = new Set(["file:///opt/orbitchat/index.html"]);
    const request = {
      permission: "media",
      requestingUrl: "file:///opt/orbitchat/index.html#/app/calls/voice",
      isMainFrame: true,
      testMode: false,
      trustedEntries,
    };
    expect(isAllowedRendererPermission(request)).toBe(true);
    expect(isAllowedRendererPermission({ ...request, permission: "display-capture" })).toBe(true);
    expect(isAllowedRendererPermission({ ...request, permission: "speaker-selection" })).toBe(true);
    expect(isAllowedRendererPermission({ ...request, permission: "notifications" })).toBe(false);
    expect(isAllowedRendererPermission({ ...request, isMainFrame: false })).toBe(false);
    expect(isAllowedRendererPermission({ ...request, testMode: true })).toBe(false);
    expect(
      isAllowedRendererPermission({
        ...request,
        requestingUrl: "file:///opt/orbitchat/foreign.html",
      }),
    ).toBe(false);
  });

  it("rejects production remote-debugging flags", () => {
    expect(hasRemoteDebuggingArgument(["electron", "--remote-debugging-port=9222"])).toBe(true);
    expect(hasRemoteDebuggingArgument(["electron", "--remote-debugging-pipe"])).toBe(true);
    expect(hasRemoteDebuggingArgument(["electron", "--inspect=9229"])).toBe(false);
  });

  it("accepts only loopback HTTP renderer development URLs", () => {
    expect(rendererDevelopmentUrl({ ORBITCHAT_RENDERER_URL: "http://127.0.0.1:5173" })).toBe(
      "http://127.0.0.1:5173/",
    );
    expect(() =>
      rendererDevelopmentUrl({ ORBITCHAT_RENDERER_URL: "https://example.com" }),
    ).toThrow();
    expect(rendererDevelopmentUrl({})).toBeUndefined();
  });
});
