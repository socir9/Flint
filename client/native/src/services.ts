import { ApiClient } from "../../src/renderer/services/api/ApiClient";
import { RealtimeClient } from "../../src/renderer/services/realtime/RealtimeClient";
import { nativeServiceConfig } from "./config";
import type { OrbitChatPlatformApi } from "../../src/shared/ipc";
import type { UpdateState } from "../../src/shared/update";
import { SessionTransport, systemSecretStore, type SecretStore } from "./session";
import { NativeFiles } from "./files";

const unavailable = async (): Promise<never> => {
  throw new Error("This native platform operation is not implemented yet.");
};

export async function createNativeServices() {
  const { baseUrl } = nativeServiceConfig();
  let store: SecretStore;
  try {
    store = await systemSecretStore(baseUrl);
  } catch {
    store = { read: unavailable, write: unavailable, clear: unavailable };
  }
  const transport = new SessionTransport(baseUrl, store);
  const files = new NativeFiles();
  await transport.restore();
  const update: UpdateState = {
    status: "failed",
    currentVersion: "0.1.0",
    distribution: "development",
    lastCheckedAt: null,
    errorCode: "source-unavailable",
    message: "Native update packaging has not been configured.",
    retryable: false,
  };
  const platform: OrbitChatPlatformApi = {
    getAppInfo: async () => ({
      name: "OrbitChat",
      version: "0.1.0",
      platform: process.platform === "win32" ? "win32" : "linux",
      testMode: false,
    }),
    getSessionStatus: async () => ({
      hasPersistentSession: transport.hasPersistentSession,
      protectedStorageAvailable: !transport.persistenceError,
    }),
    clearSession: async () => {
      files.clear();
      await transport.clear();
    },
    getDesktopPreferences: async () => ({ closeToTray: false, trayAvailable: false }),
    setCloseToTray: unavailable,
    setDesktopState: async () => undefined,
    onDesktopAction: () => () => undefined,
    pickFiles: (request) => files.pickFiles(request),
    readFileChunk: (request) => files.readFileChunk(request),
    saveFile: (request) => files.saveFile(request),
    showNotification: async () => false,
    listScreenSources: unavailable,
    selectScreenSource: unavailable,
    openExternal: unavailable,
    getUpdateState: async () => update,
    checkForUpdates: async () => update,
    downloadUpdate: unavailable,
    applyUpdate: unavailable,
    cancelUpdate: async () => undefined,
    onUpdateState: () => () => undefined,
  };
  const api = new ApiClient({
    baseUrl,
    platform,
    fetchImplementation: transport.fetch,
    uploadImplementation: async (prepared, blob, filename, progress, signal) => {
      const form = new FormData();
      for (const [key, value] of Object.entries(prepared.upload_fields)) form.append(key, value);
      form.append("file", blob, filename);
      // Storage requests deliberately do not use the API cookie transport.
      const response = await fetch(prepared.upload_url, {
        method: prepared.upload_method,
        body: form,
        signal,
        redirect: "error",
      });
      if (!response.ok) throw new Error(`Object storage rejected the upload (${response.status}).`);
      progress(0.95);
    },
  });
  const realtime = new RealtimeClient({
    url: api.realtimeUrl(),
    token: () => api.realtimeToken(),
    targetKind: (id) => api.realtimeTargetKind(id),
    normalizeEvent: (event) => api.normalizeRealtimeEvent(event),
    scheduler: {
      setTimeout,
      clearTimeout: (id) => clearTimeout(id as ReturnType<typeof setTimeout>),
    },
    connectivity: { isOnline: () => true, subscribe: () => () => undefined },
  });
  return { api, realtime, transport, platform };
}
