import { randomUUID } from "node:crypto";
import { open, stat } from "node:fs/promises";
import path from "node:path";

import {
  BrowserWindow,
  Notification,
  app,
  nativeImage,
  desktopCapturer,
  dialog,
  shell,
  webContents,
  type NativeImage,
  type DisplayMediaRequestHandlerHandlerRequest,
  type Streams,
} from "electron";

import type {
  FilePickerRequest,
  NotificationRequest,
  PickedFile,
  ReadFileChunkRequest,
  SaveFileRequest,
  SavedFileResult,
  ScreenSelectionRequest,
  ScreenSourceRequest,
  ScreenSourceSummary,
} from "../shared/ipc.js";
import { isAllowedExternalUrl } from "./security.js";
import { ipcChannels } from "../shared/ipc.js";
import { badgeBitmap } from "./badge.js";

const syntheticAvatar = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
  "base64",
);
const syntheticAttachment = new TextEncoder().encode("Deterministic OrbitChat test file");

const mimeByExtension: Readonly<Record<string, string>> = {
  ".gif": "image/gif",
  ".jpeg": "image/jpeg",
  ".jpg": "image/jpeg",
  ".mp3": "audio/mpeg",
  ".ogg": "audio/ogg",
  ".pdf": "application/pdf",
  ".png": "image/png",
  ".txt": "text/plain",
  ".wav": "audio/wav",
  ".webm": "audio/webm",
  ".webp": "image/webp",
};

function classifySource(id: string): "screen" | "window" {
  return id.startsWith("screen:") ? "screen" : "window";
}

function thumbnailDataUrl(thumbnail: NativeImage): string {
  return thumbnail.isEmpty() ? "" : thumbnail.toDataURL();
}

export class NativeServices {
  private readonly notifications = new Set<Notification>();
  private readonly notifiedMessages = new Set<string>();
  private readonly files = new Map<string, string>();
  private readonly screenSelections = new Map<
    number,
    ScreenSelectionRequest & { expiresAt: number }
  >();

  public constructor(
    private readonly testMode: boolean,
    private readonly isolatedDisplay = false,
    private readonly waylandPortal = false,
  ) {}

  public async pickFiles(request: FilePickerRequest): Promise<PickedFile[]> {
    if (this.testMode) {
      return [
        {
          id:
            request.purpose === "avatar"
              ? "10000000-0000-4000-8000-000000000002"
              : "10000000-0000-4000-8000-000000000001",
          name: request.purpose === "avatar" ? "avatar.png" : "orbit-note.txt",
          size:
            request.purpose === "avatar"
              ? syntheticAvatar.byteLength
              : syntheticAttachment.byteLength,
          type: request.purpose === "avatar" ? "image/png" : "text/plain",
          lastModified: 1_700_000_000_000,
        },
      ];
    }

    const owner = BrowserWindow.getFocusedWindow() ?? undefined;
    const result = owner
      ? await dialog.showOpenDialog(owner, {
          properties: request.multiple ? ["openFile", "multiSelections"] : ["openFile"],
        })
      : await dialog.showOpenDialog({
          properties: request.multiple ? ["openFile", "multiSelections"] : ["openFile"],
        });
    if (result.canceled) return [];
    return Promise.all(
      result.filePaths.map(async (filePath) => {
        const metadata = await stat(filePath);
        const id = randomUUID();
        this.files.set(id, filePath);
        return {
          id,
          name: path.basename(filePath),
          size: metadata.size,
          type: mimeByExtension[path.extname(filePath).toLowerCase()] ?? "application/octet-stream",
          lastModified: metadata.mtimeMs,
        };
      }),
    );
  }

  public async readFileChunk(request: ReadFileChunkRequest): Promise<Uint8Array> {
    if (this.testMode && request.id === "10000000-0000-4000-8000-000000000001") {
      return syntheticAttachment.slice(request.offset, request.offset + request.length);
    }
    if (this.testMode && request.id === "10000000-0000-4000-8000-000000000002")
      return syntheticAvatar.subarray(request.offset, request.offset + request.length);
    const filePath = this.files.get(request.id);
    if (!filePath) throw new Error("Unknown native file handle");
    const handle = await open(filePath, "r");
    try {
      const buffer = Buffer.alloc(request.length);
      const { bytesRead } = await handle.read(buffer, 0, request.length, request.offset);
      return buffer.subarray(0, bytesRead);
    } finally {
      await handle.close();
    }
  }

  public async saveFile(request: SaveFileRequest): Promise<SavedFileResult> {
    if (this.testMode) return { status: "saved" };
    const owner = BrowserWindow.getFocusedWindow() ?? undefined;
    const result = owner
      ? await dialog.showSaveDialog(owner, { defaultPath: request.suggestedName })
      : await dialog.showSaveDialog({ defaultPath: request.suggestedName });
    if (result.canceled || !result.filePath) return { status: "cancelled" };
    const handle = await open(result.filePath, "w", 0o600);
    try {
      await handle.write(request.bytes);
    } finally {
      await handle.close();
    }
    return { status: "saved" };
  }

