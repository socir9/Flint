import type { IpcMain, IpcMainInvokeEvent } from "electron";

import {
  emptyPayloadSchema,
  externalOpenRequestSchema,
  filePickerRequestSchema,
  ipcChannels,
  notificationRequestSchema,
  unreadBadgeSchema,
  readFileChunkRequestSchema,
  saveFileRequestSchema,
  screenSelectionRequestSchema,
  screenSourceRequestSchema,
  type AppInfo,
  type GpuDiagnostics,
  gpuDiagnosticsSchema,
} from "../shared/ipc.js";
import { parsePayload } from "../shared/validation.js";
import type { NativeServices } from "./native-services.js";
import { assertTrustedIpcSender } from "./security.js";
import type { ProtectedTokenVault } from "./token-vault.js";

interface RegisterIpcOptions {
  ipcMain: IpcMain;
  trustedEntries: ReadonlySet<string>;
  nativeServices: NativeServices;
  tokenVault: ProtectedTokenVault;
  appInfo: AppInfo;
  getGpuDiagnostics: () => Promise<GpuDiagnostics>;
}

type Handler<T> = (event: IpcMainInvokeEvent, payload: unknown) => Promise<T> | T;

export function registerIpcHandlers(options: RegisterIpcOptions): () => void {
  const channels: string[] = [];
  const handle = <T>(channel: string, handler: Handler<T>): void => {
    channels.push(channel);
    options.ipcMain.handle(channel, async (event, payload) => {
      assertTrustedIpcSender(event, options.trustedEntries);
      return handler(event, payload);
    });
  };

  handle(ipcChannels.appInfo, (_event, payload) => {
    parsePayload(emptyPayloadSchema, payload);
    return options.appInfo;
  });
  handle(ipcChannels.gpuDiagnostics, async (_event, payload) => {
    parsePayload(emptyPayloadSchema, payload);
    return gpuDiagnosticsSchema.parse(await options.getGpuDiagnostics());
  });
  handle(ipcChannels.sessionStatus, async (_event, payload) => {
    parsePayload(emptyPayloadSchema, payload);
    return {
      hasPersistentSession: await options.tokenVault.hasToken(),
      protectedStorageAvailable: options.tokenVault.isProtectionAvailable(),
    };
  });
  handle(ipcChannels.sessionClear, async (_event, payload) => {
    parsePayload(emptyPayloadSchema, payload);
    await options.tokenVault.clear();
    options.nativeServices.clearNotifications();
  });
  handle(ipcChannels.filesPick, (_event, payload) =>
    options.nativeServices.pickFiles(parsePayload(filePickerRequestSchema, payload)),
  );
  handle(ipcChannels.filesReadChunk, (_event, payload) =>
    options.nativeServices.readFileChunk(parsePayload(readFileChunkRequestSchema, payload)),
  );
  handle(ipcChannels.filesSave, (_event, payload) =>
    options.nativeServices.saveFile(parsePayload(saveFileRequestSchema, payload)),
  );
  handle(ipcChannels.notificationShow, (event, payload) =>
    options.nativeServices.showNotification(
      parsePayload(notificationRequestSchema, payload),
      event.sender.id,
    ),
  );
  handle(ipcChannels.unreadBadge, (event, payload) =>
    options.nativeServices.setUnreadBadge(
      parsePayload(unreadBadgeSchema, payload).count,
      event.sender.id,
    ),
  );
  handle(ipcChannels.screenListSources, (_event, payload) =>
    options.nativeServices.listScreenSources(parsePayload(screenSourceRequestSchema, payload)),
  );
  handle(ipcChannels.screenSelectSource, (event, payload) =>
    options.nativeServices.selectScreenSource(
      event.sender.id,
      parsePayload(screenSelectionRequestSchema, payload),
    ),
  );
  handle(ipcChannels.externalOpen, (_event, payload) =>
    options.nativeServices.openExternal(parsePayload(externalOpenRequestSchema, payload).url),
  );

  return () => {
    channels.forEach((channel) => options.ipcMain.removeHandler(channel));
  };
}
