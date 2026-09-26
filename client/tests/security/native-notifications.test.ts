import { EventEmitter } from "node:events";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { NativeServices } from "../../src/main/native-services";
import { badgeBitmap } from "../../src/main/badge";
import { notificationTargetSchema, unreadBadgeSchema } from "../../src/shared/ipc";

const native = vi.hoisted(() => ({
  supported: true,
  owner: {
    isDestroyed: vi.fn(() => false),
    isFocused: vi.fn(() => false),
    isMinimized: vi.fn(() => true),
    restore: vi.fn(),
    show: vi.fn(),
    focus: vi.fn(),
    setTitle: vi.fn(),
    setOverlayIcon: vi.fn(),
    webContents: { send: vi.fn() },
  },
  instances: [] as (EventEmitter & {
    show: ReturnType<typeof vi.fn>;
    close: ReturnType<typeof vi.fn>;
  })[],
  badge: vi.fn(() => false),
}));
vi.mock("electron", () => ({
  Notification: class extends EventEmitter {
    static isSupported() {
      return native.supported;
    }
    show = vi.fn();
    close = vi.fn(() => this.emit("close"));
    constructor() {
      super();
      native.instances.push(this);
    }
  },
  BrowserWindow: { fromWebContents: () => native.owner },
  webContents: { fromId: () => ({}) },
  app: { setBadgeCount: native.badge },
  nativeImage: { createFromBitmap: vi.fn(() => ({})) },
  desktopCapturer: {},
  dialog: {},
  shell: {},
}));

const target = { userId: "alice", scopeId: "direct", messageId: "message" };
describe("native notification boundary", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    native.instances.length = 0;
    native.supported = true;
    native.owner.isFocused.mockReturnValue(false);
    native.owner.isDestroyed.mockReturnValue(false);
  });
  it("suppresses native effects in test mode, unsupported environments and focused windows", async () => {
    expect(
      await new NativeServices(true).showNotification(
        { title: "OrbitChat", body: "New message", target },
        1,
      ),
    ).toBe(false);
    native.supported = false;
    expect(
      await new NativeServices(false).showNotification(
        { title: "OrbitChat", body: "New message", target },
        1,
      ),
    ).toBe(false);
    native.supported = true;
    native.owner.isFocused.mockReturnValue(true);
    expect(
      await new NativeServices(false).showNotification(
        { title: "OrbitChat", body: "New message", target },
        1,
      ),
    ).toBe(false);
    expect(native.instances).toHaveLength(0);
  });
  it("deduplicates, restores and targets the sending window, and clears notifications on logout", async () => {
    const service = new NativeServices(false);
    const request = { title: "OrbitChat", body: "New message", target };
    expect(await service.showNotification(request, 1)).toBe(true);
    expect(await service.showNotification(request, 1)).toBe(false);
    native.instances[0]!.emit("click");
    expect(native.owner.restore).toHaveBeenCalledOnce();
    expect(native.owner.focus).toHaveBeenCalledOnce();
    expect(native.owner.webContents.send).toHaveBeenCalledWith("notification:clicked", target);
    service.clearNotifications();
    expect(native.instances[0]!.close).toHaveBeenCalledOnce();
  });
  it("validates badge counts and notification navigation payloads", () => {
    expect(unreadBadgeSchema.safeParse({ count: -1 }).success).toBe(false);
    expect(unreadBadgeSchema.safeParse({ count: 1.5 }).success).toBe(false);
    expect(notificationTargetSchema.safeParse({ ...target, scopeId: "../settings" }).success).toBe(
      false,
    );
    expect(
      notificationTargetSchema.safeParse({ ...target, url: "https://example.com" }).success,
    ).toBe(false);
    expect(badgeBitmap(99)).toHaveLength(4096);
    expect(badgeBitmap(100)).toEqual(badgeBitmap(99));
    expect(badgeBitmap(1)).not.toEqual(badgeBitmap(2));
  });
  it("keeps a title fallback without touching host badges in test mode", async () => {
    expect(await new NativeServices(true).setUnreadBadge(12, 1)).toBe(false);
    expect(native.owner.setTitle).toHaveBeenCalledWith("(12) OrbitChat");
    expect(native.badge).not.toHaveBeenCalled();
    expect(native.owner.setOverlayIcon).not.toHaveBeenCalled();
  });
  it("uses the platform badge API and clears the count without claiming unsupported success", async () => {
    const service = new NativeServices(false);
    const supported = await service.setUnreadBadge(12, 1);
    if (process.platform === "win32") {
      expect(supported).toBe(true);
      expect(native.owner.setOverlayIcon).toHaveBeenCalledWith({}, "12 unread messages");
      await service.setUnreadBadge(0, 1);
      expect(native.owner.setOverlayIcon).toHaveBeenLastCalledWith(null, "0 unread messages");
    } else {
      expect(supported).toBe(false);
      expect(native.badge).toHaveBeenCalledWith(12);
      await service.setUnreadBadge(0, 1);
      expect(native.badge).toHaveBeenLastCalledWith(0);
    }
    expect(native.owner.setTitle).toHaveBeenLastCalledWith("OrbitChat");
  });
});
