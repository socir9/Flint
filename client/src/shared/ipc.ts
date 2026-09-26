import { z } from "zod";

export const ipcChannels = {
  appInfo: "app:get-info",
  gpuDiagnostics: "app:gpu-diagnostics",
  sessionStatus: "session:status",
  sessionClear: "session:clear",
  filesPick: "files:pick",
  filesReadChunk: "files:read-chunk",
  filesSave: "files:save",
  notificationShow: "notification:show",
  notificationClicked: "notification:clicked",
  unreadBadge: "notification:badge",
  screenListSources: "screen:list-sources",
  screenSelectSource: "screen:select-source",
  externalOpen: "external:open",
} as const;

export const emptyPayloadSchema = z.object({}).strict();
export const filePickerRequestSchema = z
  .object({
    multiple: z.boolean().default(false),
    purpose: z.enum(["attachment", "avatar", "voice-message"]),
    accept: z.array(z.string().min(1).max(128)).max(32).default([]),
  })
  .strict();
export const readFileChunkRequestSchema = z
  .object({
    id: z.string().uuid(),
    offset: z.number().int().min(0),
    length: z
      .number()
      .int()
      .min(1)
      .max(1024 * 1024),
  })
  .strict();
export const saveFileRequestSchema = z
  .object({
    suggestedName: z
      .string()
      .trim()
      .min(1)
      .max(255)
      .refine(
        (value) =>
          !value.includes("/") &&
          !value.includes("\\") &&
          [...value].every((character) => character.charCodeAt(0) >= 32),
        "Unsafe filename",
      ),
    bytes: z.instanceof(Uint8Array).refine((value) => value.byteLength <= 50 * 1024 * 1024),
  })
  .strict();
const notificationIdSchema = z.string().regex(/^[A-Za-z0-9_-]{1,128}$/);
export const notificationTargetSchema = z
  .object({
    userId: notificationIdSchema,
    scopeId: notificationIdSchema,
    serverId: notificationIdSchema.optional(),
    messageId: notificationIdSchema,
  })
  .strict();
export const unreadBadgeSchema = z
  .object({ count: z.number().int().min(0).max(2_147_483_647) })
  .strict();
export type NotificationTarget = z.infer<typeof notificationTargetSchema>;

export const notificationRequestSchema = z
  .object({
    title: z.string().trim().min(1).max(80),
    body: z.string().trim().min(1).max(240),
    target: notificationTargetSchema.optional(),
  })
  .strict();
export const screenSourceRequestSchema = z
  .object({
    thumbnailWidth: z.number().int().min(160).max(640).default(320),
    thumbnailHeight: z.number().int().min(90).max(360).default(180),
  })
  .strict();
export const screenSelectionRequestSchema = z
  .object({
    sourceId: z.string().trim().min(1).max(512),
    systemAudioRequested: z.boolean(),
  })
  .strict();
export const externalOpenRequestSchema = z
  .object({
    url: z
      .string()
      .url()
      .max(2048)
      .refine((value) => new URL(value).protocol === "https:", "Only HTTPS links are allowed"),
  })
  .strict();

export type FilePickerRequest = z.infer<typeof filePickerRequestSchema>;
export type ReadFileChunkRequest = z.infer<typeof readFileChunkRequestSchema>;
export type SaveFileRequest = z.infer<typeof saveFileRequestSchema>;
export type NotificationRequest = z.infer<typeof notificationRequestSchema>;
export type ScreenSourceRequest = z.infer<typeof screenSourceRequestSchema>;
export type ScreenSelectionRequest = z.infer<typeof screenSelectionRequestSchema>;
export type ExternalOpenRequest = z.infer<typeof externalOpenRequestSchema>;
export type DesktopPlatform = "win32" | "linux" | "darwin" | "unknown";

export interface AppInfo {
  name: string;
  version: string;
  platform: DesktopPlatform;
  testMode: boolean;
}

export interface SessionStatus {
  hasPersistentSession: boolean;
  protectedStorageAvailable: boolean;
}

export interface PickedFile {
  id: string;
  name: string;
  size: number;
  type: string;
  lastModified: number;
}

export interface SavedFileResult {
  status: "saved" | "cancelled";
}

export interface ScreenSourceSummary {
  id: string;
  name: string;
  kind: "screen" | "window";
  thumbnailDataUrl: string;
  displayId?: string;
  systemAudio: "available" | "unavailable" | "unknown";
}

export interface OrbitChatPlatformApi {
  getAppInfo(): Promise<AppInfo>;
  getGpuDiagnostics?(): Promise<GpuDiagnostics>;
  getSessionStatus(): Promise<SessionStatus>;
  clearSession(): Promise<void>;
  pickFiles(request: FilePickerRequest): Promise<PickedFile[]>;
  readFileChunk(request: ReadFileChunkRequest): Promise<Uint8Array>;
  saveFile(request: SaveFileRequest): Promise<SavedFileResult>;
  showNotification(request: NotificationRequest): Promise<boolean>;
  setUnreadBadge?(count: number): Promise<boolean>;
  onNotificationClick?(listener: (target: NotificationTarget) => void): () => void;
  listScreenSources(request: ScreenSourceRequest): Promise<ScreenSourceSummary[]>;
  selectScreenSource(request: ScreenSelectionRequest): Promise<boolean>;
  openExternal(request: ExternalOpenRequest): Promise<boolean>;
}

export const gpuDiagnosticsSchema = z
  .object({
    platform: z.enum(["win32", "linux", "darwin", "unknown"]),
    devices: z
      .array(
        z
          .object({
            vendorId: z.number().int().nonnegative(),
            deviceId: z.number().int().nonnegative(),
            name: z.string().max(120),
          })
          .strict(),
      )
      .max(8),
    videoEncode: z.enum(["available", "unavailable", "unknown"]),
    videoDecode: z.enum(["available", "unavailable", "unknown"]),
    status: z.enum(["reported", "unavailable"]),
  })
  .strict();
export type GpuDiagnostics = z.infer<typeof gpuDiagnosticsSchema>;
