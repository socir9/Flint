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
  RealtimeConnectionState,
  Session,
  UploadItem,
  UserProfile,
  WorkspaceSnapshot,
} from "../domain/models";
import { isChatMessage, readTypingEvent } from "../domain/guards";
import {
  createOptimisticMessage,
  failOptimisticMessage,
  reconcileOptimisticMessage,
  replaceCanonicalMessage,
  retryOptimisticMessage,
} from "../features/messages/optimistic";
import { uploadQueueReducer, validateUpload } from "../features/uploads/upload-queue";
import { useServices } from "../services/context";
import type { LoginInput, RegistrationInput, UploadRequest } from "../services/ports";
import { usePreferences } from "./preferences";
import { useUiStore } from "./ui";

export interface WorkspaceState {
  authStatus: "restoring" | "anonymous" | "authenticating" | "loading-workspace" | "ready";
  session: Session | null;
  snapshot: WorkspaceSnapshot;
  connection: RealtimeConnectionState;
  error: string | null;
  uploads: UploadItem[];
  replyTo: ChatMessage | null;
  typingUsers: Record<string, string[]>;
  unreadMarkers: Record<string, number>;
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
  uploads: [],
  replyTo: null,
  typingUsers: {},
  unreadMarkers: {},
};

export type WorkspaceAction =
  | { type: "anonymous" }
  | { type: "authenticating" }
  | { type: "loading"; session: Session }
  | { type: "ready"; session: Session; snapshot: WorkspaceSnapshot }
  | { type: "logout" }
  | { type: "error"; message: string }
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
  | { type: "fail-message"; scopeId: string; clientNonce: string }
  | { type: "retry-message"; scopeId: string; clientNonce: string }
  | { type: "replace-message"; message: ChatMessage }
  | { type: "reply"; message: ChatMessage | null }
  | { type: "upload"; action: Parameters<typeof uploadQueueReducer>[1] }
  | { type: "typing"; scopeId: string; users: string[] }
  | { type: "typing-event"; scopeId: string; userId: string; typing: boolean };

export function workspaceReducer(state: WorkspaceState, action: WorkspaceAction): WorkspaceState {
  switch (action.type) {
    case "anonymous":
      return { ...initialWorkspaceState, authStatus: "anonymous", connection: "idle" };
    case "authenticating":
      return { ...state, authStatus: "authenticating", error: null };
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
    case "logout":
      return { ...initialWorkspaceState, authStatus: "anonymous" };
    case "error":
      return {
        ...state,
        authStatus: state.session ? "ready" : "anonymous",
        error: action.message,
      };
    case "clear-error":
      return { ...state, error: null };
    case "connection":
      return { ...state, connection: action.state };
    case "set-friends":
      return {
        ...state,
        snapshot: { ...state.snapshot, friends: action.friends, requests: action.requests },
      };
    case "set-conversations":
      return { ...state, snapshot: { ...state.snapshot, conversations: action.conversations } };
    case "set-servers":
      return { ...state, snapshot: { ...state.snapshot, servers: action.servers } };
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
      const existing = state.snapshot.messagesByScope[action.message.scopeId] ?? [];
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
  }
}

interface WorkspaceContextValue {
  state: WorkspaceState;
  login: (input: LoginInput) => Promise<boolean>;
  register: (input: RegistrationInput) => Promise<boolean>;
  logout: (allSessions?: boolean) => Promise<void>;
  updateProfile: (
    input: Pick<UserProfile, "displayName" | "bio" | "customStatus">,
  ) => Promise<UserProfile>;
  updateAvatar: (attachmentId: string) => Promise<UserProfile>;
  refreshRelationships: () => Promise<void>;
  searchUsers: (query: string) => Promise<UserProfile[]>;
  sendFriendRequest: (userId: string) => Promise<void>;
  acceptFriendRequest: (requestId: string) => Promise<void>;
  declineFriendRequest: (requestId: string) => Promise<void>;
  cancelFriendRequest: (requestId: string) => Promise<void>;
  removeFriend: (userId: string) => Promise<void>;
  openConversation: (userId: string) => Promise<ConversationSummary>;
  createServer: (name: string) => Promise<CommunityServer | null>;
  joinServer: (code: string) => Promise<CommunityServer | null>;
  sendMessage: (scopeId: string, content: string, attachmentIds?: string[]) => Promise<void>;
  retryMessage: (message: ChatMessage) => Promise<void>;
  editMessage: (messageId: string, content: string) => Promise<void>;
  deleteMessage: (messageId: string) => Promise<void>;
  toggleReaction: (messageId: string, emoji: string) => Promise<void>;
  loadEarlier: (scopeId: string) => Promise<void>;
  markRead: (scopeId: string, messageId: string) => Promise<void>;
  setReply: (message: ChatMessage | null) => void;
  queueUpload: (input: UploadRequest) => Promise<Attachment | null>;
  retryUpload: (id: string) => Promise<Attachment | null>;
  cancelUpload: (id: string) => void;
  clearError: () => void;
}

