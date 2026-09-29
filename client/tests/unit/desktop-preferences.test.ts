import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";

import { DesktopPreferencesStore } from "../../src/main/desktop-preferences";
import {
  createDesktopTrayMenu,
  type DesktopTrayAction,
  type DesktopTrayState,
} from "../../src/main/desktop-tray-menu";

const temporaryDirectories: string[] = [];

afterEach(async () => {
  await Promise.all(
    temporaryDirectories
      .splice(0)
      .map((directory) => rm(directory, { recursive: true, force: true })),
  );
});

async function createTemporaryStore() {
  const directory = await mkdtemp(path.join(tmpdir(), "orbitchat-desktop-"));
  temporaryDirectories.push(directory);
  return {
    directory,
    store: new DesktopPreferencesStore(path.join(directory, "desktop-preferences.json")),
  };
}

describe("desktop preferences", () => {
  it("defaults to normal close and persists close-to-tray across store instances", async () => {
    const { directory, store } = await createTemporaryStore();
    await store.load();
    expect(store.snapshot(true)).toEqual({ closeToTray: false, trayAvailable: true });

    await expect(store.setCloseToTray(true, true)).resolves.toEqual({
      closeToTray: true,
      trayAvailable: true,
    });
    expect(await readFile(path.join(directory, "desktop-preferences.json"), "utf8")).toBe(
      '{"closeToTray":true}',
    );

    const restarted = new DesktopPreferencesStore(path.join(directory, "desktop-preferences.json"));
    await restarted.load();
    expect(restarted.getCloseToTray()).toBe(true);
  });

  it("uses the safe default for malformed persisted preferences", async () => {
    const { directory } = await createTemporaryStore();
    const filePath = path.join(directory, "desktop-preferences.json");
    const { writeFile } = await import("node:fs/promises");
    await writeFile(filePath, '{"closeToTray":"yes"}', "utf8");
    const store = new DesktopPreferencesStore(filePath);

    await store.load();

    expect(store.getCloseToTray()).toBe(false);
  });
});

describe("desktop tray menu", () => {
  const state: DesktopTrayState = {
    authenticated: true,
    presence: "dnd",
    callActive: true,
    microphoneEnabled: true,
    deafened: false,
  };

  it("exposes supported presence options, current selection, call mute, open, and quit", () => {
    const dispatch = vi.fn<(action: DesktopTrayAction) => void>();
    const open = vi.fn();
    const quit = vi.fn();
    const menu = createDesktopTrayMenu(state, { dispatch, open, quit });
    const presence = menu.find((item) => item.label === "Presence");
    const options = presence?.submenu as Array<{
      checked?: boolean;
      click?: () => void;
      label?: string;
    }>;

    expect(options.map((item) => item.label)).toEqual([
      "Online",
      "Idle",
      "Do not disturb",
      "Invisible",
    ]);
    expect(options.map((item) => item.checked)).toEqual([false, false, true, false]);
    options[0]?.click?.();
    expect(dispatch).toHaveBeenCalledWith({ type: "set-presence", status: "online" });
    expect(menu.map((item) => item.label)).toContain("Mute microphone");
    menu
      .find((item) => item.label === "Mute microphone")
      ?.click?.(undefined as never, undefined, undefined as never);
    expect(dispatch).toHaveBeenCalledWith({ type: "toggle-microphone" });
    expect(menu.at(-1)?.label).toBe("Quit OrbitChat");
    menu[0]?.click?.(undefined as never, undefined, undefined as never);
    menu.at(-1)?.click?.(undefined as never, undefined, undefined as never);
    expect(open).toHaveBeenCalledOnce();
    expect(quit).toHaveBeenCalledOnce();
  });

  it("disables account and call actions after logout", () => {
    const menu = createDesktopTrayMenu(
      { ...state, authenticated: false, callActive: false, microphoneEnabled: false },
      { dispatch: vi.fn(), open: vi.fn(), quit: vi.fn() },
    );

    expect(menu.find((item) => item.label === "Presence")?.enabled).toBe(false);
    expect(menu.find((item) => item.label === "Unmute microphone")?.enabled).toBe(false);
  });

  it("shows an enabled unmute action only for an authenticated active call", () => {
    const dispatch = vi.fn<(action: DesktopTrayAction) => void>();
    const menu = createDesktopTrayMenu(
      { ...state, microphoneEnabled: false, deafened: false },
      { dispatch, open: vi.fn(), quit: vi.fn() },
    );
    const unmute = menu.find((item) => item.label === "Unmute microphone");

    expect(unmute?.enabled).toBe(true);
    unmute?.click?.(undefined as never, undefined, undefined as never);
    expect(dispatch).toHaveBeenCalledWith({ type: "toggle-microphone" });

    const endedCallMenu = createDesktopTrayMenu(
      { ...state, callActive: false, microphoneEnabled: false, deafened: false },
      { dispatch: vi.fn(), open: vi.fn(), quit: vi.fn() },
    );
    expect(endedCallMenu.find((item) => item.label === "Unmute microphone")?.enabled).toBe(false);
  });

  it.each([
    { presence: "online", label: "Online" },
    { presence: "idle", label: "Idle" },
    { presence: "dnd", label: "Do not disturb" },
    { presence: "invisible", label: "Invisible" },
  ] as const)("checks only the current $label presence", ({ presence, label }) => {
    const menu = createDesktopTrayMenu(
      { ...state, presence },
      { dispatch: vi.fn(), open: vi.fn(), quit: vi.fn() },
    );
    const options = menu.find((item) => item.label === "Presence")?.submenu as Array<{
      checked?: boolean;
      label?: string;
    }>;

    expect(options.filter((item) => item.checked)).toHaveLength(1);
    expect(options.find((item) => item.checked)?.label).toBe(label);
  });

  it("does not offer to unmute while deafened", () => {
    const menu = createDesktopTrayMenu(
      { ...state, deafened: true, microphoneEnabled: false },
      { dispatch: vi.fn(), open: vi.fn(), quit: vi.fn() },
    );

    expect(menu.find((item) => item.label === "Microphone disabled by deafen")?.enabled).toBe(
      false,
    );
  });
});
