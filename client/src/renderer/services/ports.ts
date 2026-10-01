import type { MediaDiagnostics } from "./livekit/media-capabilities";
import type { components } from "../generated/openapi";
import type { RealtimeEventType, RealtimePresenceStatus } from "../generated/realtime";
import type {
  Attachment,
  CallResourceType,
  CallSnapshot,
  Channel,
  ChannelKind,
  ChatMessage,
  CommunityServer,
  ConversationSummary,
  EntityId,
  FriendRequest,
  MediaDevice,
  MicrophoneProcessingPreferences,
  MediaToken,
  MessagePage,
  RealtimeConnectionState,
  Session,
  ServerRole,
  UploadItem,
  UserProfile,
  WorkspaceSnapshot,
} from "../domain/models";

export interface LoginInput {
  identifier: string;
  password: string;
}

export interface RegistrationInput {
  username: string;
  displayName: string;
  password: string;
}

export interface AuthenticationService {
  restoreSession: () => Promise<Session | null>;
  login: (input: LoginInput) => Promise<Session>;
  register: (input: RegistrationInput) => Promise<Session>;
  logout: () => Promise<void>;
  logoutAll: () => Promise<void>;
}

export interface UsersService {
  getProfile: (userId: string) => Promise<UserProfile>;
  updateProfile: (
    input: Pick<UserProfile, "displayName" | "bio" | "customStatus">,
  ) => Promise<UserProfile>;
  updateAvatar: (attachmentId: string) => Promise<UserProfile>;
  searchUsers: (query: string) => Promise<UserProfile[]>;
}

export interface FriendsService {
  listFriends: () => Promise<UserProfile[]>;
  listRequests: () => Promise<FriendRequest[]>;
  sendRequest: (userId: string) => Promise<FriendRequest>;
  acceptRequest: (requestId: string) => Promise<UserProfile>;
  declineRequest: (requestId: string) => Promise<void>;
  cancelRequest: (requestId: string) => Promise<void>;
  removeFriend: (userId: string) => Promise<void>;
}

export type DirectCall = components["schemas"]["DirectCallResponse"];
export type DirectCallCommand = components["schemas"]["DirectCallCommand"];

export interface ConversationsService {
  listDirectCalls: () => Promise<DirectCall[]>;
  commandDirectCall: (conversationId: string, command: DirectCallCommand) => Promise<DirectCall>;
  listConversations: () => Promise<ConversationSummary[]>;
  openOrCreate: (userId: string) => Promise<ConversationSummary>;
  markRead: (conversationId: string, messageId: string) => Promise<void>;
}

export type Invitation = components["schemas"]["InviteResponse"];
export type InvitationInput = components["schemas"]["InviteCreate"];
export interface ChannelInput {
  name: string;
  kind: ChannelKind;
  categoryId?: EntityId | null;
  position?: number;
}
export interface ChannelUpdateInput {
  name?: string;
  categoryId?: EntityId | null;
  position?: number;
  slowmodeSeconds?: number;
  reason?: string;
}
export type ServerAuditPage = components["schemas"]["ServerAuditPage"];
export type ServerBanPage = components["schemas"]["ServerBanPage"];

export interface ServerAuditFilters {
  action?: string;
  actorId?: string;
  targetType?: string;
  targetId?: string;
  after?: string;
  before?: string;
}

export interface RoleUpdateInput {
  name?: string;
  permissions?: number;
}

export interface RolesService {
  listRoles: (serverId: string) => Promise<ServerRole[]>;
  updateRole: (roleId: string, input: RoleUpdateInput) => Promise<ServerRole>;
}