const WorkspaceContext = createContext<WorkspaceContextValue | null>(null);

function userFacingError(error: unknown): string {
  if (error instanceof Error && error.message) return error.message;
  return "Something went wrong. Please try again.";
}

export function WorkspaceProvider({ children }: { children: ReactNode }) {
  const services = useServices();
  const [state, dispatch] = useReducer(workspaceReducer, initialWorkspaceState);
  const abortControllers = useRef(new Map<string, AbortController>());
  const uploadRequests = useRef(new Map<string, UploadRequest>());
  const processedRealtimeEventIds = useRef(new Set<string>());
  const notificationContext = useRef<{
    user: UserProfile | null;
    conversationScopes: Set<string>;
  }>({ user: null, conversationScopes: new Set() });
  const announce = useUiStore((store) => store.announce);

  useEffect(() => {
    notificationContext.current = {
      user: state.session?.user ?? null,
      conversationScopes: new Set(
        state.snapshot.conversations.map((conversation) => conversation.id),
      ),
    };
  }, [state.session?.user, state.snapshot.conversations]);

  const loadWorkspace = useCallback(
    async (session: Session) => {
      dispatch({ type: "loading", session });
      const [friends, requests, conversations, servers] = await Promise.all([
        services.friends.listFriends(),
        services.friends.listRequests(),
        services.conversations.listConversations(),
        services.servers.listServers(),
      ]);
      const scopes = [
        ...conversations.map((conversation) => conversation.id),
        ...servers.flatMap((server) =>
          server.channels.filter((channel) => channel.kind === "text").map((channel) => channel.id),
        ),
      ];
      const pages = await Promise.all(
        scopes.map(
          async (scopeId) => [scopeId, await services.messages.listMessages(scopeId)] as const,
        ),
      );
      const messagesByScope = Object.fromEntries(
        pages.map(([scopeId, page]) => [scopeId, page.items]),
      );
      dispatch({
        type: "ready",
        session,
        snapshot: { friends, requests, conversations, servers, messagesByScope },
      });
      await services.realtime.connect();
    },
    [services],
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
      if (active) dispatch({ type: "connection", state: connection });
    });
    const unsubscribeEvents = services.realtime.subscribe((event) => {
      if (!active) return;
      if (processedRealtimeEventIds.current.has(event.id)) return;
      processedRealtimeEventIds.current.add(event.id);
      if (processedRealtimeEventIds.current.size > 2048) {
        const oldest = processedRealtimeEventIds.current.values().next().value;
        if (oldest) processedRealtimeEventIds.current.delete(oldest);
      }
      if (
        event.type === "message.created" ||
        event.type === "message.updated" ||
        event.type === "message.deleted" ||
        event.type === "reaction.updated"
      ) {
        const message = event.data.message;
        if (isChatMessage(message)) {
          dispatch({ type: "confirm-message", message });
          const context = notificationContext.current;
          const preferences = usePreferences.getState();
          const content = message.content.toLocaleLowerCase();
          const replyAuthor = message.replyTo?.authorName.toLocaleLowerCase();
          const isMention = context.user
            ? content.includes(`@${context.user.username.toLocaleLowerCase()}`) ||
              content.includes(`@${context.user.displayName.toLocaleLowerCase()}`) ||
              replyAuthor === context.user.username.toLocaleLowerCase() ||
              replyAuthor === context.user.displayName.toLocaleLowerCase()
            : false;
          const shouldNotify =
            event.type === "message.created" &&
            preferences.desktopNotifications &&
            message.author.id !== context.user?.id &&
            !window.location.hash.endsWith(`/${message.scopeId}`) &&
            (context.conversationScopes.has(message.scopeId) ||
              (preferences.mentionNotifications && isMention));
          if (shouldNotify) {
            void services.platform
              .showNotification({
                title: message.author.displayName.slice(0, 80),
                body: (message.content.trim() || "Sent an attachment").slice(0, 240),
              })
              .catch(() => undefined);
          }
        }
      } else if (event.type === "typing.started" || event.type === "typing.stopped") {
        const typing = readTypingEvent(event.data);
        if (typing)
          dispatch({
            type: "typing-event",
            ...typing,
            typing: event.type === "typing.started",
          });
      }
    });
    return () => {
      active = false;
      unsubscribeState();
      unsubscribeEvents();
      controllers.forEach((controller) => controller.abort());
      void services.realtime.disconnect();
    };
  }, [loadWorkspace, services]);

  useEffect(() => {
    if (state.connection === "reconnecting") announce("Connection lost. Reconnecting.");
    if (state.connection === "connected" && state.authStatus === "ready")
      announce("Connected to OrbitChat.");
  }, [announce, state.authStatus, state.connection]);

  const authenticate = useCallback(
    async (operation: () => Promise<Session>): Promise<boolean> => {
      dispatch({ type: "authenticating" });
      try {
        const session = await operation();
        await loadWorkspace(session);
        return true;
      } catch (error) {
        dispatch({ type: "error", message: userFacingError(error) });
        return false;
      }
    },
    [loadWorkspace],
  );

  const refreshRelationships = useCallback(async () => {
    const [friends, requests] = await Promise.all([
      services.friends.listFriends(),
      services.friends.listRequests(),
    ]);
    dispatch({ type: "set-friends", friends, requests });
  }, [services]);

  const value = useMemo<WorkspaceContextValue>(() => {
    async function runUpload(id: string, input: UploadRequest): Promise<Attachment | null> {
      dispatch({ type: "upload", action: { type: "start", id } });
      const controller = new AbortController();
      abortControllers.current.set(id, controller);
      try {
        const attachment = await services.uploads.upload(
          input,
          (progress) => dispatch({ type: "upload", action: { type: "progress", id, progress } }),
          controller.signal,
        );
        dispatch({ type: "upload", action: { type: "complete", id, attachment } });
        uploadRequests.current.delete(id);
        return attachment;
      } catch (error) {
        if (controller.signal.aborted) dispatch({ type: "upload", action: { type: "cancel", id } });
        else
          dispatch({
            type: "upload",
            action: { type: "fail", id, error: userFacingError(error) },
          });
        return null;
      } finally {
        abortControllers.current.delete(id);
      }
    }

    return {
      state,
      login: (input) => authenticate(() => services.auth.login(input)),
      register: (input) => authenticate(() => services.auth.register(input)),
      logout: async (allSessions = false) => {
        if (allSessions) await services.auth.logoutAll();
        else await services.auth.logout();
        await services.platform.clearSession();
        await services.realtime.disconnect();
        dispatch({ type: "logout" });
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
      sendMessage: async (scopeId, content, attachmentIds = []) => {
        if (!state.session) return;
        const clientNonce = globalThis.crypto.randomUUID();
        const optimistic = createOptimisticMessage({
          scopeId,
          content,
          clientNonce,
          author: state.session.user,
          createdAt: new Date().toISOString(),
        });
        dispatch({ type: "optimistic-message", message: optimistic });
        dispatch({ type: "reply", message: null });
        try {
          const confirmed = await services.messages.sendMessage({
            scopeId,
            content,
            clientNonce,
            ...(state.replyTo ? { replyToId: state.replyTo.id } : {}),
            ...(attachmentIds.length ? { attachmentIds } : {}),
          });
          dispatch({ type: "confirm-message", message: confirmed });
        } catch {
          dispatch({ type: "fail-message", scopeId, clientNonce });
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
        } catch {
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
      toggleReaction: async (messageId, emoji) => {
        dispatch({
          type: "replace-message",
          message: await services.messages.toggleReaction(messageId, emoji),
        });
      },
      loadEarlier: async (scopeId) => {
        const page = await services.messages.listMessages(scopeId, "older");
        dispatch({ type: "prepend-messages", scopeId, messages: page.items });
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
      clearError: () => dispatch({ type: "clear-error" }),
    };
  }, [authenticate, refreshRelationships, services, state]);

  return <WorkspaceContext.Provider value={value}>{children}</WorkspaceContext.Provider>;
}

export function useWorkspace(): WorkspaceContextValue {
  const value = useContext(WorkspaceContext);
  if (!value) throw new Error("WorkspaceProvider is missing");
  return value;
}
