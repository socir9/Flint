import { describe, expect, it } from "vitest";
import { isIsolatedDisplayTest } from "../../src/main/environment";
import { isAllowedRendererPermission } from "../../src/main/security";
describe("isolated graphical test boundary", () => {
  const env = {
    CI: "1",
    ELECTRON_TEST_MODE: "1",
    ORBITCHAT_TEST_DISPLAY: "isolated-x11",
    DISPLAY: ":99",
  };
  it("requires every Linux container boundary", () => {
    expect(isIsolatedDisplayTest(env, "linux", true)).toBe(true);
    expect(isIsolatedDisplayTest(env, "win32", true)).toBe(false);
    expect(isIsolatedDisplayTest(env, "linux", false)).toBe(false);
    for (const key of Object.keys(env))
      expect(isIsolatedDisplayTest({ ...env, [key]: "" }, "linux", true)).toBe(false);
    expect(isIsolatedDisplayTest({ ...env, DISPLAY: "host:0" }, "linux", true)).toBe(false);
  });
  it("allows capture only for trusted main frame in isolated display mode", () => {
    const input = {
      permission: "display-capture",
      requestingUrl: "http://127.0.0.1:5174",
      isMainFrame: true,
      testMode: true,
      trustedEntries: new Set(["http://127.0.0.1:5174"]),
    };
    expect(isAllowedRendererPermission(input)).toBe(false);
    expect(isAllowedRendererPermission({ ...input, isolatedDisplay: true })).toBe(true);
    expect(
      isAllowedRendererPermission({ ...input, isolatedDisplay: true, isMainFrame: false }),
    ).toBe(false);
    expect(
      isAllowedRendererPermission({
        ...input,
        isolatedDisplay: true,
        requestingUrl: "https://attacker.example",
      }),
    ).toBe(false);
    expect(
      isAllowedRendererPermission({ ...input, isolatedDisplay: true, permission: "notifications" }),
    ).toBe(false);
  });
});
