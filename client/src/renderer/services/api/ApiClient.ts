import { AsyncGate, mapConcurrent } from "../../../shared/concurrency";
import type { components } from "../../generated/openapi";
import type { RealtimeEnvelope } from "../../generated/realtime";
import type {
  Attachment,
  CallResourceType,
  Channel,
  ChatMessage,
  CommunityServer,
  ConversationSummary,
  FriendRequest,
  MediaToken,
  MessagePage,
  Session,
  ServerRole,
  UserProfile,
} from "../../domain/models";
import type { OrbitChatPlatformApi } from "../../../shared/ipc";
import type {
  AuthenticationService,
  Invitation,
  InvitationInput,
  ChannelInput,
  ChannelUpdateInput,
  DirectCall,
  DirectCallCommand,
  ChannelsService,
  ConversationsService,
  FriendsService,
  LoginInput,
  MediaTokensService,
  MessageSearchInput,
  MessageSearchPage,
  MessagesService,
  PinnedMessagesPage,
  RegistrationInput,
  RolesService,
  RoleUpdateInput,
  SearchScope,
  SendMessageInput,
  ServerAuditFilters,
  ServerAuditPage,
  ServerBanPage,
  ServersService,
  UploadRequest,
  UploadsService,
  UsersService,
} from "../ports";

type Schemas = components["schemas"];
type AuthResponse = Schemas["AuthResponse"];
type UserResponse = Schemas["UserResponse"];
type UserProfileResponse = Schemas["UserProfileResponse"];
type FriendRequestResponse = Schemas["FriendRequestResponse"];
type DirectConversationResponse = Schemas["DirectConversationResponse"];
type ServerResponse = Schemas["ServerResponse"];
type ServerMemberResponse = Schemas["ServerMemberResponse"];
type ChannelResponse = Schemas["ChannelResponse"];
type RoleResponse = Schemas["RoleResponse"];
type MessageResponse = Schemas["MessageResponse"];
type UploadResponse = Schemas["UploadResponse"];
type UploadPrepareResponse = Schemas["UploadPrepareResponse"];
type ErrorEnvelope = Schemas["ErrorEnvelope"];

export class ApiClientError extends Error {
  public constructor(
    message: string,
    public readonly status: number,
    public readonly code: string,
    public readonly fieldErrors: Record<string, string> = {},
    public readonly details: Readonly<Record<string, unknown>> = {},
  ) {
    super(message);
    this.name = "ApiClientError";
  }
}

function initials(value: string): string {
  return (
    value
      .split(/\s+/u)
      .filter(Boolean)
      .slice(0, 2)
      .map((part) => part[0]?.toLocaleUpperCase() ?? "")
      .join("") || "OC"
  );
}

function profileFromUser(user: UserResponse | UserProfileResponse): UserProfile {
  const profile = user as Partial<UserProfileResponse>;
  return {
    id: user.id,
    username: user.username,
    displayName: user.display_name,
    initials: initials(user.display_name),
    bio: profile.bio ?? "",
    ...(user.avatar_storage_id ? { avatarStorageId: user.avatar_storage_id } : {}),
    status: "online",
    ...(profile.status_text ? { customStatus: profile.status_text } : {}),
  };
}

function defaultPermissions() {
  return {
    viewChannel: true,
    sendMessages: true,
    attachFiles: true,
    manageMessages: false,
    connectVoice: true,
    shareVideo: true,
    shareScreen: true,
  };
}

function channelFromResponse(channel: ChannelResponse): Channel {
  return {
    id: channel.id,
    serverId: channel.server_id,
    name: channel.name,
    kind: channel.type,
    categoryId: channel.category_id,
    position: channel.position,
    ...(channel.topic ? { topic: channel.topic } : {}),
    slowmodeSeconds: channel.slowmode_seconds,
    unreadCount: 0,
    muted: false,
    permissions: defaultPermissions(),
  };
}

function roleFromResponse(role: RoleResponse): ServerRole {
  return {
    id: role.id,
    serverId: role.server_id,
    name: role.name,
    position: role.position,
    permissions: role.permissions,
    managed: role.managed,
  };
}

function attachmentFromUpload(upload: UploadResponse): Attachment {
  const contentType = upload.detected_content_type ?? upload.claimed_content_type;
  return {
    id: upload.id,
    filename: upload.filename,
    contentType,
    size: upload.actual_size ?? upload.expected_size,
    kind: upload.voice
      ? "voice"
      : contentType.startsWith("image/")
        ? "image"
        : contentType.startsWith("audio/")
          ? "audio"
          : "file",
    ...(upload.voice ? { durationMs: upload.voice.duration_ms } : {}),
    ...(upload.voice?.waveform ? { waveform: [...upload.voice.waveform] } : {}),
  };
}

export interface ApiClientOptions {
  baseUrl: string;
  platform: OrbitChatPlatformApi;
  fetchImplementation?: typeof fetch;
}

