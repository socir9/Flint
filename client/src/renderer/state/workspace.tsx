import { mapConcurrent } from "../../shared/concurrency";
import { useDirectCallSignaling } from "../features/calls/useDirectCallSignaling";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  type ReactNode,
} from "react";

import type {
  Attachment,
  ChatMessage,
  CommunityServer,
  ConversationSummary,
  FriendRequest,
  IncomingCall,
  RealtimeConnectionState,
  Session,
  UploadItem,
  UserProfile,
  WorkspaceSnapshot,
} from "../domain/models";
import { isChatMessage, isUserProfile, readTypingEvent } from "../domain/guards";
import {
  defaultNotificationPolicy,
  isDirectMention,
  resolveNotificationMode,
  totalUnread,
} from "../domain/notifications";
import {
  createOptimisticMessage,
  failOptimisticMessage,
  reconcileOptimisticMessage,
  mergeMessageSnapshot,
  replaceCanonicalMessage,
  retryOptimisticMessage,
} from "../features/messages/optimistic";
import { uploadQueueReducer, validateUpload } from "../features/uploads/upload-queue";
import { useServices } from "../services/context";
import { ApiClientError } from "../services/api/ApiClient";
import type { LoginInput, RegistrationInput, UploadRequest } from "../services/ports";
import { useNotifications } from "./notifications";
import { useUiStore } from "./ui";

export interface WorkspaceState {
  authStatus: "restoring" | "anonymous" | "authenticating" | "loading-workspace" | "ready";
  session: Session | null;
  snapshot: WorkspaceSnapshot;
  connection: RealtimeConnectionState;
  error: string | null;
  fieldErrors: Record<string, string>;
  slowmodeWaits: Record<string, { receivedAt: number; deadline: number; intervalSeconds?: number }>;
  uploads: UploadItem[];
  replyTo: ChatMessage | null;
  typingUsers: Record<string, string[]>;
  unreadMarkers: Record<string, number>;
  incomingCall: IncomingCall | null;
  activeDirectCallId: string | null;
}

const emptySnapshot: WorkspaceSnapshot = {
  friends: [],
  requests: [],
  conversations: [],
  servers: [],
  messagesByScope: {},
};

export const initialWorkspaceState: WorkspaceState = {
  authStatus: "restoring",
  session: null,
  snapshot: emptySnapshot,
  connection: "idle",
  error: null,
  fieldErrors: {},
  slowmodeWaits: {},
  uploads: [],
  replyTo: null,
  typingUsers: {},
  unreadMarkers: {},
  incomingCall: null,
  activeDirectCallId: null,
};

export type WorkspaceAction =
  | { type: "anonymous" }
  | { type: "authenticating" }
  | { type: "loading"; session: Session }
  | { type: "ready"; session: Session; snapshot: WorkspaceSnapshot }
  | { type: "refresh"; snapshot: WorkspaceSnapshot }
  | { type: "logout" }
  | { type: "error"; message: string; fieldErrors?: Record<string, string> }
  | { type: "clear-error" }
  | { type: "connection"; state: RealtimeConnectionState }
  | { type: "set-friends"; friends: UserProfile[]; requests: FriendRequest[] }
  | { type: "set-conversations"; conversations: ConversationSummary[] }
  | { type: "set-servers"; servers: CommunityServer[] }
  | { type: "set-messages"; scopeId: string; messages: ChatMessage[] }
  | { type: "update-profile"; user: UserProfile }
  | { type: "mark-read"; scopeId: string }
  | { type: "prepend-messages"; scopeId: string; messages: ChatMessage[] }
  | { type: "optimistic-message"; message: ChatMessage }
  | { type: "confirm-message"; message: ChatMessage }
  | { type: "message-pin"; scopeId: string; messageId: string; isPinned: boolean }
  | { type: "fail-message"; scopeId: string; clientNonce: string }
  | {
      type: "slowmode-blocked";
      scopeId: string;
      clientNonce: string;
      receivedAt: number;
      deadline: number;
      intervalSeconds?: number;
    }
  | { type: "retry-message"; scopeId: string; clientNonce: string }
  | { type: "replace-message"; message: ChatMessage }
  | { type: "reply"; message: ChatMessage | null }
  | { type: "reply-sent"; messageId?: string }
  | { type: "invalidate-reply"; messageId: string }
  | { type: "upload"; action: Parameters<typeof uploadQueueReducer>[1] }
  | { type: "typing"; scopeId: string; users: string[] }
  | { type: "typing-event"; scopeId: string; userId: string; typing: boolean }
  | { type: "incoming-call"; call: IncomingCall }
  | { type: "dismiss-incoming-call"; conversationId?: string }
  | { type: "activate-direct-call"; conversationId: string }
  | { type: "deactivate-direct-call"; conversationId?: string };

function mergeRefreshedSnapshot(
  current: WorkspaceSnapshot,
  refreshed: WorkspaceSnapshot,
): WorkspaceSnapshot {
  const messagesByScope = { ...refreshed.messagesByScope };
  Object.entries(current.messagesByScope).forEach(([scopeId, messages]) => {
    const unsent = messages.filter((message) => message.delivery !== "confirmed");
    if (!(scopeId in messagesByScope) && !unsent.length) return;
    const latest = new Map(messages.map((message) => [message.id, message]));
    const refreshedMessages = (messagesByScope[scopeId] ?? []).map((message) => {
      const previous = latest.get(message.id);
      return previous ? mergeMessageSnapshot(previous, message) : message;
    });
    const refreshedNonces = new Set(
      refreshedMessages.map((message) => message.clientNonce).filter(Boolean),
    );
    messagesByScope[scopeId] = [
      ...refreshedMessages,
      ...unsent.filter(
        (message) => !message.clientNonce || !refreshedNonces.has(message.clientNonce),
      ),
    ];
  });
  return { ...refreshed, messagesByScope };
}

