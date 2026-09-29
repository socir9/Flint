import type { components } from "../generated/openapi";
export type EntityId = string;
export type Presence = "online" | "idle" | "busy" | "offline";
export type FriendRequestDirection = "incoming" | "outgoing";
export type ChannelKind = "text" | "voice" | "category";
export type DeliveryState = "pending" | "confirmed" | "failed";

export interface UserProfile {
  id: EntityId;
  username: string;
  displayName: string;
  initials: string;
  avatarUrl?: string;
  avatarStorageId?: string;
  bio: string;
  status: Presence;
  customStatus?: string;
  lastSeenAt?: string;
}

export interface Session {
  user: UserProfile;
  accessToken: string;
  expiresAt: string;
}

export interface FriendRequest {
  id: EntityId;
  direction: FriendRequestDirection;
  user: UserProfile;
  createdAt: string;
}

export interface ConversationSummary {
  id: EntityId;
  participant: UserProfile;
  lastMessage: string;
  lastMessageAt: string;
  unreadCount: number;
  muted: boolean;
}

export interface PermissionSet {
  viewChannel: boolean;
  sendMessages: boolean;
  attachFiles: boolean;
  manageMessages: boolean;
  connectVoice: boolean;
  shareVideo: boolean;
  shareScreen: boolean;
}

export interface Channel {
  id: EntityId;
  serverId: EntityId;
  name: string;
  kind: ChannelKind;
  categoryId: EntityId | null;
  position: number;
  topic?: string;
  slowmodeSeconds?: number;
  unreadCount: number;
  muted: boolean;
  permissions: PermissionSet;
}

export type ServerCapabilities = components["schemas"]["ServerCapabilities"];

export interface ServerMembership {
  memberId: EntityId;
  userId: EntityId;
  roleIds?: EntityId[];
  /** Server-time expiry of an active timeout; enforcement is always server-side. */
  timeoutUntil?: string;
}

export interface ServerRole {
  id: EntityId;
  serverId: EntityId;
  name: string;
  position: number;
  permissions: number;
  managed: boolean;
}

export interface CommunityServer {
  capabilities?: ServerCapabilities;
  ownerId?: EntityId;
  memberships?: ServerMembership[];
  /** Local-clock deadline derived from server time for the next timeout expiry refresh. */
  timeoutRefreshAt?: number;
  id: EntityId;
  name: string;
  initials: string;
  accent: "mint" | "sky" | "violet" | "amber";
  channels: Channel[];
  members: UserProfile[];
}

export interface Reaction {
  emoji: string;
  count: number;
  reactedByMe: boolean;
}

export interface Attachment {
  id: EntityId;
  filename: string;
  contentType: string;
  size: number;
  kind: "image" | "audio" | "voice" | "file";
  thumbnailUrl?: string;
  durationMs?: number;
  waveform?: number[];
}

export interface MessageReply {
  id: EntityId;
  authorName: string;
  authorId?: string;
  unavailable?: boolean;
  excerpt: string;
}

export interface ChatMessage {
  id: EntityId;
  clientNonce?: string;
  scopeId: EntityId;
  author: UserProfile;
  content: string;
  createdAt: string;
  editedAt?: string;
  deletedAt?: string;
  replyTo?: MessageReply;
  reactionsRevision?: number;
  isPinned?: boolean;
  reactions: Reaction[];
  attachments: Attachment[];
  delivery: DeliveryState;
}

export interface MessagePage {
  items: ChatMessage[];
  nextCursor?: string;
}

export type RealtimeConnectionState =
  "idle" | "connecting" | "connected" | "reconnecting" | "offline" | "failed";

export interface UploadItem {
  purpose?: "avatar" | "attachment" | "voice-message";
  id: EntityId;
  name: string;
  contentType: string;
  size: number;
  progress: number;
  status: "queued" | "uploading" | "completed" | "failed" | "cancelled";
  error?: string;
  attachment?: Attachment;
}

export interface WorkspaceSnapshot {
  friends: UserProfile[];
  requests: FriendRequest[];
  conversations: ConversationSummary[];
  servers: CommunityServer[];
  messagesByScope: Record<EntityId, ChatMessage[]>;
}

export interface MediaToken {
  url: string;
  token: string;
  room: string;
  expiresAt: string;
}

export interface MediaDevice {
  id: string;
  label: string;
  kind: "audioinput" | "audiooutput" | "videoinput";
}

export interface CallParticipant {
  id: EntityId;
  user: UserProfile;
  isLocal: boolean;
  microphone: "on" | "muted" | "unavailable";
  camera: "on" | "off" | "unavailable";
  screenShare: "on" | "off";
  speaking: boolean;
  connectionQuality: "excellent" | "good" | "poor" | "unknown";
}

export type CallResourceType = "voice_channel" | "direct_call";

export interface MicrophoneProcessingPreferences {
  noiseSuppression: boolean;
  echoCancellation: boolean;
  sensitivityMode: "automatic" | "manual";
  threshold: number;
  pushToTalkEnabled: boolean;
  pushToTalkShortcut: PushToTalkShortcut;
}

export interface PushToTalkShortcut {
  code: string;
  control: boolean;
  shift: boolean;
  alt: boolean;
  meta: boolean;
}

export interface IncomingCall {
  conversationId: EntityId;
  caller: UserProfile;
}

export interface CallSnapshot {
  status: "idle" | "joining" | "connected" | "reconnecting" | "failed";
  resourceType: CallResourceType | null;
  resourceId: EntityId | null;
  participants: CallParticipant[];
  microphoneEnabled: boolean;
  inputLevel?: number;
  inputAvailable?: boolean;
  gateActive?: boolean;
  pushToTalkSupported: boolean;
  pushToTalkActive: boolean;
  processingSupport?: { noiseSuppression: boolean; echoCancellation: boolean };
  processingApplied?: { noiseSuppression: boolean; echoCancellation: boolean };
  microphoneProcessing?: MicrophoneProcessingPreferences;
  deafened: boolean;
  cameraEnabled: boolean;
  screenShare: {
    status: "idle" | "starting" | "active" | "failed";
    sourceId?: string;
    sourceName?: string;
    systemAudioRequested: boolean;
    systemAudioActive: boolean;
    quality: "balanced" | "detail" | "motion";
    frameRate: 15 | 30 | 60;
    error?: string;
  };
  selectedDevices: {
    microphoneId?: string;
    speakerId?: string;
    cameraId?: string;
  };
  preferredDevices?: {
    microphoneId?: string;
    speakerId?: string;
    cameraId?: string;
  };
  networkWarning?: string | undefined;
}