export interface ServersService {
  createInvitation: (serverId: string, input: InvitationInput) => Promise<Invitation>;
  listInvitations: (serverId: string) => Promise<Invitation[]>;
  revokeInvitation: (inviteId: string) => Promise<void>;
  listServers: () => Promise<CommunityServer[]>;
  createServer: (name: string) => Promise<CommunityServer>;
  joinInvitation: (code: string) => Promise<CommunityServer>;
  listMembers: (serverId: string) => Promise<UserProfile[]>;
  kickMember: (serverId: string, memberId: string, reason?: string) => Promise<void>;
  banMember: (serverId: string, memberId: string, reason?: string) => Promise<void>;
  timeoutMember: (
    serverId: string,
    memberId: string,
    durationSeconds: number,
    reason?: string,
  ) => Promise<void>;
  removeMemberTimeout: (serverId: string, memberId: string, reason?: string) => Promise<void>;
  listAuditLogs: (
    serverId: string,
    filters?: ServerAuditFilters,
    cursor?: string,
  ) => Promise<ServerAuditPage>;
  listBans: (serverId: string, search?: string, cursor?: string) => Promise<ServerBanPage>;
  unbanMember: (serverId: string, userId: string, reason?: string) => Promise<void>;
}

export interface ChannelsService {
  createChannel: (serverId: string, input: ChannelInput) => Promise<Channel>;
  updateChannel: (channelId: string, input: ChannelUpdateInput) => Promise<Channel>;
  deleteChannel: (channelId: string) => Promise<void>;
  listChannels: (serverId: string) => Promise<Channel[]>;
  updateSlowmode: (channelId: string, seconds: number, reason?: string) => Promise<Channel>;
}

export interface SendMessageInput {
  scopeId: string;
  content: string;
  clientNonce: string;
  replyToId?: string;
  attachmentIds?: string[];
}

export interface ReactionUsersPage {
  items: Array<{ userId: string; user: UserProfile | null }>;
  nextCursor?: string;
}

export type SearchScope = { kind: "channel"; id: string } | { kind: "conversation"; id: string };

export interface MessageSearchInput {
  query?: string;
  authorId?: string;
  scope?: SearchScope;
  hasAttachments?: boolean;
  /** Inclusive lower bound, ISO 8601 with an explicit offset. */
  after?: string;
  /** Exclusive upper bound, ISO 8601 with an explicit offset. */
  before?: string;
  cursor?: string;
}

export interface MessageSearchResult {
  messageId: string;
  scope: SearchScope;
  serverId?: string;
  serverName?: string;
  scopeName: string;
  authorId: string | null;
  author: UserProfile | null;
  createdAt: string;
  excerpt: string;
  attachmentCount: number;
  attachmentSummaries?: Array<{ filename: string; kind: "image" | "audio" | "video" | "file" }>;
}

export interface MessageSearchPage {
  items: MessageSearchResult[];
  nextCursor?: string;
}

export interface PinnedMessageResult {
  messageId: string;
  scope: SearchScope;
  scopeName: string;
  serverId?: string;
  serverName?: string;
  authorId: string | null;
  author: UserProfile | null;
  createdAt: string;
  content: string | null;
  deletedAt: string | null;
  pinnedAt: string;
}

export interface PinnedMessagesPage {
  items: PinnedMessageResult[];
  nextCursor?: string;
}

export interface MessagesService {
  searchMessages: (input: MessageSearchInput) => Promise<MessageSearchPage>;
  listPinnedMessages: (scope: SearchScope, cursor?: string) => Promise<PinnedMessagesPage>;
  pinMessage: (messageId: string) => Promise<void>;
  unpinMessage: (messageId: string) => Promise<void>;
  listReactionUsers: (
    messageId: string,
    emoji: string,
    cursor?: string,
  ) => Promise<ReactionUsersPage>;
  listMessages: (scopeId: string, cursor?: string) => Promise<MessagePage>;
  sendMessage: (input: SendMessageInput) => Promise<ChatMessage>;
  editMessage: (messageId: string, content: string) => Promise<ChatMessage>;
  deleteMessage: (messageId: string) => Promise<ChatMessage>;
  moderatorDeleteMessage: (messageId: string, reason?: string) => Promise<ChatMessage>;
  toggleReaction: (messageId: string, emoji: string) => Promise<ChatMessage>;
}

