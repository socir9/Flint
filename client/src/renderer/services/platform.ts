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
