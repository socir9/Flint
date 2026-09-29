import path from "node:path";

export interface TrayImageLike {
  isEmpty(): boolean;
}

export interface NativeTrayRuntimeOptions<TImage extends TrayImageLike, TMenu, TTray> {
  platform: NodeJS.Platform;
  isPackaged: boolean;
  appPath: string;
  resourcesPath: string;
  createImage(iconPath: string): TImage;
  createTray(image: TImage, platform: NodeJS.Platform): TTray;
  buildContextMenu(): TMenu;
  openWindow: () => void;
  setToolTip(tray: TTray, toolTip: string): void;
  setOpenHandlers(tray: TTray, openWindow: () => void): void;
  setContextMenu(tray: TTray, menu: TMenu): void;
  destroyTray(tray: TTray): void;
  onUnavailable(error: Error): void;
}

export function resolveTrayIconPath(options: {
  platform: NodeJS.Platform;
  isPackaged: boolean;
  appPath: string;
  resourcesPath: string;
}): string {
  const join = (...segments: string[]) =>
    options.platform === "win32" ? path.win32.join(...segments) : path.posix.join(...segments);
  return options.isPackaged
    ? join(options.resourcesPath, "tray-icon.png")
    : join(options.appPath, "build", "icons", "16x16.png");
}

function asError(error: unknown): Error {
  return error instanceof Error ? error : new Error(String(error));
}

export function initializeNativeTray<TImage extends TrayImageLike, TMenu, TTray>(
  options: NativeTrayRuntimeOptions<TImage, TMenu, TTray>,
): TTray | null {
  const iconPath = resolveTrayIconPath(options);
  let candidate: TTray | undefined;
  try {
    const image = options.createImage(iconPath);
    if (image.isEmpty()) {
      options.onUnavailable(new Error(`Tray icon is unavailable: ${iconPath}`));
      return null;
    }
    candidate = options.createTray(image, options.platform);
    options.setToolTip(candidate, "OrbitChat");
    options.setOpenHandlers(candidate, options.openWindow);
    options.setContextMenu(candidate, options.buildContextMenu());
    return candidate;
  } catch (error) {
    if (candidate !== undefined) {
      try {
        options.destroyTray(candidate);
      } catch (cleanupError) {
        options.onUnavailable(asError(cleanupError));
      }
    }
    options.onUnavailable(asError(error));
    return null;
  }
}