  public async showNotification(request: NotificationRequest, senderId?: number): Promise<boolean> {
    if (this.testMode || !Notification.isSupported()) return false;
    const sender = senderId === undefined ? undefined : webContents.fromId(senderId);
    const owner = sender ? BrowserWindow.fromWebContents(sender) : null;
    if (!owner || owner.isDestroyed() || owner.isFocused()) return false;
    const key = request.target ? `${request.target.userId}:${request.target.messageId}` : undefined;
    if (key && this.notifiedMessages.has(key)) return false;
    const notification = new Notification({
      title: request.title,
      body: request.body,
      silent: true,
    });
    this.notifications.add(notification);
    notification.on("close", () => this.notifications.delete(notification));
    notification.on("failed", () => this.notifications.delete(notification));
    notification.on("click", () => {
      notification.close();
      if (owner.isDestroyed() || !request.target) return;
      if (owner.isMinimized()) owner.restore();
      owner.show();
      owner.focus();
      owner.webContents.send(ipcChannels.notificationClicked, request.target);
    });
    if (key) {
      this.notifiedMessages.add(key);
      if (this.notifiedMessages.size > 4096)
        this.notifiedMessages.delete(this.notifiedMessages.values().next().value!);
    }
    if (this.notifications.size > 100) {
      const oldest = this.notifications.values().next().value!;
      oldest.close();
      this.notifications.delete(oldest);
    }
    notification.show();
    return true;
  }

  public clearNotifications(): void {
    this.notifications.forEach((notification) => notification.close());
    this.notifications.clear();
    this.notifiedMessages.clear();
  }

  public async setUnreadBadge(count: number, senderId: number): Promise<boolean> {
    const sender = webContents.fromId(senderId);
    const owner = sender ? BrowserWindow.fromWebContents(sender) : null;
    if (!owner || owner.isDestroyed()) return false;
    owner.setTitle(count > 0 ? `(${count}) OrbitChat` : "OrbitChat");
    if (this.testMode) return false;
    try {
      if (process.platform === "win32") {
        owner.setOverlayIcon(
          count > 0
            ? nativeImage.createFromBitmap(badgeBitmap(count), { width: 32, height: 32 })
            : null,
          `${count} unread messages`,
        );
        return true;
      }
      return app.setBadgeCount(count);
    } catch {
      return false;
    }
  }

  public async listScreenSources(request: ScreenSourceRequest): Promise<ScreenSourceSummary[]> {
    if (this.testMode && !this.isolatedDisplay) {
      return [
        {
          id: "screen:test:0",
          name: "Synthetic color bars",
          kind: "screen",
          thumbnailDataUrl: "",
          displayId: "test-display",
          systemAudio: "unavailable",
        },
        {
          id: "window:test:0",
          name: "OrbitChat test window",
          kind: "window",
          thumbnailDataUrl: "",
          systemAudio: "unavailable",
        },
      ];
    }
    if (this.waylandPortal) {
      // PipeWire enumeration itself opens the portal. Defer it until the trusted
      // getDisplayMedia request, so listing/selecting never creates spare sessions.
      return [
        {
          id: "screen:portal",
          name: "Choose in system screen picker",
          kind: "screen",
          thumbnailDataUrl: "",
          systemAudio: "unavailable",
        },
      ];
    }
    const sources = await desktopCapturer.getSources({
      types: ["screen", "window"],
      fetchWindowIcons: false,
      thumbnailSize: { width: request.thumbnailWidth, height: request.thumbnailHeight },
    });
    return sources.map((source) => ({
      id: source.id,
      name: source.name,
      kind: classifySource(source.id),
      thumbnailDataUrl: thumbnailDataUrl(source.thumbnail),
      ...(source.display_id ? { displayId: source.display_id } : {}),
      systemAudio: process.platform === "win32" ? "available" : "unavailable",
    }));
  }

  public async selectScreenSource(
    webContentsId: number,
    request: ScreenSelectionRequest,
  ): Promise<boolean> {
    const knownSource =
      this.testMode && !this.isolatedDisplay
        ? request.sourceId === "screen:test:0" || request.sourceId === "window:test:0"
        : this.waylandPortal
          ? request.sourceId === "screen:portal"
          : (
              await desktopCapturer.getSources({
                types: ["screen", "window"],
                thumbnailSize: { width: 0, height: 0 },
              })
            ).some((source) => source.id === request.sourceId);
    if (!knownSource) return false;
    this.screenSelections.set(webContentsId, {
      ...request,
      expiresAt: Date.now() + 30_000,
    });
    return true;
  }

  public async resolveDisplayMediaRequest(
    request: DisplayMediaRequestHandlerHandlerRequest,
  ): Promise<Streams> {
    if (
      (this.testMode && !this.isolatedDisplay) ||
      !request.frame ||
      !request.userGesture ||
      !request.videoRequested
    )
      return {};
    const requestingContents = webContents.fromFrame(request.frame);
    if (!requestingContents) return {};
    const webContentsId = requestingContents.id;
    const selection = this.screenSelections.get(webContentsId);
    this.screenSelections.delete(webContentsId);
    if (!selection || selection.expiresAt < Date.now()) return {};
    const sources = await desktopCapturer.getSources({
      types: ["screen", "window"],
      thumbnailSize: { width: 0, height: 0 },
    });
    // On PipeWire the sole result is the source the user chose in the portal.
    const source =
      this.waylandPortal && selection.sourceId === "screen:portal"
        ? sources[0]
        : sources.find((candidate) => candidate.id === selection.sourceId);
    if (!source) return {};
    return {
      video: { id: source.id, name: source.name },
      ...(selection.systemAudioRequested && request.audioRequested && process.platform === "win32"
        ? { audio: "loopback" as const }
        : {}),
    };
  }

  public async openExternal(url: string): Promise<boolean> {
    if (!isAllowedExternalUrl(url)) return false;
    if (!this.testMode) await shell.openExternal(url, { activate: true });
    return true;
  }
}
