import type { OrbitChatPlatformApi } from "../../shared/ipc";
import type { UpdateState } from "../../shared/update";

const browserUpdateState: UpdateState = {
  status: "failed",
  currentVersion: "0.1.0",
  distribution: "development",
  lastCheckedAt: null,
  errorCode: "source-unavailable",
  message: "Updates are available only in a packaged desktop installation.",
  retryable: false,
};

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
  getUpdateState: async () => browserUpdateState,
  checkForUpdates: async () => browserUpdateState,
  downloadUpdate: async () => browserUpdateState,
  applyUpdate: async () => browserUpdateState,
  cancelUpdate: async () => undefined,
  onUpdateState: () => () => undefined,
};

export function platformApi(): OrbitChatPlatformApi {
  return window.orbitChat ?? browserFallback;
}
