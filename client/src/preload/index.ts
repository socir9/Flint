import { contextBridge, ipcRenderer } from "electron";

import {
  externalOpenRequestSchema,
  filePickerRequestSchema,
  ipcChannels,
  gpuDiagnosticsSchema,
  notificationRequestSchema,
  notificationTargetSchema,
  unreadBadgeSchema,
  type NotificationTarget,
  readFileChunkRequestSchema,
  saveFileRequestSchema,
  screenSelectionRequestSchema,
  screenSourceRequestSchema,
  type AppInfo,
  type ExternalOpenRequest,
  type FilePickerRequest,
  type NotificationRequest,
  type OrbitChatPlatformApi,
  type PickedFile,
  type ReadFileChunkRequest,
  type SaveFileRequest,
  type SavedFileResult,
  type ScreenSelectionRequest,
  type ScreenSourceRequest,
  type ScreenSourceSummary,
  type SessionStatus,
} from "../shared/ipc.js";
import { parsePayload } from "../shared/validation.js";

const api: OrbitChatPlatformApi = Object.freeze({
  setUnreadBadge: (count: number) =>
    ipcRenderer.invoke(
      ipcChannels.unreadBadge,
      parsePayload(unreadBadgeSchema, { count }),
    ) as Promise<boolean>,
  onNotificationClick: (listener: (target: NotificationTarget) => void) => {
    const handler = (_event: unknown, payload: unknown) => {
      const parsed = notificationTargetSchema.safeParse(payload);
      if (parsed.success) listener(parsed.data);
    };
    ipcRenderer.on(ipcChannels.notificationClicked, handler);
    return () => {
      ipcRenderer.removeListener(ipcChannels.notificationClicked, handler);
    };
  },
  getGpuDiagnostics: async () =>
    gpuDiagnosticsSchema.parse(await ipcRenderer.invoke(ipcChannels.gpuDiagnostics, {})),
  getAppInfo: () => ipcRenderer.invoke(ipcChannels.appInfo, {}) as Promise<AppInfo>,
  getSessionStatus: () =>
    ipcRenderer.invoke(ipcChannels.sessionStatus, {}) as Promise<SessionStatus>,
  clearSession: () => ipcRenderer.invoke(ipcChannels.sessionClear, {}) as Promise<void>,
  pickFiles: (request: FilePickerRequest) =>
    ipcRenderer.invoke(
      ipcChannels.filesPick,
      parsePayload(filePickerRequestSchema, request),
    ) as Promise<PickedFile[]>,
  readFileChunk: (request: ReadFileChunkRequest) =>
    ipcRenderer.invoke(
      ipcChannels.filesReadChunk,
      parsePayload(readFileChunkRequestSchema, request),
    ) as Promise<Uint8Array>,
  saveFile: (request: SaveFileRequest) =>
    ipcRenderer.invoke(
      ipcChannels.filesSave,
      parsePayload(saveFileRequestSchema, request),
    ) as Promise<SavedFileResult>,
  showNotification: (request: NotificationRequest) =>
    ipcRenderer.invoke(
      ipcChannels.notificationShow,
      parsePayload(notificationRequestSchema, request),
    ) as Promise<boolean>,
  listScreenSources: (request: ScreenSourceRequest) =>
    ipcRenderer.invoke(
      ipcChannels.screenListSources,
      parsePayload(screenSourceRequestSchema, request),
    ) as Promise<ScreenSourceSummary[]>,
  selectScreenSource: (request: ScreenSelectionRequest) =>
    ipcRenderer.invoke(
      ipcChannels.screenSelectSource,
      parsePayload(screenSelectionRequestSchema, request),
    ) as Promise<boolean>,
  openExternal: (request: ExternalOpenRequest) =>
    ipcRenderer.invoke(
      ipcChannels.externalOpen,
      parsePayload(externalOpenRequestSchema, request),
    ) as Promise<boolean>,
});

contextBridge.exposeInMainWorld("orbitChat", api);