export function workspaceReducer(state: WorkspaceState, action: WorkspaceAction): WorkspaceState {
  switch (action.type) {
    case "anonymous":
      return { ...initialWorkspaceState, authStatus: "anonymous", connection: "idle" };
    case "authenticating":
      return { ...state, authStatus: "authenticating", error: null, fieldErrors: {} };
    case "loading":
      return { ...state, authStatus: "loading-workspace", session: action.session, error: null };
    case "ready":
      return {
        ...state,
        authStatus: "ready",
        session: action.session,
        snapshot: action.snapshot,
        error: null,
      };
    case "refresh":
      return { ...state, snapshot: mergeRefreshedSnapshot(state.snapshot, action.snapshot) };
    case "logout":
      return { ...initialWorkspaceState, authStatus: "anonymous" };
    case "error":
      return {
        ...state,
        authStatus: state.session ? "ready" : "anonymous",
        error: action.message,
        fieldErrors: action.fieldErrors ?? {},
      };
    case "clear-error":
      return { ...state, error: null, fieldErrors: {} };
    case "connection":
      return { ...state, connection: action.state };
    case "set-friends":
      return {
        ...state,
        snapshot: { ...state.snapshot, friends: action.friends, requests: action.requests },
      };
    case "set-conversations":
      return { ...state, snapshot: { ...state.snapshot, conversations: action.conversations } };
    case "set-servers": {
      // Revoked server access must also drop cached channel content, typing and replies.
      const remaining = new Set(
        action.servers.flatMap((server) => server.channels.map((channel) => channel.id)),
      );
      const revoked = state.snapshot.servers
        .flatMap((server) => server.channels.map((channel) => channel.id))
        .filter((channelId) => !remaining.has(channelId));
      if (!revoked.length)
        return { ...state, snapshot: { ...state.snapshot, servers: action.servers } };
      const gone = new Set(revoked);
      return {
        ...state,
        replyTo: state.replyTo && gone.has(state.replyTo.scopeId) ? null : state.replyTo,
        typingUsers: Object.fromEntries(
          Object.entries(state.typingUsers).filter(([scopeId]) => !gone.has(scopeId)),
        ),
        snapshot: {
          ...state.snapshot,
          servers: action.servers,
          messagesByScope: Object.fromEntries(
            Object.entries(state.snapshot.messagesByScope).filter(
              ([scopeId]) => !gone.has(scopeId),
            ),
          ),
        },
      };
    }
    case "set-messages":
      return {
        ...state,
        snapshot: {
          ...state.snapshot,
          messagesByScope: { ...state.snapshot.messagesByScope, [action.scopeId]: action.messages },
        },
      };
    case "update-profile": {
      const replace = (user: UserProfile) => (user.id === action.user.id ? action.user : user);
      return {
        ...state,
        session: state.session ? { ...state.session, user: replace(state.session.user) } : null,
        snapshot: {
          ...state.snapshot,
          friends: state.snapshot.friends.map(replace),
          requests: state.snapshot.requests.map((request) => ({
            ...request,
            user: replace(request.user),
          })),
          conversations: state.snapshot.conversations.map((conversation) => ({
            ...conversation,
            participant: replace(conversation.participant),
          })),
          servers: state.snapshot.servers.map((server) => ({
            ...server,
            members: server.members.map(replace),
          })),
          messagesByScope: Object.fromEntries(
            Object.entries(state.snapshot.messagesByScope).map(([scopeId, messages]) => [
              scopeId,
              messages.map((message) => ({ ...message, author: replace(message.author) })),
            ]),
          ),
        },
      };
    }
    case "mark-read": {
      const conversationUnread = state.snapshot.conversations.find(
        (conversation) => conversation.id === action.scopeId,
      )?.unreadCount;
      const channelUnread = state.snapshot.servers
        .flatMap((server) => server.channels)
        .find((channel) => channel.id === action.scopeId)?.unreadCount;
      const unreadAtOpen = conversationUnread ?? channelUnread ?? 0;
      return {
        ...state,
        unreadMarkers: {
          ...state.unreadMarkers,
          [action.scopeId]: state.unreadMarkers[action.scopeId] ?? unreadAtOpen,
        },
        snapshot: {
          ...state.snapshot,
          conversations: state.snapshot.conversations.map((conversation) =>
            conversation.id === action.scopeId ? { ...conversation, unreadCount: 0 } : conversation,
          ),
          servers: state.snapshot.servers.map((server) => ({
            ...server,
            channels: server.channels.map((channel) =>
              channel.id === action.scopeId ? { ...channel, unreadCount: 0 } : channel,
            ),
          })),
        },
      };
    }
    case "prepend-messages": {
      const existing = state.snapshot.messagesByScope[action.scopeId] ?? [];
      const existingIds = new Set(existing.map((message) => message.id));
      return {
        ...state,
        snapshot: {
          ...state.snapshot,
          messagesByScope: {
            ...state.snapshot.messagesByScope,
            [action.scopeId]: [
              ...action.messages.filter((message) => !existingIds.has(message.id)),
              ...existing,
            ],
          },
        },
      };
    }
    case "optimistic-message": {
      const existing = state.snapshot.messagesByScope[action.message.scopeId] ?? [];
      return {
        ...state,
        snapshot: {
          ...state.snapshot,
          messagesByScope: {
            ...state.snapshot.messagesByScope,
            [action.message.scopeId]: [...existing, action.message],
          },
        },
      };
    }
    case "confirm-message": {
      const existing = (state.snapshot.messagesByScope[action.message.scopeId] ?? []).map(
        (message) =>
          action.message.deletedAt && message.replyTo?.id === action.message.id
            ? {
                ...message,
                replyTo: {
                  ...message.replyTo,
                  authorName: "Unavailable user",
                  excerpt: "Original message unavailable",
                  unavailable: true,
                },
              }
            : message,
      );
      return {
        ...state,
        snapshot: {
          ...state.snapshot,
          messagesByScope: {
            ...state.snapshot.messagesByScope,
            [action.message.scopeId]: reconcileOptimisticMessage(existing, action.message),
          },
        },
      };
    }
    case "message-pin": {
      const existing = state.snapshot.messagesByScope[action.scopeId];
      if (!existing) return state;
      return {
        ...state,
        snapshot: {
          ...state.snapshot,
          messagesByScope: {
            ...state.snapshot.messagesByScope,
            [action.scopeId]: existing.map((message) =>
              message.id === action.messageId ? { ...message, isPinned: action.isPinned } : message,
            ),
          },
        },
      };
    }
    case "fail-message": {
      const existing = state.snapshot.messagesByScope[action.scopeId] ?? [];
      return {
        ...state,
        snapshot: {
          ...state.snapshot,
          messagesByScope: {
            ...state.snapshot.messagesByScope,
            [action.scopeId]: failOptimisticMessage(existing, action.clientNonce),
          },
        },
      };
    }
    case "slowmode-blocked": {
      const existing = state.snapshot.messagesByScope[action.scopeId] ?? [];
      return {
        ...state,
        slowmodeWaits: {
          ...state.slowmodeWaits,
          [action.scopeId]: {
            receivedAt: action.receivedAt,
            deadline: action.deadline,
            ...(action.intervalSeconds === undefined
              ? {}
              : { intervalSeconds: action.intervalSeconds }),
          },
        },
        snapshot: {
          ...state.snapshot,
          messagesByScope: {
            ...state.snapshot.messagesByScope,
            [action.scopeId]: existing.filter(
              (message) =>
                message.clientNonce !== action.clientNonce || message.delivery !== "pending",
            ),
          },
        },
      };
    }
    case "retry-message": {
      const existing = state.snapshot.messagesByScope[action.scopeId] ?? [];
      return {
        ...state,
        snapshot: {
          ...state.snapshot,
          messagesByScope: {
            ...state.snapshot.messagesByScope,
            [action.scopeId]: retryOptimisticMessage(existing, action.clientNonce),
          },
        },
      };
    }
    case "replace-message": {
      const existing = state.snapshot.messagesByScope[action.message.scopeId] ?? [];
      return {
        ...state,
        snapshot: {
          ...state.snapshot,
          messagesByScope: {
            ...state.snapshot.messagesByScope,
            [action.message.scopeId]: replaceCanonicalMessage(existing, action.message),
          },
        },
      };
    }
    case "reply":
      return { ...state, replyTo: action.message };
    case "reply-sent":
      return state.replyTo?.id === action.messageId ? { ...state, replyTo: null } : state;
    case "invalidate-reply":
      return {
        ...state,
        snapshot: {
          ...state.snapshot,
          messagesByScope: Object.fromEntries(
            Object.entries(state.snapshot.messagesByScope).map(([scope, messages]) => [
              scope,
              messages.map((message) =>
                message.replyTo?.id === action.messageId
                  ? {
                      ...message,
                      replyTo: {
                        id: action.messageId,
                        authorName: "Unavailable user",
                        excerpt: "Original message unavailable",
                        unavailable: true,
                      },
                    }
                  : message,
              ),
            ]),
          ),
        },
      };
    case "upload":
      return { ...state, uploads: uploadQueueReducer(state.uploads, action.action) };
    case "typing":
      return { ...state, typingUsers: { ...state.typingUsers, [action.scopeId]: action.users } };
    case "typing-event": {
      const current = state.typingUsers[action.scopeId] ?? [];
      const users = action.typing
        ? [...new Set([...current, action.userId])]
        : current.filter((userId) => userId !== action.userId);
      return { ...state, typingUsers: { ...state.typingUsers, [action.scopeId]: users } };
    }
    case "incoming-call":
      if (
        state.activeDirectCallId === action.call.conversationId ||
        state.incomingCall?.conversationId === action.call.conversationId
      )
        return state;
      return { ...state, incomingCall: action.call };
    case "dismiss-incoming-call":
      if (action.conversationId && state.incomingCall?.conversationId !== action.conversationId)
        return state;
      return { ...state, incomingCall: null };
    case "activate-direct-call":
      return {
        ...state,
        activeDirectCallId: action.conversationId,
        incomingCall:
          state.incomingCall?.conversationId === action.conversationId ? null : state.incomingCall,
      };
    case "deactivate-direct-call":
      if (action.conversationId && state.activeDirectCallId !== action.conversationId) return state;
      return { ...state, activeDirectCallId: null };
  }
}

