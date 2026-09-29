export interface DesktopWindowLike {
  focus(this: void): void;
  hide(this: void): void;
  isMinimized(this: void): boolean;
  restore(this: void): void;
  show(this: void): void;
}

export interface WindowCloseEventLike {
  preventDefault(): void;
}

export interface DesktopLifecycleOptions {
  closeToTrayEnabled(): boolean;
  trayAvailable(): boolean;
  beforeHide(): Promise<boolean>;
  cleanup(): void;
  quitApp(): void;
}

export class DesktopLifecycleController {
  private quitting = false;
  private readonly pendingWindows = new WeakSet<DesktopWindowLike>();

  public constructor(private readonly options: DesktopLifecycleOptions) {}

  public get isQuitting(): boolean {
    return this.quitting;
  }

  public async handleWindowClose(
    event: WindowCloseEventLike,
    window: DesktopWindowLike,
  ): Promise<void> {
    if (this.quitting || !this.options.closeToTrayEnabled() || !this.options.trayAvailable())
      return;
    event.preventDefault();
    if (this.pendingWindows.has(window)) return;
    this.pendingWindows.add(window);
    try {
      const released = await this.options.beforeHide();
      if (this.quitting) return;
      if (released) window.hide();
      else {
        window.show();
        window.focus();
      }
    } catch {
      if (!this.quitting) {
        window.show();
        window.focus();
      }
    } finally {
      this.pendingWindows.delete(window);
    }
  }

  public openWindow(window: DesktopWindowLike): void {
    if (window.isMinimized()) window.restore();
    window.show();
    window.focus();
  }

  public beforeQuit(): void {
    if (this.quitting) return;
    this.quitting = true;
    this.options.cleanup();
  }

  public quit(): void {
    this.beforeQuit();
    this.options.quitApp();
  }
}