export interface UploadRequest {
  name: string;
  signal?: AbortSignal;
  contentType: string;
  size: number;
  purpose: "attachment" | "avatar" | "voice-message";
  targetId?: string;
  source?: { kind: "native-handle"; handleId: string } | { kind: "blob"; blob: Blob };
}

export interface UploadsService {
  upload: (
    request: UploadRequest,
    onProgress: (progress: number) => void,
    signal: AbortSignal,
  ) => Promise<Attachment>;
  download: (attachmentId: string) => Promise<Uint8Array>;
}

export interface MediaTokensService {
  getMediaToken: (resourceId: string, resourceType?: CallResourceType) => Promise<MediaToken>;
}

export interface MediaDevicesService {
  listDevices: () => Promise<MediaDevice[]>;
  onDevicesChanged?: (listener: () => void) => () => void;
  supportsOutputSelection?: () => boolean;
  startMicrophoneTest: (
    deviceId: string | undefined,
    onLevel: (level: number | null) => void,
    processing?: MicrophoneProcessingPreferences,
  ) => Promise<MediaTestSession>;
  startCameraPreview: (
    deviceId: string | undefined,
    element: HTMLVideoElement,
  ) => Promise<MediaTestSession>;
}

export interface MediaTestSession {
  kind: "synthetic" | "stream";
  processingSupport?: { noiseSuppression: boolean; echoCancellation: boolean };
  processingApplied?: { noiseSuppression: boolean; echoCancellation: boolean };
  setMonitoring?: (enabled: boolean, outputDeviceId?: string, volume?: number) => Promise<void>;
  stop: () => void;
}

export interface CallService {
  getDiagnostics?: () => Promise<MediaDiagnostics | null>;
  setAccount?: (accountId: string | null) => void;
  setMicrophoneProcessing?: (patch: Partial<MicrophoneProcessingPreferences>) => Promise<void>;
  refreshDevices?: () => Promise<void>;
  getSnapshot: () => CallSnapshot;
  subscribe: (listener: (snapshot: CallSnapshot) => void) => () => void;
  join: (resourceId: string, resourceType?: CallResourceType) => Promise<void>;
  leave: () => Promise<void>;
  setMicrophone: (enabled: boolean) => Promise<void>;
  setDeafened: (deafened: boolean) => Promise<void>;
  setPushToTalk: (active: boolean) => Promise<void>;
  setCamera: (enabled: boolean) => Promise<void>;
  selectDevice: (kind: MediaDevice["kind"], deviceId: string) => Promise<void>;
  startScreenShare: (input: {
    sourceId: string;
    sourceName: string;
    systemAudioRequested: boolean;
    systemAudioAvailable: boolean;
    quality: "balanced" | "detail" | "motion";
    frameRate: 15 | 30 | 60;
  }) => Promise<void>;
  stopScreenShare: () => Promise<void>;
  attachTrack: (
    participantId: string,
    source: "microphone" | "camera" | "screen-share",
    element: HTMLMediaElement,
  ) => () => void;
}

export interface RealtimeEvent {
  id: string;
  type: RealtimeEventType;
  sequence: number;
  data: Record<string, unknown>;
}

export interface RealtimeService {
  getState: () => RealtimeConnectionState;
  connect: () => Promise<void>;
  disconnect: () => Promise<void>;
  setPresence: (status: Exclude<RealtimePresenceStatus, "offline">) => Promise<boolean>;
  sendTyping: (scopeId: string, typing: boolean) => Promise<void>;
  subscribe: (listener: (event: RealtimeEvent) => void) => () => void;
  subscribeState: (listener: (state: RealtimeConnectionState) => void) => () => void;
}

export interface ScenarioControls {
  failNext: (operation: string) => void;
  simulateReconnect: () => Promise<void>;
  emitDuplicate: (event: RealtimeEvent) => void;
  snapshot: () => WorkspaceSnapshot;
  uploads: () => UploadItem[];
}
