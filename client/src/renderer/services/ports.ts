import type {
  Attachment,
  CallSnapshot,
  Channel,
  ChatMessage,
  CommunityServer,
  ConversationSummary,
  FriendRequest,
  MediaDevice,
  MediaToken,
  MessagePage,
  RealtimeConnectionState,
  Session,
  UploadItem,
  UserProfile,
  WorkspaceSnapshot,
} from "../domain/models";

export interface LoginInput {
  identifier: string;
  password: string;
}

export interface RegistrationInput {
  email: string;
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

export interface ConversationsService {
  listConversations: () => Promise<ConversationSummary[]>;
  openOrCreate: (userId: string) => Promise<ConversationSummary>;
  markRead: (conversationId: string, messageId: string) => Promise<void>;
}

export interface ServersService {
  listServers: () => Promise<CommunityServer[]>;
  createServer: (name: string) => Promise<CommunityServer>;
  joinInvitation: (code: string) => Promise<CommunityServer>;
  listMembers: (serverId: string) => Promise<UserProfile[]>;
}

export interface ChannelsService {
  listChannels: (serverId: string) => Promise<Channel[]>;
}

export interface SendMessageInput {
  scopeId: string;
  content: string;
  clientNonce: string;
  replyToId?: string;
  attachmentIds?: string[];
}

export interface MessagesService {
  listMessages: (scopeId: string, cursor?: string) => Promise<MessagePage>;
  sendMessage: (input: SendMessageInput) => Promise<ChatMessage>;
  editMessage: (messageId: string, content: string) => Promise<ChatMessage>;
  deleteMessage: (messageId: string) => Promise<ChatMessage>;
  toggleReaction: (messageId: string, emoji: string) => Promise<ChatMessage>;
}

export interface UploadRequest {
  name: string;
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
  getMediaToken: (channelId: string) => Promise<MediaToken>;
}

export interface MediaDevicesService {
  listDevices: () => Promise<MediaDevice[]>;
  startMicrophoneTest: (
    deviceId: string | undefined,
    onLevel: (level: number) => void,
  ) => Promise<MediaTestSession>;
  startCameraPreview: (
    deviceId: string | undefined,
    element: HTMLVideoElement,
  ) => Promise<MediaTestSession>;
}

export interface MediaTestSession {
  kind: "synthetic" | "stream";
  stop: () => void;
}

export interface CallService {
  getSnapshot: () => CallSnapshot;
  subscribe: (listener: (snapshot: CallSnapshot) => void) => () => void;
  join: (channelId: string) => Promise<void>;
  leave: () => Promise<void>;
  setMicrophone: (enabled: boolean) => Promise<void>;
  setDeafened: (deafened: boolean) => Promise<void>;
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
  type: string;
  sequence: number;
  data: Record<string, unknown>;
}

export interface RealtimeService {
  getState: () => RealtimeConnectionState;
  connect: () => Promise<void>;
  disconnect: () => Promise<void>;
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