export class ApiClient
  implements
    AuthenticationService,
    UsersService,
    FriendsService,
    ConversationsService,
    ServersService,
    RolesService,
    ChannelsService,
    MessagesService,
    UploadsService,
    MediaTokensService
{
  private readonly network = new AsyncGate(6, 128);
  private readonly uploadQueue = new AsyncGate(2, 8);
  private sessionAbort = new AbortController();
  private readonly baseUrl: URL;
  private readonly fetchImplementation: typeof fetch;
  private accessToken: string | null = null;
  private session: Session | null = null;
  private pendingRefresh: Promise<Session> | null = null;
  private readonly profileCache = new Map<string, UserProfile>();
  private readonly conversationIds = new Set<string>();
  private readonly channelIds = new Set<string>();
  private readonly cursors = new Map<string, string>();
  private readonly messages = new Map<string, ChatMessage>();

  public constructor(private readonly options: ApiClientOptions) {
    const normalized = options.baseUrl.endsWith("/") ? options.baseUrl : `${options.baseUrl}/`;
    this.baseUrl = new URL(normalized);
    if (!/^https?:$/u.test(this.baseUrl.protocol))
      throw new Error("API URL must use HTTP or HTTPS.");
    this.fetchImplementation =
      options.fetchImplementation ?? ((input, init) => globalThis.fetch(input, init));
  }

  public realtimeUrl(): string {
    const url = new URL("realtime", this.baseUrl);
    url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
    return url.toString();
  }

  public realtimeTargetKind(scopeId: string): "channel" | "conversation" {
    return this.channelIds.has(scopeId) ? "channel" : "conversation";
  }

  public normalizeRealtimeEvent(event: RealtimeEnvelope): RealtimeEnvelope {
    if (event.type === "user.profile_updated") {
      const candidate = event.data.user;
      if (!candidate || typeof candidate !== "object") return event;
      const user = candidate as Partial<UserResponse>;
      if (
        typeof user.id !== "string" ||
        typeof user.username !== "string" ||
        typeof user.display_name !== "string" ||
        typeof user.created_at !== "string" ||
        !(user.avatar_storage_id === null || typeof user.avatar_storage_id === "string")
      )
        return event;
      const previous = this.profileCache.get(user.id);
      const profile = this.cacheProfile({
        ...profileFromUser(user as UserResponse),
        bio: previous?.bio ?? "",
        status: previous?.status ?? "offline",
        ...(previous?.customStatus ? { customStatus: previous.customStatus } : {}),
      });
      return { ...event, data: { user: profile } };
    }
    if (
      ![
        "message.created",
        "message.updated",
        "message.deleted",
        "reaction.added",
        "reaction.removed",
      ].includes(event.type)
    )
      return event;
    if (event.type === "message.deleted" && typeof event.data.message_id === "string") {
      const previous = this.messages.get(event.data.message_id);
      if (!previous) return event;
      const message = {
        ...previous,
        content: "",
        attachments: [],
        reactions: [],
        deletedAt:
          typeof event.data.deleted_at === "string" ? event.data.deleted_at : event.occurred_at,
      };
      this.messages.set(message.id, message);
      return { ...event, data: { ...event.data, message } };
    }
    const candidate = event.data.message;
    if (!candidate || typeof candidate !== "object") return event;
    const response = candidate as Partial<MessageResponse>;
    const scopeId = response.channel_id ?? response.direct_conversation_id;
    if (!scopeId || typeof response.id !== "string" || typeof response.author_id !== "string")
      return event;
    const author = this.profileCache.get(response.author_id) ?? {
      id: response.author_id,
      username: "unknown",
      displayName: "Unknown user",
      initials: "?",
      bio: "",
      status: "offline" as const,
    };
    return {
      ...event,
      data: {
        ...event.data,
        message: this.mapMessageResponse(response as MessageResponse, author),
      },
    };
  }

  public async realtimeToken(): Promise<string> {
    if (!this.accessToken || !this.session || Date.parse(this.session.expiresAt) <= Date.now())
      await this.refresh();
    if (!this.accessToken) throw new Error("No authenticated OrbitChat session is available.");
    return this.accessToken;
  }

  public async restoreSession(): Promise<Session | null> {
    try {
      return await this.refresh();
    } catch (error) {
      if (error instanceof ApiClientError && error.status === 401) return null;
      throw error;
    }
  }

  public async login(input: LoginInput): Promise<Session> {
    this.clearAuthentication();
    const signal = this.sessionAbort.signal;
    const response = await this.request<AuthResponse>("auth/login", {
      method: "POST",
      body: {
        username: input.identifier,
        password: input.password,
        device_name: "OrbitChat Desktop",
      },
      retryAuthentication: false,
    });
    return this.acceptAuthentication(response, signal);
  }

  public async register(input: RegistrationInput): Promise<Session> {
    this.clearAuthentication();
    const signal = this.sessionAbort.signal;
    const response = await this.request<AuthResponse>("auth/register", {
      method: "POST",
      body: {
        username: input.username,
        display_name: input.displayName,
        password: input.password,
        device_name: "OrbitChat Desktop",
      },
      retryAuthentication: false,
    });
    return this.acceptAuthentication(response, signal);
  }

  public async logout(): Promise<void> {
    await this.request<void>("auth/logout", { method: "POST" });
    this.clearAuthentication();
  }

  public async logoutAll(): Promise<void> {
    await this.request<void>("auth/logout-all", { method: "POST" });
    this.clearAuthentication();
  }

  public async getProfile(userId: string): Promise<UserProfile> {
    const cached = this.profileCache.get(userId);
    if (cached) return cached;
    const response = await this.request<UserResponse>(`users/${encodeURIComponent(userId)}`);
    return this.cacheProfile(profileFromUser(response));
  }

  public async updateProfile(
    input: Pick<UserProfile, "displayName" | "bio" | "customStatus">,
  ): Promise<UserProfile> {
    const response = await this.request<UserProfileResponse>("users/me", {
      method: "PATCH",
      body: {
        display_name: input.displayName,
        bio: input.bio,
        status_text: input.customStatus ?? null,
      },
    });
    return this.cacheProfile(profileFromUser(response));
  }

  public async updateAvatar(attachmentId: string): Promise<UserProfile> {
    const response = await this.request<UserProfileResponse>("users/me", {
      method: "PATCH",
      body: { avatar_upload_id: attachmentId },
    });
    return this.cacheProfile(profileFromUser(response));
  }

  public async searchUsers(query: string): Promise<UserProfile[]> {
    const response = await this.request<{ items: UserResponse[] }>(
      `users/search?q=${encodeURIComponent(query)}`,
    );
    return response.items.map((item) => this.cacheProfile(profileFromUser(item)));
  }

  public async listFriends(): Promise<UserProfile[]> {
    const response = await this.request<{ items: Array<{ user: UserResponse }> }>("friends");
    return response.items.map((item) => this.cacheProfile(profileFromUser(item.user)));
  }

  public async listRequests(): Promise<FriendRequest[]> {
    const response = await this.request<{ items: FriendRequestResponse[] }>("friends/requests");
    return response.items
      .filter((item) => item.state === "pending")
      .map((item) => ({
        id: item.id,
        direction: item.direction,
        user: this.cacheProfile(
          profileFromUser(item.direction === "incoming" ? item.sender : item.recipient),
        ),
        createdAt: item.created_at,
      }));
  }

  public async sendRequest(userId: string): Promise<FriendRequest> {
    return this.friendRequest(
      await this.request<FriendRequestResponse>("friends/requests", {
        method: "POST",
        body: { recipient_id: userId },
      }),
    );
  }

  public async acceptRequest(requestId: string): Promise<UserProfile> {
    const response = await this.request<FriendRequestResponse>(
      `friends/requests/${encodeURIComponent(requestId)}/accept`,
      { method: "POST" },
    );
    const currentId = this.session?.user.id;
    return this.cacheProfile(
      profileFromUser(response.sender.id === currentId ? response.recipient : response.sender),
    );
  }

  public async declineRequest(requestId: string): Promise<void> {
    await this.request(`friends/requests/${encodeURIComponent(requestId)}/reject`, {
      method: "POST",
    });
  }

  public cancelRequest(requestId: string): Promise<void> {
    void requestId;
    return Promise.reject(
      new Error("Cancelling outgoing friend requests is not supported by the server contract."),
    );
  }

  public async removeFriend(userId: string): Promise<void> {
    await this.request(`friends/${encodeURIComponent(userId)}`, { method: "DELETE" });
  }

  public async listDirectCalls(): Promise<DirectCall[]> {
    const response = await this.request<Schemas["DirectCallsResponse"]>("media/direct-calls");
    return [...response.items];
  }

  public commandDirectCall(
    conversationId: string,
    command: DirectCallCommand,
  ): Promise<DirectCall> {
    return this.request(`media/direct-calls/${encodeURIComponent(conversationId)}`, {
      method: "POST",
      body: command,
    });
  }

  public async listConversations(): Promise<ConversationSummary[]> {
    const response = await this.request<{ items: DirectConversationResponse[] }>(
      "direct-conversations",
    );
    return mapConcurrent(response.items, (item) => this.conversationFromResponse(item));
  }

  public async openOrCreate(userId: string): Promise<ConversationSummary> {
    return this.conversationFromResponse(
      await this.request<DirectConversationResponse>("direct-conversations", {
        method: "POST",
        body: { participant_id: userId },
      }),
    );
  }

  public async markRead(conversationId: string, messageId: string): Promise<void> {
    await this.request(`direct-conversations/${encodeURIComponent(conversationId)}/read-state`, {
      method: "PUT",
      body: { last_read_message_id: messageId },
    });
  }

  public async listServers(): Promise<CommunityServer[]> {
    const response = await this.request<{ items: ServerResponse[] }>("servers");
    return mapConcurrent(response.items, (item) => this.serverFromResponse(item));
  }

  public async listRoles(serverId: string): Promise<ServerRole[]> {
    const response = await this.request<{ items: RoleResponse[] }>(
      `servers/${encodeURIComponent(serverId)}/roles`,
    );
    return response.items.map(roleFromResponse);
  }

  public async updateRole(roleId: string, input: RoleUpdateInput): Promise<ServerRole> {
    const response = await this.request<RoleResponse>(`roles/${encodeURIComponent(roleId)}`, {
      method: "PATCH",
      body: {
        ...(input.name !== undefined ? { name: input.name } : {}),
        ...(input.permissions !== undefined ? { permissions: input.permissions } : {}),
      },
    });
    return roleFromResponse(response);
  }

  public async createServer(name: string): Promise<CommunityServer> {
    return this.serverFromResponse(
      await this.request<ServerResponse>("servers", { method: "POST", body: { name } }),
    );
  }

  public async joinInvitation(code: string): Promise<CommunityServer> {
    const response = await this.request<{ server: ServerResponse }>(
      `invites/${encodeURIComponent(code)}/join`,
      { method: "POST" },
    );
    return this.serverFromResponse(response.server);
  }

  public createInvitation(serverId: string, input: InvitationInput): Promise<Invitation> {
    return this.request(`servers/${encodeURIComponent(serverId)}/invites`, {
      method: "POST",
      body: input,
    });
  }

  public async listInvitations(serverId: string): Promise<Invitation[]> {
    const response = await this.request<Schemas["InvitesResponse"]>(
      `servers/${encodeURIComponent(serverId)}/invites`,
    );
    return [...response.items];
  }

  public async revokeInvitation(inviteId: string): Promise<void> {
    await this.request(`invites/${encodeURIComponent(inviteId)}`, { method: "DELETE" });
  }

  public async createChannel(serverId: string, input: ChannelInput): Promise<Channel> {
    const response = await this.request<ChannelResponse>(
      `servers/${encodeURIComponent(serverId)}/channels`,
      {
        method: "POST",
        body: {
          type: input.kind,
          name: input.name,
          ...(input.categoryId !== undefined ? { category_id: input.categoryId } : {}),
          ...(input.position !== undefined ? { position: input.position } : {}),
        },
      },
    );
    this.channelIds.add(response.id);
    return channelFromResponse(response);
  }

  public async updateChannel(channelId: string, input: ChannelUpdateInput): Promise<Channel> {
    const body = {
      ...(input.name !== undefined ? { name: input.name } : {}),
      ...(Object.prototype.hasOwnProperty.call(input, "categoryId")
        ? { category_id: input.categoryId }
        : {}),
      ...(input.position !== undefined ? { position: input.position } : {}),
      ...(input.slowmodeSeconds !== undefined ? { slowmode_seconds: input.slowmodeSeconds } : {}),
      ...(input.reason !== undefined ? { reason: input.reason } : {}),
    };
    const response = await this.request<ChannelResponse>(
      `channels/${encodeURIComponent(channelId)}`,
      { method: "PATCH", body },
    );
    this.channelIds.add(response.id);
    return channelFromResponse(response);
  }

  public async deleteChannel(channelId: string): Promise<void> {
    await this.request<void>(`channels/${encodeURIComponent(channelId)}`, { method: "DELETE" });
    this.channelIds.delete(channelId);
  }

  public async updateSlowmode(
    channelId: string,
    seconds: number,
    reason?: string,
  ): Promise<Channel> {
    const response = await this.request<ChannelResponse>(
      `channels/${encodeURIComponent(channelId)}`,
      {
        method: "PATCH",
        body: { slowmode_seconds: seconds, ...(reason ? { reason } : {}) },
      },
    );
    return channelFromResponse(response);
  }

  public async listMembers(serverId: string): Promise<UserProfile[]> {
    return (await this.fetchMembers(serverId)).map((item) =>
      this.cacheProfile(profileFromUser(item.user)),
    );
  }

  public async kickMember(serverId: string, memberId: string, reason?: string): Promise<void> {
    await this.request(this.memberPath(serverId, memberId, "kick"), {
      method: "POST",
      body: reason ? { reason } : {},
    });
  }

  public async banMember(serverId: string, memberId: string, reason?: string): Promise<void> {
    await this.request(this.memberPath(serverId, memberId, "ban"), {
      method: "POST",
      body: reason ? { reason } : {},
    });
  }

  public async timeoutMember(
    serverId: string,
    memberId: string,
    durationSeconds: number,
    reason?: string,
  ): Promise<void> {
    await this.request<ServerMemberResponse>(this.memberPath(serverId, memberId, "timeout"), {
      method: "PUT",
      body: { duration_seconds: durationSeconds, ...(reason ? { reason } : {}) },
    });
  }

  public async removeMemberTimeout(
    serverId: string,
    memberId: string,
    reason?: string,
  ): Promise<void> {
    await this.request<ServerMemberResponse>(this.memberPath(serverId, memberId, "timeout"), {
      method: "DELETE",
      ...(reason ? { body: { reason } } : {}),
    });
  }

  public listAuditLogs(
    serverId: string,
    filters: ServerAuditFilters = {},
    cursor?: string,
  ): Promise<ServerAuditPage> {
    const query = new URLSearchParams({ limit: "50" });
    if (filters.action) query.set("action", filters.action);
    if (filters.actorId) query.set("actor_id", filters.actorId);
    if (filters.targetType) query.set("target_type", filters.targetType);
    if (filters.targetId) query.set("target_id", filters.targetId);
    if (filters.after) query.set("after", filters.after);
    if (filters.before) query.set("before", filters.before);
    if (cursor) query.set("cursor", cursor);
    return this.request(`servers/${encodeURIComponent(serverId)}/audit-logs?${query}`);
  }

  public listBans(serverId: string, search = "", cursor?: string): Promise<ServerBanPage> {
    const query = new URLSearchParams({ limit: "50" });
    if (search.trim()) query.set("search", search.trim());
    if (cursor) query.set("cursor", cursor);
    return this.request(`servers/${encodeURIComponent(serverId)}/bans?${query}`);
  }

  public async unbanMember(serverId: string, userId: string, reason?: string): Promise<void> {
    await this.request(
      `servers/${encodeURIComponent(serverId)}/bans/${encodeURIComponent(userId)}/unban`,
      { method: "POST", body: reason ? { reason } : {} },
    );
  }

  private memberPath(serverId: string, memberId: string, action: string): string {
    return `servers/${encodeURIComponent(serverId)}/members/${encodeURIComponent(memberId)}/${action}`;
  }

  private async fetchMembers(serverId: string): Promise<readonly ServerMemberResponse[]> {
    return (
      await this.request<{ items: ServerMemberResponse[] }>(
        `servers/${encodeURIComponent(serverId)}/members`,
      )
    ).items;
  }

  public async listChannels(serverId: string): Promise<Channel[]> {
    const response = await this.request<{ items: ChannelResponse[] }>(
      `servers/${encodeURIComponent(serverId)}/channels`,
    );
    return mapConcurrent(response.items, async (item) => {
      this.channelIds.add(item.id);
      const channel = channelFromResponse(item);
      if (item.type === "text")
        channel.unreadCount =
          (
            await this.request<Schemas["UnreadStateResponse"]>(
              `channels/${encodeURIComponent(item.id)}/read-state`,
            )
          )?.unread_count ?? 0;
      return channel;
    });
  }

  public async listMessages(scopeId: string, cursor?: string): Promise<MessagePage> {
    const base = this.messageScopePath(scopeId);
    const selectedCursor = cursor === "older" ? this.cursors.get(scopeId) : cursor;
    const response = await this.request<{ items: MessageResponse[]; next_cursor: string | null }>(
      `${base}?limit=50${selectedCursor ? `&cursor=${encodeURIComponent(selectedCursor)}` : ""}`,
    );
    if (response.next_cursor) this.cursors.set(scopeId, response.next_cursor);
    const items = await mapConcurrent(response.items, (item) => this.messageFromResponse(item));
    return { items, ...(response.next_cursor ? { nextCursor: response.next_cursor } : {}) };
  }

  public async sendMessage(input: SendMessageInput): Promise<ChatMessage> {
    return this.messageFromResponse(
      await this.request<MessageResponse>(this.messageScopePath(input.scopeId), {
        method: "POST",
        headers: { "Idempotency-Key": input.clientNonce },
        body: {
          content: input.content || null,
          client_nonce: input.clientNonce,
          reply_to_id: input.replyToId ?? null,
          attachment_ids: input.attachmentIds ?? [],
        },
      }),
    );
  }

  public async editMessage(messageId: string, content: string): Promise<ChatMessage> {
    return this.messageFromResponse(
      await this.request<MessageResponse>(`messages/${encodeURIComponent(messageId)}`, {
        method: "PATCH",
        body: { content },
      }),
    );
  }

  public async deleteMessage(messageId: string): Promise<ChatMessage> {
    await this.request(`messages/${encodeURIComponent(messageId)}`, { method: "DELETE" });
    return this.messageFromResponse(
      await this.request<MessageResponse>(`messages/${encodeURIComponent(messageId)}`),
    );
  }

  public async moderatorDeleteMessage(messageId: string, reason?: string): Promise<ChatMessage> {
    await this.request(`messages/${encodeURIComponent(messageId)}/moderator-delete`, {
      method: "POST",
      body: reason ? { reason } : {},
    });
    return this.messageFromResponse(
      await this.request<MessageResponse>(`messages/${encodeURIComponent(messageId)}`),
    );
  }

  public async searchMessages(input: MessageSearchInput): Promise<MessageSearchPage> {
    const query = new URLSearchParams({ limit: "25" });
    if (input.query?.trim()) query.set("q", input.query.trim());
    if (input.authorId) query.set("author_id", input.authorId);
    if (input.scope?.kind === "channel") query.set("channel_id", input.scope.id);
    if (input.scope?.kind === "conversation") query.set("conversation_id", input.scope.id);
    if (input.hasAttachments) query.set("has_attachments", "true");
    if (input.after) query.set("after", input.after);
    if (input.before) query.set("before", input.before);
    if (input.cursor) query.set("cursor", input.cursor);
    const page = await this.request<Schemas["MessageSearchResponse"]>(`messages/search?${query}`);
    return {
      items: page.items.map((item) => {
        if (item.channel_id) this.channelIds.add(item.channel_id);
        return {
          messageId: item.message_id,
          scope: item.channel_id
            ? { kind: "channel" as const, id: item.channel_id }
            : { kind: "conversation" as const, id: item.direct_conversation_id ?? "" },
          ...(item.server_id ? { serverId: item.server_id } : {}),
          ...(item.server_name ? { serverName: item.server_name } : {}),
          scopeName: item.scope_name,
          authorId: item.author_id,
          author: item.author ? this.cacheProfile(profileFromUser(item.author)) : null,
          createdAt: item.created_at,
          excerpt: item.excerpt,
          attachmentCount: item.attachment_count ?? 0,
          ...(item.attachment_summaries?.length
            ? {
                attachmentSummaries: item.attachment_summaries.map((attachment) => ({
                  filename: attachment.filename,
                  kind: attachment.kind,
                })),
              }
            : {}),
        };
      }),
      ...(page.next_cursor ? { nextCursor: page.next_cursor } : {}),
    };
  }

  public async listPinnedMessages(
    scope: SearchScope,
    cursor?: string,
  ): Promise<PinnedMessagesPage> {
    const path =
      scope.kind === "channel"
        ? `channels/${encodeURIComponent(scope.id)}/pins`
        : `direct-conversations/${encodeURIComponent(scope.id)}/pins`;
    const query = new URLSearchParams({ limit: "50", ...(cursor ? { cursor } : {}) });
    const page = await this.request<Schemas["PinnedMessagesResponse"]>(`${path}?${query}`);
    return {
      items: page.items.map((item) => ({
        messageId: item.message_id,
        scope: { kind: item.scope_kind, id: item.scope_id },
        scopeName: item.scope_name,
        ...(item.server_id ? { serverId: item.server_id } : {}),
        ...(item.server_name ? { serverName: item.server_name } : {}),
        authorId: item.author_id,
        author: item.author ? this.cacheProfile(profileFromUser(item.author)) : null,
        createdAt: item.created_at,
        content: item.content,
        deletedAt: item.deleted_at,
        pinnedAt: item.pinned_at,
      })),
      ...(page.next_cursor ? { nextCursor: page.next_cursor } : {}),
    };
  }

  public async pinMessage(messageId: string): Promise<void> {
    await this.request<Schemas["MessagePinResponse"]>(
      `messages/${encodeURIComponent(messageId)}/pin`,
      { method: "PUT" },
    );
  }

  public async unpinMessage(messageId: string): Promise<void> {
    await this.request(`messages/${encodeURIComponent(messageId)}/pin`, { method: "DELETE" });
  }

  public async listReactionUsers(messageId: string, emoji: string, cursor?: string) {
    const query = new URLSearchParams({ limit: "25", ...(cursor ? { cursor } : {}) });
    const page = await this.request<Schemas["ReactionUsersResponse"]>(
      `messages/${encodeURIComponent(messageId)}/reactions/${encodeURIComponent(emoji)}/users?${query}`,
    );
    return {
      items: page.items.map((item) => ({
        userId: item.user_id,
        user: item.user ? this.cacheProfile(profileFromUser(item.user)) : null,
      })),
      ...(page.next_cursor ? { nextCursor: page.next_cursor } : {}),
    };
  }

  public async toggleReaction(messageId: string, emoji: string): Promise<ChatMessage> {
    const current = this.messages.get(messageId);
    const reacted = current?.reactions.some((item) => item.emoji === emoji && item.reactedByMe);
    await this.request(
      `messages/${encodeURIComponent(messageId)}/reactions${reacted ? `/${encodeURIComponent(emoji)}` : ""}`,
      { method: reacted ? "DELETE" : "POST", ...(reacted ? {} : { body: { emoji } }) },
    );
    return this.messageFromResponse(
      await this.request<MessageResponse>(`messages/${encodeURIComponent(messageId)}`),
    );
  }

  public async upload(
    request: UploadRequest,
    onProgress: (progress: number) => void,
    signal: AbortSignal,
  ): Promise<Attachment> {
    const combined = AbortSignal.any([
      signal,
      this.sessionAbort.signal,
      AbortSignal.timeout(120_000),
    ]);
    return this.uploadQueue.run(() => this.performUpload(request, onProgress, combined), combined);
  }

  private async performUpload(
    request: UploadRequest,
    onProgress: (progress: number) => void,
    signal: AbortSignal,
  ): Promise<Attachment> {
    signal.throwIfAborted();
    if (!request.targetId && request.purpose !== "avatar")
      throw new Error("Uploads require an active conversation or channel.");
    if (!request.source) throw new Error("The selected file is no longer available.");
    const blob = await this.readUploadSource(request, signal);
    if (blob.size !== request.size) throw new Error("The selected file changed before upload.");
    const checksum = await crypto.subtle.digest("SHA-256", await blob.arrayBuffer());
    signal.throwIfAborted();
    const checksumHex = [...new Uint8Array(checksum)]
      .map((value) => value.toString(16).padStart(2, "0"))
      .join("");
    const target = request.targetId ? this.realtimeTargetKind(request.targetId) : null;
    const prepared = await this.request<UploadPrepareResponse>("uploads/prepare", {
      signal,
      method: "POST",
      body: {
        filename: request.name,
        content_type: request.contentType,
        size: request.size,
        checksum_sha256: checksumHex,
        purpose:
          request.purpose === "avatar"
            ? "avatar"
            : request.purpose === "voice-message"
              ? "voice_message"
              : "attachment",
        ...(request.purpose === "avatar"
          ? {}
          : target === "channel"
            ? { channel_id: request.targetId }
            : { conversation_id: request.targetId }),
      },
    });
    await this.uploadToStorage(prepared, blob, request.name, onProgress, signal);
    const completed = await this.request<UploadResponse>(
      `uploads/${encodeURIComponent(prepared.id)}/complete`,
      { method: "POST", body: {}, signal },
    );
    onProgress(1);
    return attachmentFromUpload(completed);
  }

  public async download(attachmentId: string): Promise<Uint8Array> {
    const response = await this.rawRequest(`uploads/${encodeURIComponent(attachmentId)}/content`);
    return new Uint8Array(await response.arrayBuffer());
  }

  public async getMediaToken(
    resourceId: string,
    resourceType: CallResourceType = "voice_channel",
  ): Promise<MediaToken> {
    const response = await this.request<Schemas["MediaTokenResponse"]>("media/token", {
      method: "POST",
      body: {
        resource_type: resourceType,
        resource_id: resourceId,
        publish_sources: ["microphone", "camera", "screen_share", "screen_share_audio"],
      },
    });
    return {
      url: response.server_url,
      token: response.participant_token,
      room: response.room_name,
      expiresAt: response.expires_at,
    };
  }

  private refresh(): Promise<Session> {
    if (this.pendingRefresh) return this.pendingRefresh;
    const signal = this.sessionAbort.signal;
    const pending = this.request<AuthResponse>("auth/refresh", {
      method: "POST",
      retryAuthentication: false,
      signal,
    })
      .then((response) => this.acceptAuthentication(response, signal))
      .finally(() => {
        if (this.pendingRefresh === pending) this.pendingRefresh = null;
      });
    this.pendingRefresh = pending;
    return pending;
  }

  private async acceptAuthentication(
    response: AuthResponse,
    signal: AbortSignal,
  ): Promise<Session> {
    signal.throwIfAborted();
    this.accessToken = response.access_token;
    const me = await this.request<UserProfileResponse>("users/me", {
      retryAuthentication: false,
      signal,
    });
    signal.throwIfAborted();
    const user = this.cacheProfile(profileFromUser(me));
    this.session = {
      user,
      accessToken: response.access_token,
      expiresAt: new Date(Date.now() + response.expires_in * 1000).toISOString(),
    };
    return this.session;
  }

  private clearAuthentication(): void {
    this.sessionAbort.abort(new DOMException("Session closed", "AbortError"));
    this.sessionAbort = new AbortController();
    this.accessToken = null;
    this.session = null;
    this.pendingRefresh = null;
    this.profileCache.clear();
    this.conversationIds.clear();
    this.channelIds.clear();
    this.cursors.clear();
    this.messages.clear();
  }

  private cacheProfile(profile: UserProfile): UserProfile {
    this.profileCache.set(profile.id, profile);
    return profile;
  }

  private friendRequest(response: FriendRequestResponse): FriendRequest {
    return {
      id: response.id,
      direction: response.direction,
      user: this.cacheProfile(
        profileFromUser(response.direction === "incoming" ? response.sender : response.recipient),
      ),
      createdAt: response.created_at,
    };
  }

  private async conversationFromResponse(
    response: DirectConversationResponse,
  ): Promise<ConversationSummary> {
    this.conversationIds.add(response.id);
    const currentId = this.session?.user.id;
    const participant =
      response.participants.find((item) => item.id !== currentId) ?? response.participants[0];
    if (!participant) throw new Error("Conversation has no participant.");
    return {
      id: response.id,
      participant: this.cacheProfile(profileFromUser(participant)),
      lastMessage: "No messages yet",
      lastMessageAt: response.last_activity_at,
      unreadCount:
        (
          await this.request<Schemas["UnreadStateResponse"]>(
            `direct-conversations/${encodeURIComponent(response.id)}/read-state`,
          )
        )?.unread_count ?? 0,
      muted: false,
    };
  }

  private async serverFromResponse(response: ServerResponse): Promise<CommunityServer> {
    const [channels, memberItems, capabilities] = await Promise.all([
      this.listChannels(response.id),
      this.fetchMembers(response.id),
      this.request<Schemas["ServerCapabilities"]>(
        `servers/${encodeURIComponent(response.id)}/capabilities`,
      ),
    ]);
    const memberships = memberItems.map((item) => ({
      memberId: item.id,
      userId: item.user.id,
      roleIds: [...item.role_ids],
      ...(item.timeout_until ? { timeoutUntil: item.timeout_until } : {}),
    }));
    // Remaining time is measured on the server clock, so local clock skew cannot strand it.
    const serverNow = Date.parse(capabilities.server_time);
    const remaining = [capabilities.timeout_until, ...memberships.map((item) => item.timeoutUntil)]
      .map((value) => (value ? Date.parse(value) - serverNow : Number.NaN))
      .filter((value) => Number.isFinite(value));
    return {
      id: response.id,
      name: response.name,
      initials: initials(response.name),
      accent: "mint",
      channels,
      members: memberItems.map((item) => this.cacheProfile(profileFromUser(item.user))),
      memberships,
      ownerId: response.owner_id,
      capabilities,
      ...(remaining.length
        ? { timeoutRefreshAt: Date.now() + Math.max(0, Math.min(...remaining)) }
        : {}),
    };
  }

  private messageScopePath(scopeId: string): string {
    return this.channelIds.has(scopeId)
      ? `channels/${encodeURIComponent(scopeId)}/messages`
      : `direct-conversations/${encodeURIComponent(scopeId)}/messages`;
  }

  private async messageFromResponse(response: MessageResponse): Promise<ChatMessage> {
    const scopeId = response.channel_id ?? response.direct_conversation_id;
    if (!scopeId) throw new Error("Message response has no scope.");
    const author = response.author_id
      ? await this.getProfile(response.author_id)
      : {
          id: "system",
          username: "system",
          displayName: "OrbitChat",
          initials: "OC",
          bio: "",
          status: "offline" as const,
        };
    return this.mapMessageResponse(response, author);
  }

  private mapMessageResponse(response: MessageResponse, author: UserProfile): ChatMessage {
    const scopeId = response.channel_id ?? response.direct_conversation_id;
    if (!scopeId) throw new Error("Message response has no scope.");
    const cached = this.messages.get(response.id);
    if (cached?.deletedAt && !response.deleted_at) return cached;
    const grouped = new Map<string, { count: number; reactedByMe: boolean }>();
    const seen = new Set<string>();
    for (const reaction of response.reactions) {
      const key = JSON.stringify([reaction.user_id, reaction.emoji]);
      if (seen.has(key)) continue;
      seen.add(key);
      const current = grouped.get(reaction.emoji) ?? { count: 0, reactedByMe: false };
      grouped.set(reaction.emoji, {
        count: current.count + 1,
        reactedByMe: current.reactedByMe || reaction.user_id === this.session?.user.id,
      });
    }
    const message: ChatMessage = {
      id: response.id,
      ...(response.client_nonce ? { clientNonce: response.client_nonce } : {}),
      scopeId,
      author,
      content: response.content ?? "",
      createdAt: response.created_at,
      ...(response.edited_at ? { editedAt: response.edited_at } : {}),
      ...(response.deleted_at ? { deletedAt: response.deleted_at } : {}),
      ...(response.reply_to_id
        ? {
            replyTo: {
              id: response.reply_to_id,
              ...(response.reply?.author_id ? { authorId: response.reply.author_id } : {}),
              authorName: response.reply?.author_name ?? "Unavailable user",
              excerpt:
                response.reply?.unavailable || !response.reply
                  ? "Original message unavailable"
                  : response.reply.excerpt,
              unavailable: response.reply?.unavailable ?? true,
            },
          }
        : {}),
      reactionsRevision: Math.max(response.reactions_revision ?? 0, cached?.reactionsRevision ?? 0),
      isPinned: response.is_pinned,
      reactions: response.deleted_at
        ? []
        : (cached?.reactionsRevision ?? 0) > (response.reactions_revision ?? 0)
          ? cached!.reactions
          : [...grouped].map(([emoji, value]) => ({ emoji, ...value })),
      attachments: response.attachments.map((item) => ({
        id: item.upload_id,
        filename: item.filename,
        contentType: item.content_type,
        size: item.size,
        kind: item.voice
          ? "voice"
          : item.content_type.startsWith("image/")
            ? "image"
            : item.content_type.startsWith("audio/")
              ? "audio"
              : "file",
        ...(item.voice ? { durationMs: item.voice.duration_ms } : {}),
        ...(item.voice?.waveform ? { waveform: [...item.voice.waveform] } : {}),
      })),
      delivery: "confirmed",
    };
    this.messages.set(message.id, message);
    return message;
  }

  private async readUploadSource(request: UploadRequest, signal: AbortSignal): Promise<Blob> {
    if (request.source?.kind === "blob") return request.source.blob;
    if (request.source?.kind !== "native-handle") throw new Error("Upload source is unavailable.");
    const chunks: ArrayBuffer[] = [];
    let offset = 0;
    while (offset < request.size) {
      signal.throwIfAborted();
      const chunk = await this.options.platform.readFileChunk({
        id: request.source.handleId,
        offset,
        length: Math.min(1024 * 1024, request.size - offset),
      });
      if (chunk.byteLength === 0) throw new Error("The selected file ended unexpectedly.");
      signal.throwIfAborted();
      chunks.push(new Uint8Array(chunk).buffer);
      offset += chunk.byteLength;
    }
    return new Blob(chunks, { type: request.contentType });
  }

  private uploadToStorage(
    prepared: UploadPrepareResponse,
    blob: Blob,
    filename: string,
    onProgress: (progress: number) => void,
    signal: AbortSignal,
  ): Promise<void> {
    return new Promise((resolve, reject) => {
      const request = new XMLHttpRequest();
      const form = new FormData();
      Object.entries(prepared.upload_fields).forEach(([key, value]) => form.append(key, value));
      form.append("file", blob, filename);
      const abort = () => request.abort();
      signal.addEventListener("abort", abort, { once: true });
      request.upload.addEventListener("progress", (event) => {
        if (event.lengthComputable) onProgress(Math.min(0.95, event.loaded / event.total));
      });
      request.addEventListener("load", () => {
        signal.removeEventListener("abort", abort);
        if (request.status >= 200 && request.status < 300) resolve();
        else reject(new Error(`Object storage rejected the upload (${request.status}).`));
      });
      request.addEventListener("error", () => reject(new Error("Object storage is unavailable.")));
      request.addEventListener("abort", () =>
        reject(new DOMException("Upload cancelled", "AbortError")),
      );
      request.open(prepared.upload_method, prepared.upload_url);
      request.send(form);
    });
  }

  private async rawRequest(
    path: string,
    options: {
      method?: string;
      body?: unknown;
      headers?: Record<string, string>;
      retryAuthentication?: boolean;
      signal?: AbortSignal;
    } = {},
  ): Promise<Response> {
    const headers = new Headers(options.headers);
    if (options.body !== undefined) headers.set("Content-Type", "application/json");
    if (this.accessToken) headers.set("Authorization", `Bearer ${this.accessToken}`);
    const signal = AbortSignal.any([
      this.sessionAbort.signal,
      AbortSignal.timeout(30_000),
      ...(options.signal ? [options.signal] : []),
    ]);
    const response = await this.network.run(
      () =>
        this.fetchImplementation(new URL(path, this.baseUrl), {
          signal,
          method: options.method ?? "GET",
          headers,
          credentials: "include",
          ...(options.body === undefined ? {} : { body: JSON.stringify(options.body) }),
        }),
      signal,
    );
    signal.throwIfAborted();
    if (response.status === 401 && options.retryAuthentication !== false && this.accessToken) {
      await this.refresh();
      return this.rawRequest(path, { ...options, retryAuthentication: false });
    }
    if (!response.ok) {
      let error: ErrorEnvelope | undefined;
      try {
        error = (await response.json()) as ErrorEnvelope;
      } catch {
        error = undefined;
      }
      const fieldErrors: Record<string, string> = {};
      if (response.status === 422 && Array.isArray(error?.error?.details)) {
        for (const detail of error.error.details) {
          if (!detail || typeof detail !== "object") continue;
          const item = detail as Record<string, unknown>;
          if (!Array.isArray(item.location) || typeof item.message !== "string") continue;
          const field = item.location
            .filter((part) => typeof part === "string" && part !== "body")
            .join(".");
          if (!field) continue;
          const key = field === "display_name" ? "displayName" : field;
          fieldErrors[key] = [fieldErrors[key], item.message].filter(Boolean).join(" ");
        }
      }
      const labels: Record<string, string> = {
        displayName: "Display name",
        username: "Username",
        password: "Password",
      };
      const validationMessage = Object.entries(fieldErrors)
        .map(([field, reason]) => `${labels[field] ?? field}: ${reason}`)
        .join(" ");
      const slowmodeDetails: Record<string, unknown> = {};
      const details = error?.error?.details;
      if (
        response.status === 429 &&
        error?.error?.code === "channel_slowmode" &&
        details &&
        typeof details === "object" &&
        !Array.isArray(details)
      ) {
        for (const key of ["retry_at", "server_time", "retry_after_seconds"]) {
          const value = (details as Record<string, unknown>)[key];
          if (typeof value === "string" || typeof value === "number") slowmodeDetails[key] = value;
        }
      }
      throw new ApiClientError(
        validationMessage ||
          error?.error?.message ||
          `OrbitChat API request failed (${response.status}).`,
        response.status,
        error?.error?.code ?? "request_failed",
        fieldErrors,
        slowmodeDetails,
      );
    }
    return response;
  }

  private async request<T = unknown>(
    path: string,
    options: {
      method?: string;
      body?: unknown;
      headers?: Record<string, string>;
      retryAuthentication?: boolean;
      signal?: AbortSignal;
    } = {},
  ): Promise<T> {
    const response = await this.rawRequest(path, options);
    if (response.status === 204) return undefined as T;
    return (await response.json()) as T;
  }
}
