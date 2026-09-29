import { describe, expect, it, vi } from "vitest";

import {
  DesktopLifecycleController,
  type DesktopWindowLike,
} from "../../src/main/desktop-lifecycle";

function createWindow(minimized = false) {
  let isMinimized = minimized;
  const window: DesktopWindowLike = {
    focus: vi.fn(),
    hide: vi.fn(),
    isMinimized: () => isMinimized,
    restore: vi.fn(() => {
      isMinimized = false;
    }),
    show: vi.fn(),
  };
  return window;
}

function createLifecycle(
  options: { closeToTray: boolean; trayAvailable: boolean },
  beforeHide: () => Promise<boolean> = vi.fn(async () => true),
) {
  const cleanup = vi.fn();
  const quitApp = vi.fn();
  const lifecycle = new DesktopLifecycleController({
    closeToTrayEnabled: () => options.closeToTray,
    trayAvailable: () => options.trayAvailable,
    beforeHide,
    cleanup,
    quitApp,
  });
  return { lifecycle, beforeHide, cleanup, quitApp };
}

describe("desktop lifecycle", () => {
  it.each([
    { closeToTray: false, trayAvailable: true },
    { closeToTray: true, trayAvailable: false },
  ])("allows a normal close when tray mode is unavailable: %o", async (options) => {
    const { lifecycle } = createLifecycle(options);
    const window = createWindow();
    const event = { preventDefault: vi.fn() };

    await lifecycle.handleWindowClose(event, window);

    expect(event.preventDefault).not.toHaveBeenCalled();
    expect(window.hide).not.toHaveBeenCalled();
  });

  it("waits for microphone gate release before hiding to tray", async () => {
    let acknowledge!: (released: boolean) => void;
    const beforeHide = vi.fn(() => new Promise<boolean>((resolve) => (acknowledge = resolve)));
    const { lifecycle } = createLifecycle({ closeToTray: true, trayAvailable: true }, beforeHide);
    const window = createWindow();
    const event = { preventDefault: vi.fn() };

    const closing = lifecycle.handleWindowClose(event, window);

    expect(event.preventDefault).toHaveBeenCalledOnce();
    expect(beforeHide).toHaveBeenCalledOnce();
    expect(window.hide).not.toHaveBeenCalled();
    acknowledge(true);
    await closing;
    expect(window.hide).toHaveBeenCalledOnce();
  });

  it("keeps the window visible if microphone gate release is not acknowledged", async () => {
    const { lifecycle } = createLifecycle(
      { closeToTray: true, trayAvailable: true },
      vi.fn(async () => false),
    );
    const window = createWindow();

    await lifecycle.handleWindowClose({ preventDefault: vi.fn() }, window);

    expect(window.hide).not.toHaveBeenCalled();
    expect(window.show).toHaveBeenCalledOnce();
    expect(window.focus).toHaveBeenCalledOnce();
  });

  it("does not override an explicit quit while a tray close is waiting for release", async () => {
    let acknowledge!: (released: boolean) => void;
    const { lifecycle, cleanup } = createLifecycle(
      { closeToTray: true, trayAvailable: true },
      () => new Promise<boolean>((resolve) => (acknowledge = resolve)),
    );
    const window = createWindow();
    const closing = lifecycle.handleWindowClose({ preventDefault: vi.fn() }, window);

    lifecycle.beforeQuit();
    acknowledge(true);
    await closing;

    expect(cleanup).toHaveBeenCalledOnce();
    expect(window.hide).not.toHaveBeenCalled();
    expect(window.show).not.toHaveBeenCalled();
    expect(window.focus).not.toHaveBeenCalled();
  });

  it("hides and prevents close only when tray mode is enabled and available", async () => {
    const { lifecycle, beforeHide, cleanup } = createLifecycle({
      closeToTray: true,
      trayAvailable: true,
    });
    const window = createWindow();
    const event = { preventDefault: vi.fn() };

    await lifecycle.handleWindowClose(event, window);

    expect(event.preventDefault).toHaveBeenCalledOnce();
    expect(beforeHide).toHaveBeenCalledOnce();
    expect(window.hide).toHaveBeenCalledOnce();
    expect(cleanup).not.toHaveBeenCalled();
  });

  it("restores, shows, and focuses the existing window on each open request", () => {
    const { lifecycle } = createLifecycle({ closeToTray: true, trayAvailable: true });
    const window = createWindow(true);

    lifecycle.openWindow(window);
    lifecycle.openWindow(window);

    expect(window.restore).toHaveBeenCalledOnce();
    expect(window.show).toHaveBeenCalledTimes(2);
    expect(window.focus).toHaveBeenCalledTimes(2);
  });

  it("marks explicit quit before cleanup and never intercepts the closing window", async () => {
    const { lifecycle, beforeHide, cleanup, quitApp } = createLifecycle({
      closeToTray: true,
      trayAvailable: true,
    });
    const window = createWindow();
    const event = { preventDefault: vi.fn() };

    lifecycle.quit();
    lifecycle.beforeQuit();
    await lifecycle.handleWindowClose(event, window);

    expect(lifecycle.isQuitting).toBe(true);
    expect(cleanup).toHaveBeenCalledOnce();
    expect(quitApp).toHaveBeenCalledOnce();
    expect(beforeHide).not.toHaveBeenCalled();
    expect(event.preventDefault).not.toHaveBeenCalled();
    expect(window.hide).not.toHaveBeenCalled();
  });

  it("marks an OS before-quit as quitting and cleans up only once", () => {
    const { lifecycle, cleanup, quitApp } = createLifecycle({
      closeToTray: true,
      trayAvailable: true,
    });

    lifecycle.beforeQuit();
    lifecycle.beforeQuit();

    expect(lifecycle.isQuitting).toBe(true);
    expect(cleanup).toHaveBeenCalledOnce();
    expect(quitApp).not.toHaveBeenCalled();
  });
});