interface WorkspaceContextValue {
  state: WorkspaceState;
  login: (input: LoginInput) => Promise<boolean>;
  register: (input: RegistrationInput) => Promise<boolean>;
  logout: (allSessions?: boolean) => Promise<void>;
  prepareForUpdate: () => Promise<void>;
  updateProfile: (
    input: Pick<UserProfile, "displayName" | "bio" | "customStatus">,
  ) => Promise<UserProfile>;
  updateAvatar: (attachmentId: string) => Promise<UserProfile>;
  refreshRelationships: () => Promise<void>;
  refreshServers: () => Promise<void>;
  searchUsers: (query: string) => Promise<UserProfile[]>;
  sendFriendRequest: (userId: string) => Promise<void>;
  acceptFriendRequest: (requestId: string) => Promise<void>;
  declineFriendRequest: (requestId: string) => Promise<void>;
  cancelFriendRequest: (requestId: string) => Promise<void>;
  removeFriend: (userId: string) => Promise<void>;
  openConversation: (userId: string) => Promise<ConversationSummary>;
  createServer: (name: string) => Promise<CommunityServer | null>;
  joinServer: (code: string) => Promise<CommunityServer | null>;
  sendMessage: (
    scopeId: string,
    content: string,
    attachmentIds?: string[],
    existingClientNonce?: string,
  ) => Promise<"sent" | "slowmode" | "failed">;
  retryMessage: (message: ChatMessage) => Promise<void>;
  editMessage: (messageId: string, content: string) => Promise<void>;
  deleteMessage: (messageId: string) => Promise<void>;
  moderatorDeleteMessage: (messageId: string, reason?: string) => Promise<void>;
  toggleReaction: (messageId: string, emoji: string) => Promise<void>;
  setMessagePinned: (scopeId: string, messageId: string, isPinned: boolean) => Promise<void>;
  loadEarlier: (
    scopeId: string,
    stopAfterMessageId?: string,
  ) => Promise<{ hasMore: boolean; targetFound: boolean }>;
  markRead: (scopeId: string, messageId: string) => Promise<void>;
  setReply: (message: ChatMessage | null) => void;
  queueUpload: (input: UploadRequest) => Promise<Attachment | null>;
  retryUpload: (id: string) => Promise<Attachment | null>;
  cancelUpload: (id: string) => void;
  startDirectCall: (conversationId: string) => Promise<void>;
  acceptIncomingCall: () => Promise<string | null>;
  declineIncomingCall: () => void;
  endDirectCall: (conversationId?: string) => Promise<void>;
  clearError: () => void;
}

