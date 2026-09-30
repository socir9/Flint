import type { IpcMain, IpcMainInvokeEvent } from "electron";

import {
  desktopSetCloseToTraySchema,
  desktopPushToTalkReleasedSchema,
  desktopStateSchema,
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
  type DesktopStateSnapshot,
  gpuDiagnosticsSchema,
} from "../shared/ipc.js";
import { parsePayload } from "../shared/validation.js";
import type { DesktopPreferencesStore } from "./desktop-preferences.js";
import type { NativeServices } from "./native-services.js";
import { assertTrustedIpcSender } from "./security.js";
import type { ProtectedTokenVault } from "./token-vault.js";
import type { UpdateController } from "./updater/controller.js";
import { updateStateSchema, type UpdateState } from "../shared/update.js";

interface RegisterIpcOptions {
  ipcMain: IpcMain;
  trustedEntries: ReadonlySet<string>;
  nativeServices: NativeServices;
  tokenVault: ProtectedTokenVault;
  desktopPreferences: DesktopPreferencesStore;
  isTrayAvailable: () => boolean;
  updateDesktopState: (state: DesktopStateSnapshot) => void;
  appInfo: AppInfo;
  getGpuDiagnostics: () => Promise<GpuDiagnostics>;
  acknowledgePushToTalkRelease: (senderId: number, requestId: string) => boolean;
  updateController: UpdateController;
  broadcastUpdateState: (state: UpdateState) => void;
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
    options.updateDesktopState({
      authenticated: false,
      presence: "online",
      callActive: false,
      microphoneEnabled: false,
      deafened: false,
    });
  });
  handle(ipcChannels.desktopPreferences, (_event, payload) => {
    parsePayload(emptyPayloadSchema, payload);
    return options.desktopPreferences.snapshot(options.isTrayAvailable());
  });
  handle(ipcChannels.desktopSetCloseToTray, async (_event, payload) => {
    const { closeToTray } = parsePayload(desktopSetCloseToTraySchema, payload);
    return options.desktopPreferences.setCloseToTray(closeToTray, options.isTrayAvailable());
  });
  handle(ipcChannels.desktopSetState, (_event, payload) => {
    options.updateDesktopState(parsePayload(desktopStateSchema, payload));
  });
  handle(ipcChannels.desktopPushToTalkReleased, (event, payload) => {
    const { requestId } = parsePayload(desktopPushToTalkReleasedSchema, payload);
    return options.acknowledgePushToTalkRelease(event.sender.id, requestId);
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

  handle(ipcChannels.updateGetState, (_event, payload) => {
    parsePayload(emptyPayloadSchema, payload);
    return updateStateSchema.parse(options.updateController.getState());
  });
  handle(ipcChannels.updateCheck, async (_event, payload) => {
    parsePayload(emptyPayloadSchema, payload);
    return updateStateSchema.parse(await options.updateController.checkForUpdates());
  });
  handle(ipcChannels.updateDownload, async (_event, payload) => {
    parsePayload(emptyPayloadSchema, payload);
    return updateStateSchema.parse(await options.updateController.downloadUpdate());
  });
  handle(ipcChannels.updateApply, async (_event, payload) => {
    parsePayload(emptyPayloadSchema, payload);
    return updateStateSchema.parse(await options.updateController.applyUpdate());
  });
  handle(ipcChannels.updateCancel, async (_event, payload) => {
    parsePayload(emptyPayloadSchema, payload);
    await options.updateController.cancelUpdate();
  });
  const unsubscribeUpdateState = options.updateController.subscribe((state) => {
    options.broadcastUpdateState(updateStateSchema.parse(state));
  });

  return () => {
    unsubscribeUpdateState();
    channels.forEach((channel) => options.ipcMain.removeHandler(channel));
  };
}
