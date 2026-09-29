import type { OrbitChatPlatformApi } from "../../shared/ipc";

const browserFallback: OrbitChatPlatformApi = {
  getAppInfo: async () => ({
    name: "OrbitChat",
    version: "0.1.0",
    platform: "linux",
    testMode: true,
  }),
  getSessionStatus: async () => ({ hasPersistentSession: false, protectedStorageAvailable: false }),
  clearSession: async () => undefined,
  getDesktopPreferences: async () => ({ closeToTray: false, trayAvailable: false }),
  setCloseToTray: async () => ({ closeToTray: false, trayAvailable: false }),
  setDesktopState: async () => undefined,
  onDesktopAction: () => () => undefined,
  onWindowBlur: () => () => undefined,
  pickFiles: async () => [],
  readFileChunk: async () => new Uint8Array(),
  saveFile: async () => ({ status: "saved" }),
  showNotification: async () => false,
  setUnreadBadge: async () => false,
  onNotificationClick: () => () => undefined,
  listScreenSources: async () => [],
  selectScreenSource: async () => false,
  openExternal: async () => false,
};

export function platformApi(): OrbitChatPlatformApi {
  return window.orbitChat ?? browserFallback;
}
