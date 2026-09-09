import { beforeEach, describe, expect, it, vi } from "vitest";
import type { DisplayMediaRequestHandlerHandlerRequest } from "electron";
import { NativeServices } from "../../src/main/native-services";
import { usesWaylandPortal } from "../../src/main/linux-display";

const { getSources, fromFrame } = vi.hoisted(() => ({ getSources: vi.fn(), fromFrame: vi.fn() }));
vi.mock("electron", () => ({
  desktopCapturer: { getSources },
  webContents: { fromFrame },
  BrowserWindow: {},
  Notification: {},
  dialog: {},
  shell: {},
}));
const request = (userGesture = true) =>
  ({
    frame: {},
    userGesture,
    videoRequested: true,
    audioRequested: false,
  }) as DisplayMediaRequestHandlerHandlerRequest;
describe("native Wayland portal capture boundary", () => {
  beforeEach(() => {
    getSources
      .mockReset()
      .mockResolvedValue([{ id: "window:portal-result", name: "Chosen output" }]);
    fromFrame.mockReset().mockReturnValue({ id: 7 });
  });
  it("defers the one real portal selection until an authorized gesture and consumes the ticket", async () => {
    const native = new NativeServices(false, false, true);
    const sources = await native.listScreenSources({ thumbnailWidth: 160, thumbnailHeight: 90 });
    expect(sources).toHaveLength(1);
    expect(sources[0]?.id).toBe("screen:portal");
    expect(getSources).not.toHaveBeenCalled();
    expect(
      await native.selectScreenSource(7, {
        sourceId: "screen:portal",
        systemAudioRequested: false,
      }),
    ).toBe(true);
    expect(await native.resolveDisplayMediaRequest(request(false))).toEqual({});
    expect(getSources).not.toHaveBeenCalled();
    expect(await native.resolveDisplayMediaRequest(request())).toEqual({
      video: { id: "window:portal-result", name: "Chosen output" },
    });
    expect(getSources).toHaveBeenCalledTimes(1);
    expect(await native.resolveDisplayMediaRequest(request())).toEqual({});
    expect(getSources).toHaveBeenCalledTimes(1);
  });
  it("rejects another renderer and an unavailable or cancelled source without retrying capture", async () => {
    const native = new NativeServices(false, false, true);
    await native.selectScreenSource(7, { sourceId: "screen:portal", systemAudioRequested: false });
    fromFrame.mockReturnValueOnce({ id: 8 });
    expect(await native.resolveDisplayMediaRequest(request())).toEqual({});
    getSources.mockResolvedValueOnce([]);
    expect(await native.resolveDisplayMediaRequest(request())).toEqual({});
    await native.selectScreenSource(7, { sourceId: "screen:portal", systemAudioRequested: false });
    getSources.mockRejectedValueOnce(new Error("portal unavailable"));
    await expect(native.resolveDisplayMediaRequest(request())).rejects.toThrow(
      "portal unavailable",
    );
    expect(await native.resolveDisplayMediaRequest(request())).toEqual({});
  });
  it("preserves explicit X11 and non-Linux routing", () => {
    expect(usesWaylandPortal("linux", { XDG_SESSION_TYPE: "wayland" }, "")).toBe(true);
    expect(usesWaylandPortal("linux", { WAYLAND_DISPLAY: "wayland-1" }, "")).toBe(true);
    expect(usesWaylandPortal("linux", { XDG_SESSION_TYPE: "wayland" }, "x11")).toBe(false);
    expect(usesWaylandPortal("win32", { WAYLAND_DISPLAY: "wayland-1" }, "")).toBe(false);
    expect(usesWaylandPortal("linux", {}, "")).toBe(false);
  });
});
