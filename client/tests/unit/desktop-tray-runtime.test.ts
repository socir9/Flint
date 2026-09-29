import { existsSync, readFileSync } from "node:fs";
import path from "node:path";

import { load } from "js-yaml";
import { afterEach, describe, expect, it, vi } from "vitest";

import { DesktopLifecycleController } from "../../src/main/desktop-lifecycle";
import { createDesktopTrayMenu, type DesktopTrayState } from "../../src/main/desktop-tray-menu";
import { initializeNativeTray, resolveTrayIconPath } from "../../src/main/desktop-tray-runtime";

const trayState: DesktopTrayState = {
  authenticated: true,
  presence: "dnd",
  callActive: true,
  microphoneEnabled: true,
  deafened: false,
};

interface FakeTrayImage {
  isEmpty(): boolean;
}

interface FakeTray {
  destroy(): void;
  on(event: string, handler: () => void): void;
  setContextMenu(menu: object): void;
  setToolTip(toolTip: string): void;
}

interface ExtraResource {
  from: string;
  to: string;
}

function isExtraResources(value: unknown): value is ExtraResource[] {
  if (!Array.isArray(value)) return false;
  return (value as unknown[]).every(
    (entry: unknown) =>
      typeof entry === "object" &&
      entry !== null &&
      "from" in entry &&
      typeof entry.from === "string" &&
      "to" in entry &&
      typeof entry.to === "string",
  );
}

