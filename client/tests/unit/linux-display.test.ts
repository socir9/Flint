import { describe, expect, it } from "vitest";
import { supplementalOzonePlatform } from "../../src/main/linux-display";
import { isIsolatedDisplayTest } from "../../src/main/environment";

describe("Linux display selection", () => {
  it("requires every isolation guard before permitting Wayland test observation", () => {
    const env = {
      CI: "1",
      ELECTRON_TEST_MODE: "1",
      ORBITCHAT_TEST_DISPLAY: "isolated-wayland",
      XDG_SESSION_TYPE: "wayland",
      WAYLAND_DISPLAY: "wayland-0",
    };
    expect(isIsolatedDisplayTest(env, "linux", true)).toBe(true);
    expect(isIsolatedDisplayTest(env, "linux", false)).toBe(false);
    expect(isIsolatedDisplayTest(env, "win32", true)).toBe(false);
    for (const key of Object.keys(env))
      expect(isIsolatedDisplayTest({ ...env, [key]: "" }, "linux", true)).toBe(false);
    expect(
      isIsolatedDisplayTest({ ...env, WAYLAND_DISPLAY: "/run/user/1000/wayland-0" }, "linux", true),
    ).toBe(false);
  });
  it("uses Electron's native session auto-detection", () => {
    expect(
      supplementalOzonePlatform(
        "linux",
        { XDG_SESSION_TYPE: "wayland", WAYLAND_DISPLAY: "wayland-0" },
        false,
      ),
    ).toBeUndefined();
  });
  it("handles launchers with only a Wayland socket and preserves explicit X11", () => {
    expect(supplementalOzonePlatform("linux", { WAYLAND_DISPLAY: "wayland-1" }, false)).toBe(
      "wayland",
    );
    expect(
      supplementalOzonePlatform("linux", { WAYLAND_DISPLAY: "wayland-1" }, true),
    ).toBeUndefined();
  });
  it("leaves X11 and non-Linux platforms alone", () => {
    expect(supplementalOzonePlatform("linux", { DISPLAY: ":1" }, false)).toBeUndefined();
    expect(
      supplementalOzonePlatform("win32", { WAYLAND_DISPLAY: "wayland-0" }, false),
    ).toBeUndefined();
  });
});
