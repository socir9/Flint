import { describe, expect, it, vi } from "vitest";
import type { z } from "zod";
import type { IpcMain, IpcMainInvokeEvent } from "electron";

import {
  externalOpenRequestSchema,
  desktopActionSchema,
  desktopPushToTalkReleasedSchema,
  filePickerRequestSchema,
  readFileChunkRequestSchema,
  saveFileRequestSchema,
  screenSelectionRequestSchema,
} from "../../src/shared/ipc";
import { parsePayload, ValidationError } from "../../src/shared/validation";
import { registerIpcHandlers } from "../../src/main/ipc";
import type { UpdateState } from "../../src/shared/update";

const updateIdleState: UpdateState = {
  status: "idle",
  currentVersion: "0.1.0-rc.0",
  distribution: "development",
  lastCheckedAt: null,
};

describe("IPC payload validation", () => {
  it("applies safe picker defaults", () => {
    expect(parsePayload(filePickerRequestSchema, { purpose: "attachment" })).toEqual({
      purpose: "attachment",
      multiple: false,
      accept: [],
    });
  });

  it.each([
    [readFileChunkRequestSchema, { id: "not-a-uuid", offset: 0, length: 1 }],
    [
      readFileChunkRequestSchema,
      { id: "10000000-0000-4000-8000-000000000001", offset: -1, length: 1 },
    ],
    [
      readFileChunkRequestSchema,
      { id: "10000000-0000-4000-8000-000000000001", offset: 0, length: 2_000_000 },
    ],
    [externalOpenRequestSchema, { url: "javascript:alert(1)" }],
    [saveFileRequestSchema, { suggestedName: "../unsafe", bytes: new Uint8Array() }],
    [screenSelectionRequestSchema, { sourceId: "", systemAudioRequested: true }],
    [screenSelectionRequestSchema, { sourceId: "screen:1", systemAudioRequested: "yes" }],
    [desktopActionSchema, { type: "release-push-to-talk", requestId: "not-a-uuid" }],
    [
      desktopActionSchema,
      {
        type: "release-push-to-talk",
        requestId: "10000000-0000-4000-8000-000000000001",
        extra: true,
      },
    ],
    [desktopPushToTalkReleasedSchema, { requestId: "not-a-uuid" }],
    [
      desktopPushToTalkReleasedSchema,
      { requestId: "10000000-0000-4000-8000-000000000001", senderId: 1 },
    ],
  ] as const)("rejects malformed payloads", (schema: z.ZodType, payload: unknown) => {
    expect(() => parsePayload(schema, payload)).toThrow(ValidationError);
  });

  it("does not include rejected values in validation error messages", () => {
    const secret = "never-log-this-secret";
    try {
      parsePayload(externalOpenRequestSchema, { url: secret });
    } catch (error) {
      expect(String(error)).not.toContain(secret);
    }
  });

  it("keeps updater IPC trusted, empty-payload, and unsubscribeable", async () => {
    const handlers = new Map<
      string,
      (event: IpcMainInvokeEvent, payload: unknown) => Promise<unknown>
    >();
    const subscriptions: Array<(state: UpdateState) => void> = [];
    const updateController = {
      getState: vi.fn(() => updateIdleState),
      checkForUpdates: vi.fn(async () => updateIdleState),
      downloadUpdate: vi.fn(async () => updateIdleState),
      applyUpdate: vi.fn(async () => updateIdleState),
      cancelUpdate: vi.fn(async () => undefined),
      subscribe: (listener: (state: UpdateState) => void) => {
        subscriptions.push(listener);
        return () => {
          const index = subscriptions.indexOf(listener);
          if (index >= 0) subscriptions.splice(index, 1);
        };
      },
    };
    const broadcastUpdateState = vi.fn();
    const ipcMain = {
      handle: (
        channel: string,
        handler: (event: IpcMainInvokeEvent, payload: unknown) => Promise<unknown>,
      ) => {
        handlers.set(channel, handler);
      },
      removeHandler: (channel: string) => handlers.delete(channel),
    } as unknown as IpcMain;
    const cleanup = registerIpcHandlers({
      ipcMain,
      trustedEntries: new Set(["file:///app/index.html"]),
      nativeServices: {} as never,
      tokenVault: {} as never,
      desktopPreferences: {} as never,
      isTrayAvailable: () => false,
      updateDesktopState: vi.fn(),
      appInfo: {
        name: "OrbitChat",
        version: "0.1.0-rc.0",
        platform: "win32",
        testMode: false,
      },
      getGpuDiagnostics: async () => ({
        platform: "win32",
        devices: [],
        videoEncode: "unknown",
        videoDecode: "unknown",
        status: "unavailable",
      }),
      acknowledgePushToTalkRelease: () => false,
      updateController: updateController as never,
      broadcastUpdateState,
    });
    const trusted = {
      senderFrame: { url: "file:///app/index.html" },
    } as unknown as IpcMainInvokeEvent;
    const untrusted = {
      senderFrame: { url: "file:///attacker.html" },
    } as unknown as IpcMainInvokeEvent;
    const updateHandler = (channel: string) => {
      const handler = handlers.get(channel);
      if (!handler) throw new Error(`missing handler ${channel}`);
      return handler;
    };

    await expect(updateHandler("update:check")(untrusted, {})).rejects.toThrow(
      /Untrusted IPC sender/,
    );
    await expect(
      updateHandler("update:check")(trusted, { url: "https://updates.example.test" }),
    ).rejects.toThrow(ValidationError);
    await expect(
      updateHandler("update:download")(trusted, { path: "C:\\arbitrary.exe" }),
    ).rejects.toThrow(ValidationError);
    await expect(
      updateHandler("update:apply")(trusted, { command: "sudo pacman -U" }),
    ).rejects.toThrow(ValidationError);
    expect(updateController.checkForUpdates).not.toHaveBeenCalled();
    await expect(updateHandler("update:check")(trusted, {})).resolves.toEqual(updateIdleState);
    expect(updateController.checkForUpdates).toHaveBeenCalledOnce();

    const publish = subscriptions[0];
    expect(publish).toBeDefined();
    publish?.(updateIdleState);
    expect(broadcastUpdateState).toHaveBeenCalledOnce();
    cleanup();
    expect(subscriptions).toHaveLength(0);
    expect(broadcastUpdateState).toHaveBeenCalledOnce();
    expect(handlers.has("update:apply")).toBe(false);
  });
});