describe("native tray runtime", () => {
  afterEach(() => vi.restoreAllMocks());

  it.each(["win32", "linux"] as const)(
    "selects Electron Tray and builds the production menu on %s",
    (platform) => {
      const open = vi.fn();
      const dispatch = vi.fn();
      const quit = vi.fn();
      const template = createDesktopTrayMenu(trayState, { open, dispatch, quit });
      const nativeMenu = { platform };
      const image: FakeTrayImage = { isEmpty: vi.fn(() => false) };
      const handlers = new Map<string, () => void>();
      const setToolTip = vi.fn();
      const setContextMenu = vi.fn();
      const tray: FakeTray = {
        setToolTip,
        on: vi.fn((event: string, handler: () => void) => handlers.set(event, handler)),
        setContextMenu,
        destroy: vi.fn(),
      };
      const createImage = vi.fn(() => image);
      const createTray = vi.fn(() => tray);
      const buildFromTemplate = vi.fn((items: typeof template) => {
        expect(items).toBe(template);
        return nativeMenu;
      });

      const actualTray = initializeNativeTray<FakeTrayImage, object, FakeTray>({
        platform,
        isPackaged: true,
        appPath: platform === "win32" ? "C:\\work\\client" : "/work/client",
        resourcesPath: platform === "win32" ? "C:\\app\\resources" : "/opt/orbitchat/resources",
        createImage,
        createTray: (trayImage, selectedPlatform) => {
          expect(trayImage).toBe(image);
          expect(selectedPlatform).toBe(platform);
          return createTray();
        },
        buildContextMenu: () => buildFromTemplate(template),
        openWindow: open,
        setToolTip: (nativeTray, toolTip) => nativeTray.setToolTip(toolTip),
        setOpenHandlers: (nativeTray, openWindow) => {
          nativeTray.on("click", openWindow);
          nativeTray.on("double-click", openWindow);
        },
        setContextMenu: (nativeTray, menu) => nativeTray.setContextMenu(menu),
        destroyTray: (nativeTray) => nativeTray.destroy(),
        onUnavailable: vi.fn(),
      });

      expect(
        resolveTrayIconPath({
          platform,
          isPackaged: true,
          appPath: platform === "win32" ? "C:\\work\\client" : "/work/client",
          resourcesPath: platform === "win32" ? "C:\\app\\resources" : "/opt/orbitchat/resources",
        }),
      ).toBe(
        platform === "win32"
          ? "C:\\app\\resources\\tray-icon.png"
          : "/opt/orbitchat/resources/tray-icon.png",
      );
      expect(createImage).toHaveBeenCalledWith(
        platform === "win32"
          ? "C:\\app\\resources\\tray-icon.png"
          : "/opt/orbitchat/resources/tray-icon.png",
      );
      expect(createTray).toHaveBeenCalledOnce();
      expect(actualTray).toBe(tray);
      expect(setToolTip.mock.calls).toEqual([["OrbitChat"]]);
      expect(setContextMenu.mock.calls).toEqual([[nativeMenu]]);
      expect([...handlers.keys()]).toEqual(["click", "double-click"]);
      const clickHandler = handlers.get("click");
      const doubleClickHandler = handlers.get("double-click");
      clickHandler?.();
      doubleClickHandler?.();
      expect(open).toHaveBeenCalledTimes(2);
    },
  );

  it.each(["win32", "linux"] as const)(
    "uses the development icon and a failed %s tray does not intercept window close",
    async (platform) => {
      const appPath = platform === "win32" ? "C:\\work\\client" : "/work/client";
      expect(resolveTrayIconPath({ platform, isPackaged: false, appPath, resourcesPath: "" })).toBe(
        platform === "win32"
          ? "C:\\work\\client\\build\\icons\\16x16.png"
          : "/work/client/build/icons/16x16.png",
      );
      const onUnavailable = vi.fn();
      const destroyTray = vi.fn();
      const nativeTray = initializeNativeTray<FakeTrayImage, object, FakeTray>({
        platform,
        isPackaged: true,
        appPath,
        resourcesPath: platform === "win32" ? "C:\\app\\resources" : "/opt/resources",
        createImage: () => ({ isEmpty: () => false }),
        createTray: () => {
          throw new Error("system tray service unavailable");
        },
        buildContextMenu: () => ({}),
        openWindow: vi.fn(),
        setToolTip: (tray, toolTip) => tray.setToolTip(toolTip),
        setOpenHandlers: vi.fn(),
        setContextMenu: (tray, menu) => tray.setContextMenu(menu),
        destroyTray,
        onUnavailable,
      });

      expect(nativeTray).toBeNull();
      expect(onUnavailable).toHaveBeenCalledWith(
        expect.objectContaining({ message: "system tray service unavailable" }),
      );
      expect(destroyTray).not.toHaveBeenCalled();

      const event = { preventDefault: vi.fn() };
      const window = {
        focus: vi.fn(),
        hide: vi.fn(),
        isMinimized: vi.fn(() => false),
        restore: vi.fn(),
        show: vi.fn(),
      };
      const lifecycle = new DesktopLifecycleController({
        closeToTrayEnabled: () => true,
        trayAvailable: () => nativeTray !== null,
        beforeHide: vi.fn(async () => true),
        cleanup: vi.fn(),
        quitApp: vi.fn(),
      });
      await lifecycle.handleWindowClose(event, window);
      expect(event.preventDefault).not.toHaveBeenCalled();
      expect(window.hide).not.toHaveBeenCalled();
    },
  );

  it("destroys a constructed tray if native menu initialization fails", () => {
    const destroyTray = vi.fn();
    const candidate: FakeTray = {
      setToolTip: vi.fn(),
      setContextMenu: vi.fn(),
      on: vi.fn(),
      destroy: destroyTray,
    };
    const onUnavailable = vi.fn();
    const tray = initializeNativeTray<FakeTrayImage, object, FakeTray>({
      platform: "linux",
      isPackaged: true,
      appPath: "/work/client",
      resourcesPath: "/opt/resources",
      createImage: () => ({ isEmpty: () => false }),
      createTray: () => candidate,
      buildContextMenu: () => {
        throw new Error("menu service unavailable");
      },
      openWindow: vi.fn(),
      setToolTip: (nativeTray, toolTip) => nativeTray.setToolTip(toolTip),
      setOpenHandlers: vi.fn(),
      setContextMenu: (nativeTray, menu) => nativeTray.setContextMenu(menu),
      destroyTray: (nativeTray) => nativeTray.destroy(),
      onUnavailable,
    });

    expect(tray).toBeNull();
    expect(destroyTray).toHaveBeenCalledOnce();
    expect(onUnavailable).toHaveBeenCalledWith(
      expect.objectContaining({ message: "menu service unavailable" }),
    );
  });

  it("packages a non-empty tray icon outside app.asar for Windows and Linux", () => {
    const iconPath = path.resolve(import.meta.dirname, "../../build/icons/16x16.png");
    const builderPath = path.resolve(import.meta.dirname, "../../electron-builder.yml");
    const builder: unknown = load(readFileSync(builderPath, "utf8"));

    if (
      typeof builder !== "object" ||
      builder === null ||
      !("extraResources" in builder) ||
      !isExtraResources(builder.extraResources)
    ) {
      throw new Error("electron-builder extraResources configuration is missing");
    }

    expect(existsSync(iconPath)).toBe(true);
    expect(readFileSync(iconPath).byteLength).toBeGreaterThan(0);
    expect(builder.extraResources).toContainEqual({
      from: "build/icons/16x16.png",
      to: "tray-icon.png",
    });
    for (const platform of ["win32", "linux"] as const) {
      expect(
        resolveTrayIconPath({
          platform,
          isPackaged: true,
          appPath: platform === "win32" ? "C:\\app" : "/app",
          resourcesPath: platform === "win32" ? "C:\\app\\resources" : "/app/resources",
        }),
      ).toMatch(/[\\/]tray-icon\.png$/u);
    }
  });

  it("provides labeled native menu commands and radio semantics with live enabled state", () => {
    const open = vi.fn();
    const dispatch = vi.fn();
    const quit = vi.fn();
    const template = createDesktopTrayMenu(trayState, { open, dispatch, quit });
    const item = (label: string) => template.find((entry) => entry.label === label)!;
    const presence = item("Presence");
    const presenceOptions = presence.submenu as Array<{
      checked?: boolean;
      click?: (...args: never[]) => void;
      label?: string;
      type?: string;
    }>;

    expect(item("Open OrbitChat").label).toBe("Open OrbitChat");
    expect(item("Open OrbitChat").role).toBeUndefined();
    expect(item("Open OrbitChat").type ?? "normal").toBe("normal");
    expect(template.filter((entry) => entry.type === "separator")).toHaveLength(2);
    expect(presence.enabled).toBe(true);
    expect(presenceOptions.map((entry) => entry.label)).toEqual([
      "Online",
      "Idle",
      "Do not disturb",
      "Invisible",
    ]);
    expect(presenceOptions.every((entry) => entry.type === "radio")).toBe(true);
    expect(presenceOptions.filter((entry) => entry.checked).map((entry) => entry.label)).toEqual([
      "Do not disturb",
    ]);
    expect(item("Mute microphone").enabled).toBe(true);
    expect(item("Mute microphone").label).toBeTruthy();
    expect(item("Quit OrbitChat").label).toBe("Quit OrbitChat");

    (item("Open OrbitChat").click as unknown as () => void)();
    (presenceOptions[2]?.click as unknown as () => void)();
    (item("Mute microphone").click as unknown as () => void)();
    (item("Quit OrbitChat").click as unknown as () => void)();
    expect(open).toHaveBeenCalledOnce();
    expect(dispatch).toHaveBeenNthCalledWith(1, { type: "set-presence", status: "dnd" });
    expect(dispatch).toHaveBeenNthCalledWith(2, { type: "toggle-microphone" });
    expect(quit).toHaveBeenCalledOnce();
    expect(
      template.filter((entry) => entry.click).every((entry) => Boolean(entry.label?.trim())),
    ).toBe(true);

    const disabledTemplate = createDesktopTrayMenu(
      { ...trayState, authenticated: false, callActive: false },
      { open: vi.fn(), dispatch: vi.fn(), quit: vi.fn() },
    );
    expect(disabledTemplate.find((entry) => entry.label === "Presence")?.enabled).toBe(false);
    expect(disabledTemplate.find((entry) => entry.label === "Mute microphone")?.enabled).toBe(
      false,
    );
  });
});
