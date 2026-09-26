import { describe, expect, it } from "vitest";
import { shouldObservePackagedShare } from "../../src/main/package-share-probe";
describe("passive installed share observations", () => {
  const env = {
    CI: "1",
    ELECTRON_TEST_MODE: "0",
    ORBITCHAT_PACKAGE_SCREEN_SHARE: "1",
    ORBITCHAT_TEST_DISPLAY: "isolated-wayland",
    XDG_SESSION_TYPE: "wayland",
    WAYLAND_DISPLAY: "wayland-1",
  };
  it("requires every isolation guard and production permissions", () => {
    expect(shouldObservePackagedShare(env, "linux", true)).toBe(true);
    for (const key of Object.keys(env))
      expect(shouldObservePackagedShare({ ...env, [key]: undefined }, "linux", true)).toBe(false);
    expect(shouldObservePackagedShare(env, "win32", true)).toBe(false);
    expect(shouldObservePackagedShare(env, "linux", false)).toBe(false);
    expect(shouldObservePackagedShare({ ...env, DISPLAY: ":0" }, "linux", true)).toBe(false);
    expect(shouldObservePackagedShare({ ...env, ELECTRON_TEST_MODE: "1" }, "linux", true)).toBe(
      false,
    );
  });
});