const WorkspaceContext = createContext<WorkspaceContextValue | null>(null);

function userFacingError(error: unknown): string {
  if (error instanceof Error && error.message) return error.message;
  return "Something went wrong. Please try again.";
}

function serverSlowmodeWait(error: unknown): number | null {
  if (
    !(error instanceof ApiClientError) ||
    error.status !== 429 ||
    error.code !== "channel_slowmode"
  )
    return null;
  const retryAt = error.details.retry_at;
  const serverTime = error.details.server_time;
  if (typeof retryAt !== "string" || typeof serverTime !== "string") return null;
  const wait = Date.parse(retryAt) - Date.parse(serverTime);
  return Number.isFinite(wait) && wait > 0 && wait <= 21_600_000 ? wait : null;
}

export const DEFAULT_REALTIME_FALLBACK_POLL_MS = 30_000;

export function WorkspaceProvider({
  children,
  fallbackPollMs = DEFAULT_REALTIME_FALLBACK_POLL_MS,
}: {
  children: ReactNode;
  fallbackPollMs?: number;
}) {
  const services = useServices();
  const [state, dispatch] = useReducer(workspaceReducer, initialWorkspaceState);
  const callSignaling = useDirectCallSignaling(services, state, dispatch);
  const abortControllers = useRef(new Map<string, AbortController>());
  const uploadRequests = useRef(new Map<string, UploadRequest>());
  const processedRealtimeEventIds = useRef(new Set<string>());
  const previousConnection = useRef<RealtimeConnectionState>("idle");
  const sessionGeneration = useRef(0);
  const dirtyRefresh = useRef({
    workspace: false,
    relationships: false,
    conversations: false,
    servers: false,
  });
  const workspaceRefresh = useRef<Promise<void> | null>(null);
  const relationshipRefresh = useRef<Promise<void> | null>(null);
  const conversationRefresh = useRef<Promise<void> | null>(null);
  const serverRefresh = useRef<Promise<void> | null>(null);
  const notificationContext = useRef<{
    user: UserProfile | null;
    conversationScopes: Set<string>;
    conversations: Map<string, ConversationSummary>;
    servers: CommunityServer[];
  }>({ user: null, conversationScopes: new Set(), conversations: new Map(), servers: [] });
  const announce = useUiStore((store) => store.announce);

  const unreadCount = state.authStatus === "ready" ? totalUnread(state.snapshot) : 0;
  useEffect(() => {
    services.calls.setAccount?.(state.session?.user.id ?? null);
  }, [services.calls, state.session?.user.id]);
  useEffect(() => {
    void services.platform.setUnreadBadge?.(unreadCount).catch(() => undefined);
  }, [services.platform, unreadCount]);

  useEffect(
    () =>
      services.platform.onNotificationClick?.((target) => {
        const context = notificationContext.current;
        if (target.userId !== context.user?.id) return;
        const allowed = target.serverId
          ? context.servers.some(
              (server) =>
                server.id === target.serverId &&
                server.channels.some((channel) => channel.id === target.scopeId),
            )
          : context.conversations.has(target.scopeId);
        if (!allowed) return;
        const route = target.serverId
          ? `/app/server/${encodeURIComponent(target.serverId)}/${encodeURIComponent(target.scopeId)}`
          : `/app/dm/${encodeURIComponent(target.scopeId)}`;
        window.location.hash = `${route}?message=${encodeURIComponent(target.messageId)}&at=${globalThis.crypto.randomUUID()}`;
      }),
    [services.platform],
  );

  useEffect(() => {
    notificationContext.current = {
      user: state.session?.user ?? null,
      conversationScopes: new Set(
        state.snapshot.conversations.map((conversation) => conversation.id),
      ),
      conversations: new Map(
        state.snapshot.conversations.map((conversation) => [conversation.id, conversation]),
      ),
      servers: state.snapshot.servers,
    };
  }, [state.session?.user, state.snapshot.conversations, state.snapshot.servers]);

  const fetchWorkspaceSnapshot = useCallback(
    async (userId: string): Promise<WorkspaceSnapshot> => {
      const [friends, requests, conversations, servers] = await Promise.all([
        services.friends.listFriends(),
        services.friends.listRequests(),
        services.conversations.listConversations(),
        services.servers.listServers(),
      ]);
      const scopes = [
        ...conversations,
        ...servers.flatMap((server) =>
          server.channels.filter((channel) => channel.kind === "text"),
        ),
      ];
      const pages = await mapConcurrent(scopes, async (scope) => {
        const page = await services.messages.listMessages(scope.id);
        const messages = new Map(page.items.map((message) => [message.id, message]));
        const cursors = new Set<string>();
        let cursor = page.nextCursor;
        while (
          cursor &&
          !cursors.has(cursor) &&
          [...messages.values()].filter(
            (message) => message.author.id !== userId && !message.deletedAt,
          ).length < scope.unreadCount
        ) {
          cursors.add(cursor);
          const older = await services.messages.listMessages(scope.id, cursor);
          older.items.forEach((message) => messages.set(message.id, message));
          cursor = older.nextCursor;
        }
        const items: ChatMessage[] = [...messages.values()].sort(
          (first, second) =>
            first.createdAt.localeCompare(second.createdAt) || first.id.localeCompare(second.id),
        );
        return [scope.id, { items }] as const;
      });
      const messagesByScope = Object.fromEntries(
        pages.map(([scopeId, page]) => [scopeId, page.items]),
      );
      return { friends, requests, conversations, servers, messagesByScope };
    },
    [services],
  );

  const refreshWorkspace = useCallback((): Promise<void> => {
    dirtyRefresh.current.workspace = true;
    if (workspaceRefresh.current) return workspaceRefresh.current;
    const generation = sessionGeneration.current;
    const refresh = (async () => {
      await Promise.resolve(); // Coalesce synchronous events before issuing a request.
      do {
        dirtyRefresh.current.workspace = false;
        const userId = notificationContext.current.user?.id;
        if (!userId) return;
        const snapshot = await fetchWorkspaceSnapshot(userId);
        if (generation !== sessionGeneration.current) return;
        if (!dirtyRefresh.current.workspace) dispatch({ type: "refresh", snapshot });
      } while (dirtyRefresh.current.workspace);
    })().finally(() => {
      if (workspaceRefresh.current === refresh) workspaceRefresh.current = null;
    });
    workspaceRefresh.current = refresh;
    return refresh;
  }, [fetchWorkspaceSnapshot]);

  const refreshRelationships = useCallback((): Promise<void> => {
    dirtyRefresh.current.relationships = true;
    if (workspaceRefresh.current) dirtyRefresh.current.workspace = true;
    if (relationshipRefresh.current) return relationshipRefresh.current;
    const generation = sessionGeneration.current;
    const refresh = (async () => {
      await Promise.resolve(); // Coalesce synchronous events before issuing a request.
      do {
        dirtyRefresh.current.relationships = false;
        const [friends, requests] = await Promise.all([
          services.friends.listFriends(),
          services.friends.listRequests(),
        ]);
        if (generation !== sessionGeneration.current) return;
        dispatch({ type: "set-friends", friends, requests });
      } while (dirtyRefresh.current.relationships);
    })().finally(() => {
      if (relationshipRefresh.current === refresh) relationshipRefresh.current = null;
    });
    relationshipRefresh.current = refresh;
    return refresh;
  }, [services]);

  const refreshConversations = useCallback((): Promise<void> => {
    dirtyRefresh.current.conversations = true;
    if (workspaceRefresh.current) dirtyRefresh.current.workspace = true;
    if (conversationRefresh.current) return conversationRefresh.current;
    const generation = sessionGeneration.current;
    const refresh = (async () => {
      await Promise.resolve(); // Coalesce synchronous events before issuing a request.
      do {
        dirtyRefresh.current.conversations = false;
        const conversations = await services.conversations.listConversations();
        if (generation !== sessionGeneration.current) return;
        dispatch({ type: "set-conversations", conversations });
      } while (dirtyRefresh.current.conversations);
    })().finally(() => {
      if (conversationRefresh.current === refresh) conversationRefresh.current = null;
    });
    conversationRefresh.current = refresh;
    return refresh;
  }, [services]);

  const refreshServers = useCallback((): Promise<void> => {
    dirtyRefresh.current.servers = true;
    if (workspaceRefresh.current) dirtyRefresh.current.workspace = true;
    if (serverRefresh.current) return serverRefresh.current;
    const generation = sessionGeneration.current;
    const refresh = (async () => {
      await Promise.resolve(); // Coalesce synchronous events before issuing a request.
      do {
        dirtyRefresh.current.servers = false;
        const servers = await services.servers.listServers();
        if (generation !== sessionGeneration.current) return;
        dispatch({ type: "set-servers", servers });
      } while (dirtyRefresh.current.servers);
    })().finally(() => {
      if (serverRefresh.current === refresh) serverRefresh.current = null;
    });
    serverRefresh.current = refresh;
    return refresh;
  }, [services]);

  const refreshSelectedState = useCallback(
    () =>
      Promise.all([refreshRelationships(), refreshConversations(), refreshServers()]).then(
        () => undefined,
      ),
    [refreshConversations, refreshRelationships, refreshServers],
  );

  const loadWorkspace = useCallback(
    async (session: Session) => {
      dispatch({ type: "loading", session });
      const snapshot = await fetchWorkspaceSnapshot(session.user.id);
      dispatch({ type: "ready", session, snapshot });
      await services.realtime.connect();
    },
    [fetchWorkspaceSnapshot, services.realtime],
  );

  useEffect(() => {
    let active = true;
    const controllers = abortControllers.current;
    void services.auth
      .restoreSession()
      .then(async (session) => {
        if (!active) return;
        if (!session) dispatch({ type: "anonymous" });
        else await loadWorkspace(session);
      })
      .catch(() => {
        if (active) dispatch({ type: "anonymous" });
      });
    const unsubscribeState = services.realtime.subscribeState((connection) => {
      if (!active) return;
      const previous = previousConnection.current;
      previousConnection.current = connection;
      dispatch({ type: "connection", state: connection });
      if (
        connection === "connected" &&
        (previous === "offline" || previous === "reconnecting" || previous === "failed")
      ) {
        void refreshWorkspace().catch(() => undefined);
      }
    });
    const unsubscribeEvents = services.realtime.subscribe((event) => {
      if (!active) return;
      if (processedRealtimeEventIds.current.has(event.id)) return;
      processedRealtimeEventIds.current.add(event.id);
      if (processedRealtimeEventIds.current.size > 2048) {
        const oldest = processedRealtimeEventIds.current.values().next().value;
        if (oldest) processedRealtimeEventIds.current.delete(oldest);
      }
      if (event.type === "message.pin_updated") {
        const { message_id: messageId, scope_id: scopeId, is_pinned: isPinned } = event.data;
        if (
          typeof messageId === "string" &&
          typeof scopeId === "string" &&
          typeof isPinned === "boolean"
        )
          dispatch({ type: "message-pin", scopeId, messageId, isPinned });
        return;
      }
      if (event.type === "message.deleted" && typeof event.data.message_id === "string")
        dispatch({ type: "invalidate-reply", messageId: event.data.message_id });
      if (event.type === "user.profile_updated") {
        if (isUserProfile(event.data.user))
          dispatch({ type: "update-profile", user: event.data.user });
      } else if (
        event.type === "message.created" ||
        event.type === "message.updated" ||
        event.type === "message.deleted" ||
        event.type === "reaction.added" ||
        event.type === "reaction.removed"
      ) {
        const message = event.data.message;
        if (isChatMessage(message)) {
          dispatch({ type: "confirm-message", message });
          const context = notificationContext.current;
          const policy = context.user
            ? (useNotifications.getState().policies[context.user.id] ?? defaultNotificationPolicy)
            : defaultNotificationPolicy;
          const conversation = context.conversations.get(message.scopeId);
          const server = context.servers.find((item) =>
            item.channels.some((channel) => channel.id === message.scopeId),
          );
          const channel = server?.channels.find((item) => item.id === message.scopeId);
          const mode = resolveNotificationMode(policy, {
            id: message.scopeId,
            serverId: server?.id,
            muted: conversation?.muted ?? channel?.muted ?? true,
          });
          const isMention = context.user
            ? isDirectMention(message.content, context.user.username)
            : false;
          const shouldNotify =
            event.type === "message.created" &&
            Boolean(context.user) &&
            message.author.id !== context.user?.id &&
            !message.deletedAt &&
            !document.hasFocus() &&
            (mode === "all" || (mode === "mentions" && isMention));
          if (shouldNotify) {
            void services.platform
              .showNotification({
                title: policy.preview ? message.author.displayName.slice(0, 80) : "OrbitChat",
                body: policy.preview
                  ? (message.content.trim() || "Sent an attachment").slice(0, 240)
                  : isMention
                    ? "You were mentioned"
                    : "New message",
                target: {
                  userId: context.user!.id,
                  scopeId: message.scopeId,
                  messageId: message.id,
                  ...(server ? { serverId: server.id } : {}),
                },
              })
              .catch(() => undefined);
          }
          if (event.type === "message.created" || event.type === "message.deleted")
            void Promise.all([refreshConversations(), refreshServers()]).catch(() => undefined);
        }
      } else if (event.type === "typing.started" || event.type === "typing.stopped") {
        const typing = readTypingEvent(event.data);
        if (typing)
          dispatch({
            type: "typing-event",
            ...typing,
            typing: event.type === "typing.started",
          });
      } else if (
        event.type === "friend.requested" ||
        event.type === "friend.request.accepted" ||
        event.type === "friend.request.rejected" ||
        event.type === "friend.removed" ||
        event.type === "user.blocked"
      ) {
        void refreshRelationships().catch(() => undefined);
      } else if (event.type === "conversation.created" || event.type === "conversation.updated") {
        void refreshConversations().catch(() => undefined);
      } else if (event.type === "read_state.updated") {
        void Promise.all([refreshConversations(), refreshServers()]).catch(() => undefined);
      } else if (
        event.type === "server.updated" ||
        event.type === "member.joined" ||
        event.type === "member.updated" ||
        event.type === "member.left" ||
        event.type === "channel.created" ||
        event.type === "channel.updated" ||
        event.type === "channel.deleted" ||
        event.type === "role.updated"
      ) {
        void refreshServers().catch(() => undefined);
      }
    });
    return () => {
      active = false;
      unsubscribeState();
      unsubscribeEvents();
      controllers.forEach((controller) => controller.abort());
      void services.realtime.disconnect();
    };
  }, [
    loadWorkspace,
    refreshConversations,
    refreshRelationships,
    refreshServers,
    refreshWorkspace,
    services,
  ]);

  useEffect(() => {
    if (state.authStatus !== "ready" || state.connection === "connected" || fallbackPollMs <= 0) {
      return;
    }
    const interval = window.setInterval(() => {
      void refreshSelectedState().catch(() => undefined);
    }, fallbackPollMs);
    return () => window.clearInterval(interval);
  }, [fallbackPollMs, refreshSelectedState, state.authStatus, state.connection]);

  useEffect(() => {
    if (state.connection === "reconnecting") announce("Connection lost. Reconnecting.");
    if (state.connection === "connected" && state.authStatus === "ready")
      announce("Connected to OrbitChat.");
  }, [announce, state.authStatus, state.connection]);

  const servers = state.snapshot.servers;
  useEffect(() => {
    if (state.authStatus !== "ready") return;
    const call = services.calls.getSnapshot();
    if (call.resourceType !== "voice_channel" || !call.resourceId || call.status === "idle") return;
    const accessible = servers.some((server) =>
      server.channels.some((channel) => channel.id === call.resourceId),
    );
    if (!accessible) void services.calls.leave().catch(() => undefined);
  }, [servers, services.calls, state.authStatus]);

  useEffect(() => {
    if (state.authStatus !== "ready") return;
    const deadlines = servers
      .map((server) => server.timeoutRefreshAt)
      .filter((value): value is number => typeof value === "number");
    if (!deadlines.length) return;
    // The server decides expiry; refresh shortly after its server-relative deadline, and at
    // least a second later so a still-active timeout re-arms instead of looping.
    const delay = Math.min(Math.max(Math.min(...deadlines) - Date.now(), 0) + 1000, 2_147_000_000);
    const timer = window.setTimeout(() => void refreshServers().catch(() => undefined), delay);
    return () => window.clearTimeout(timer);
  }, [refreshServers, servers, state.authStatus]);

  const authenticate = useCallback(
    async (operation: () => Promise<Session>): Promise<boolean> => {
      sessionGeneration.current += 1;
      dispatch({ type: "authenticating" });
      try {
        const session = await operation();
        await loadWorkspace(session);
        return true;
      } catch (error) {
        dispatch({
          type: "error",
          message: userFacingError(error),
          fieldErrors: error instanceof ApiClientError ? error.fieldErrors : {},
        });
        return false;
      }
    },
    [loadWorkspace],
  );

  const runUpload = useCallback(
    async (id: string, input: UploadRequest): Promise<Attachment | null> => {
      dispatch({ type: "upload", action: { type: "start", id } });
      const controller = new AbortController();
      const signal = input.signal
        ? AbortSignal.any([controller.signal, input.signal])
        : controller.signal;
      abortControllers.current.set(id, controller);
      try {
        const attachment = await services.uploads.upload(
          input,
          (progress) => {
            dispatch({ type: "upload", action: { type: "progress", id, progress } });
          },
          signal,
        );
        signal.throwIfAborted();
        dispatch({ type: "upload", action: { type: "complete", id, attachment } });
        uploadRequests.current.delete(id);
        return attachment;
      } catch (error) {
        if (signal.aborted) {
          dispatch({ type: "upload", action: { type: "cancel", id } });
          uploadRequests.current.delete(id);
        } else
          dispatch({
            type: "upload",
            action: { type: "fail", id, error: userFacingError(error) },
          });
        return null;
      } finally {
        abortControllers.current.delete(id);
      }
    },
    [services],
  );

  const value = useMemo<WorkspaceContextValue>(() => {
    return {
      state,
      login: (input) => authenticate(() => services.auth.login(input)),
      register: (input) => authenticate(() => services.auth.register(input)),
      logout: async (allSessions = false) => {
        sessionGeneration.current += 1;
        await callSignaling.endDirectCall();
        if (allSessions) await services.auth.logoutAll();
        else await services.auth.logout();
        await services.platform.clearSession();
        await services.realtime.disconnect();
        dispatch({ type: "logout" });
      },
      prepareForUpdate: async () => {
        await callSignaling.endDirectCall();
        await services.calls.leave();
        await services.realtime.disconnect();
      },
      updateProfile: async (input) => {
        const user = await services.users.updateProfile(input);
        dispatch({ type: "update-profile", user });
        return user;
      },
      updateAvatar: async (attachmentId) => {
        const user = await services.users.updateAvatar(attachmentId);
        dispatch({ type: "update-profile", user });
        return user;
      },
      refreshRelationships,
      refreshServers,
      searchUsers: (query) => services.users.searchUsers(query),
      sendFriendRequest: async (userId) => {
        await services.friends.sendRequest(userId);
        await refreshRelationships();
      },
      acceptFriendRequest: async (requestId) => {
        await services.friends.acceptRequest(requestId);
        await refreshRelationships();
      },
      declineFriendRequest: async (requestId) => {
        await services.friends.declineRequest(requestId);
        await refreshRelationships();
      },
      cancelFriendRequest: async (requestId) => {
        await services.friends.cancelRequest(requestId);
        await refreshRelationships();
      },
      removeFriend: async (userId) => {
        await services.friends.removeFriend(userId);
        await refreshRelationships();
      },
      openConversation: async (userId) => {
        const conversation = await services.conversations.openOrCreate(userId);
        const conversations = await services.conversations.listConversations();
        dispatch({ type: "set-conversations", conversations });
        if (!(conversation.id in state.snapshot.messagesByScope)) {
          const page = await services.messages.listMessages(conversation.id);
          dispatch({ type: "set-messages", scopeId: conversation.id, messages: page.items });
        }
        return conversation;
      },
      createServer: async (name) => {
        try {
          const server = await services.servers.createServer(name);
          dispatch({ type: "set-servers", servers: await services.servers.listServers() });
          return server;
        } catch (error) {
          dispatch({ type: "error", message: userFacingError(error) });
          return null;
        }
      },
      joinServer: async (code) => {
        try {
          const server = await services.servers.joinInvitation(code);
          dispatch({ type: "set-servers", servers: await services.servers.listServers() });
          return server;
        } catch (error) {
          dispatch({ type: "error", message: userFacingError(error) });
          return null;
        }
      },
      sendMessage: async (scopeId, content, attachmentIds = [], existingClientNonce) => {
        if (!state.session) return "failed";
        const clientNonce = existingClientNonce ?? globalThis.crypto.randomUUID();
        const optimistic = createOptimisticMessage({
          scopeId,
          content,
          clientNonce,
          author: state.session.user,
          createdAt: new Date().toISOString(),
        });
        if (state.replyTo?.scopeId === scopeId) {
          optimistic.replyTo = {
            id: state.replyTo.id,
            authorId: state.replyTo.author.id,
            authorName: state.replyTo.author.displayName,
            excerpt: (state.replyTo.content || "Attachment").slice(0, 160),
          };
        }
        if (
          state.snapshot.messagesByScope[scopeId]?.some(
            (message) => message.clientNonce === clientNonce,
          )
        )
          dispatch({ type: "retry-message", scopeId, clientNonce });
        else dispatch({ type: "optimistic-message", message: optimistic });
        try {
          const confirmed = await services.messages.sendMessage({
            scopeId,
            content,
            clientNonce,
            ...(optimistic.replyTo ? { replyToId: optimistic.replyTo.id } : {}),
            ...(attachmentIds.length ? { attachmentIds } : {}),
          });
          dispatch({ type: "confirm-message", message: confirmed });
          dispatch({
            type: "reply-sent",
            ...(optimistic.replyTo ? { messageId: optimistic.replyTo.id } : {}),
          });
          return "sent";
        } catch (error) {
          const wait = serverSlowmodeWait(error);
          if (wait !== null) {
            const channel = state.snapshot.servers
              .flatMap((server) => server.channels)
              .find((item) => item.id === scopeId);
            const receivedAt = performance.now();
            dispatch({
              type: "slowmode-blocked",
              scopeId,
              clientNonce,
              receivedAt,
              deadline: receivedAt + wait,
              ...(channel?.slowmodeSeconds === undefined
                ? {}
                : { intervalSeconds: channel.slowmodeSeconds }),
            });
            return "slowmode";
          }
          dispatch({ type: "fail-message", scopeId, clientNonce });
          return "failed";
        }
      },
      retryMessage: async (message) => {
        if (!message.clientNonce) return;
        dispatch({
          type: "retry-message",
          scopeId: message.scopeId,
          clientNonce: message.clientNonce,
        });
        try {
          const confirmed = await services.messages.sendMessage({
            scopeId: message.scopeId,
            content: message.content,
            clientNonce: message.clientNonce,
            ...(message.replyTo ? { replyToId: message.replyTo.id } : {}),
            ...(message.attachments.length
              ? { attachmentIds: message.attachments.map((attachment) => attachment.id) }
              : {}),
          });
          dispatch({ type: "confirm-message", message: confirmed });
        } catch (error) {
          const wait = serverSlowmodeWait(error);
          if (wait !== null) {
            const channel = state.snapshot.servers
              .flatMap((server) => server.channels)
              .find((item) => item.id === message.scopeId);
            const receivedAt = performance.now();
            dispatch({
              type: "slowmode-blocked",
              scopeId: message.scopeId,
              clientNonce: message.clientNonce,
              receivedAt,
              deadline: receivedAt + wait,
              ...(channel?.slowmodeSeconds === undefined
                ? {}
                : { intervalSeconds: channel.slowmodeSeconds }),
            });
            return;
          }
          dispatch({
            type: "fail-message",
            scopeId: message.scopeId,
            clientNonce: message.clientNonce,
          });
        }
      },
      editMessage: async (messageId, content) => {
        dispatch({
          type: "replace-message",
          message: await services.messages.editMessage(messageId, content),
        });
      },
      deleteMessage: async (messageId) => {
        dispatch({
          type: "replace-message",
          message: await services.messages.deleteMessage(messageId),
        });
      },
      moderatorDeleteMessage: async (messageId, reason) => {
        const message = await services.messages.moderatorDeleteMessage(messageId, reason);
        dispatch({ type: "replace-message", message });
        dispatch({ type: "invalidate-reply", messageId });
      },
      toggleReaction: async (messageId, emoji) => {
        try {
          dispatch({
            type: "replace-message",
            message: await services.messages.toggleReaction(messageId, emoji),
          });
        } catch (error) {
          dispatch({ type: "error", message: userFacingError(error) });
        }
      },
      setMessagePinned: async (scopeId, messageId, isPinned) => {
        if (isPinned) await services.messages.pinMessage(messageId);
        else await services.messages.unpinMessage(messageId);
        dispatch({ type: "message-pin", scopeId, messageId, isPinned });
      },
      loadEarlier: async (scopeId, stopAfterMessageId) => {
        const page = await services.messages.listMessages(scopeId, "older");
        dispatch({ type: "prepend-messages", scopeId, messages: [...page.items].reverse() });
        return {
          hasMore: Boolean(page.nextCursor),
          targetFound: Boolean(
            stopAfterMessageId && page.items.some((item) => item.id === stopAfterMessageId),
          ),
        };
      },
      markRead: async (scopeId, messageId) => {
        if (state.snapshot.conversations.some((conversation) => conversation.id === scopeId))
          await services.conversations.markRead(scopeId, messageId);
        dispatch({ type: "mark-read", scopeId });
      },
      setReply: (message) => dispatch({ type: "reply", message }),
      queueUpload: async (input) => {
        const id = globalThis.crypto.randomUUID();
        const item: UploadItem = {
          id,
          name: input.name,
          contentType: input.contentType,
          size: input.size,
          purpose: input.purpose ?? "attachment",
          progress: 0,
          status: "queued",
        };
        const validation = validateUpload(item);
        if (validation) {
          dispatch({ type: "error", message: validation });
          return null;
        }
        uploadRequests.current.set(id, input);
        dispatch({ type: "upload", action: { type: "enqueue", item } });
        return runUpload(id, input);
      },
      retryUpload: async (id) => {
        const input = uploadRequests.current.get(id);
        if (!input) return null;
        dispatch({ type: "upload", action: { type: "retry", id } });
        return runUpload(id, input);
      },
      cancelUpload: (id) => {
        abortControllers.current.get(id)?.abort();
        dispatch({ type: "upload", action: { type: "cancel", id } });
      },
      ...callSignaling,
      clearError: () => dispatch({ type: "clear-error" }),
    };
  }, [
    authenticate,
    callSignaling,
    refreshRelationships,
    refreshServers,
    services,
    state,
    runUpload,
  ]);

  return <WorkspaceContext.Provider value={value}>{children}</WorkspaceContext.Provider>;
}

export function useWorkspace(): WorkspaceContextValue {
  const value = useContext(WorkspaceContext);
  if (!value) throw new Error("WorkspaceProvider is missing");
  return value;
}
