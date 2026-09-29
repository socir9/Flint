import type {
  Attachment,
  CallResourceType,
  Channel,
  ChatMessage,
  CommunityServer,
  ConversationSummary,
  FriendRequest,
  MediaDevice,
  MediaToken,
  MessagePage,
  RealtimeConnectionState,
  ServerRole,
  Session,
  UploadItem,
  UserProfile,
  WorkspaceSnapshot,
} from "../../domain/models";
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
  MediaDevicesService,
  MediaTokensService,
  MessageSearchInput,
  MessageSearchPage,
  MessagesService,
  PinnedMessagesPage,
  RealtimeEvent,
  RealtimeService,
  RolesService,
  RoleUpdateInput,
  RegistrationInput,
  ScenarioControls,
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
import { directCallSchema } from "../../features/calls/signaling";
import { registrationErrors } from "../../features/auth/validation";
import { createFixtureSnapshot, currentUser, people } from "./fixtures";

export class MockServiceError extends Error {
  public constructor(
    public readonly code: string,
    message: string,
  ) {
    super(message);
    this.name = "MockServiceError";
  }
}

export interface MockClientOptions {
  latencyMs?: number;
}

const deterministicAvatar =
  "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 96 96'%3E%3Cdefs%3E%3ClinearGradient id='g' x1='0' y1='0' x2='1' y2='1'%3E%3Cstop stop-color='%23087972'/%3E%3Cstop offset='1' stop-color='%2367e8ca'/%3E%3C/linearGradient%3E%3C/defs%3E%3Crect width='96' height='96' rx='28' fill='url(%23g)'/%3E%3Ccircle cx='48' cy='48' r='22' fill='none' stroke='%23fff' stroke-width='6'/%3E%3Ccircle cx='48' cy='48' r='5' fill='%23fff'/%3E%3Cpath d='M18 30c18-18 42-20 62-4' fill='none' stroke='%23fff' stroke-linecap='round' stroke-width='4' opacity='.8'/%3E%3C/svg%3E";

export class DeterministicMockClient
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
    MediaTokensService,
    MediaDevicesService,
    RealtimeService,
    ScenarioControls
{
  private readonly profile = structuredClone(currentUser);
  private workspace = createFixtureSnapshot();
  private session: Session | null = null;
  private connectionState: RealtimeConnectionState = "idle";
  private readonly failures = new Set<string>();
  private readonly eventListeners = new Set<(event: RealtimeEvent) => void>();
  private readonly stateListeners = new Set<(state: RealtimeConnectionState) => void>();
  private readonly uploadItems: UploadItem[] = [];
  private readonly bans = new Map<string, ServerBanPage["items"][number][]>();
  private readonly audit = new Map<string, ServerAuditPage["items"][number][]>();
  private readonly rolesByServer = new Map<string, ServerRole[]>();
  private readonly messagePinDates = new Map<string, string>();
  private idCounter = 100;
  private sequence = 80;
  private readonly latencyMs: number;

  public constructor(options: MockClientOptions = {}) {
    this.latencyMs = options.latencyMs ?? 120;
  }

  private async pause(operation: string, multiplier = 1): Promise<void> {
    await new Promise<void>((resolve) => setTimeout(resolve, this.latencyMs * multiplier));
    if (this.failures.delete(operation)) {
      throw new MockServiceError(
        "simulated_failure",
        "The deterministic scenario asked this operation to fail.",
      );
    }
  }

  private nextId(prefix: string): string {
    this.idCounter += 1;
    return `${prefix}-${this.idCounter}`;
  }

  private auditAction(
    serverId: string,
    action: string,
    targetId: string,
    metadata: Record<string, unknown> = {},
  ): void {
    const entries = this.audit.get(serverId) ?? [];
    entries.unshift({
      id: this.nextId("audit"),
      server_id: serverId,
      actor_id: this.profile.id,
      actor_username: this.profile.username,
      action,
      target_type: "server_member",
      target_id: targetId,
      occurred_at: new Date().toISOString(),
      metadata_safe: metadata,
    });
    this.audit.set(serverId, entries);
  }

  private setConnectionState(state: RealtimeConnectionState): void {
    this.connectionState = state;
    this.stateListeners.forEach((listener) => listener(state));
  }

  private findMessage(messageId: string): { scopeId: string; index: number; message: ChatMessage } {
    for (const [scopeId, messages] of Object.entries(this.workspace.messagesByScope)) {
      const index = messages.findIndex((message) => message.id === messageId);
      const found = messages[index];
      if (found) return { scopeId, index, message: found };
    }
    throw new MockServiceError("not_found", "Message not found");
  }

  private replaceMessage(message: ChatMessage): ChatMessage {
    const found = this.findMessage(message.id);
    this.workspace.messagesByScope[found.scopeId]![found.index] = message;
    return structuredClone(message);
  }

  private emit(type: RealtimeEvent["type"], data: Record<string, unknown>): void {
    this.sequence += 1;
    const event = { id: `event-${this.sequence}`, type, sequence: this.sequence, data };
    this.eventListeners.forEach((listener) => listener(structuredClone(event)));
  }

  public snapshot(): WorkspaceSnapshot {
    return structuredClone(this.workspace);
  }

  public uploads(): UploadItem[] {
    return structuredClone(this.uploadItems);
  }

  public failNext(operation: string): void {
    this.failures.add(operation);
  }

  public async restoreSession(): Promise<Session | null> {
    await this.pause("auth.restore");
    return this.session ? structuredClone(this.session) : null;
  }

  public async login(input: LoginInput): Promise<Session> {
    await this.pause("auth.login");
    if (!input.identifier.trim() || input.password !== "orbit-demo") {
      throw new MockServiceError(
        "invalid_credentials",
        "We could not sign you in with those details.",
      );
    }
    this.session = {
      user: this.profile,
      accessToken: "mock-access-token-not-persistent",
      expiresAt: "2026-07-13T14:00:00.000Z",
    };
    return structuredClone(this.session);
  }

  public async register(input: RegistrationInput): Promise<Session> {
    await this.pause("auth.register");
    if (Object.keys(registrationErrors(input)).length > 0) {
      throw new MockServiceError(
        "validation_failed",
        "Review the highlighted registration details.",
      );
    }
    this.session = {
      user: { ...this.profile, username: input.username, displayName: input.displayName },
      accessToken: "mock-registration-token-not-persistent",
      expiresAt: "2026-07-13T14:00:00.000Z",
    };
    return structuredClone(this.session);
  }

  public async logout(): Promise<void> {
    await this.pause("auth.logout");
    this.session = null;
  }

  public async logoutAll(): Promise<void> {
    await this.pause("auth.logout-all");
    this.session = null;
  }

  public async getProfile(userId: string): Promise<UserProfile> {
    await this.pause("users.get");
    const user = [this.profile, ...people].find((candidate) => candidate.id === userId);
    if (!user) throw new MockServiceError("not_found", "User not found");
    return structuredClone(user);
  }

  public async updateProfile(
    input: Pick<UserProfile, "displayName" | "bio" | "customStatus">,
  ): Promise<UserProfile> {
    await this.pause("users.update");
    Object.assign(this.profile, input);
    return structuredClone(this.profile);
  }

  public async updateAvatar(attachmentId: string): Promise<UserProfile> {
    await this.pause("users.avatar");
    if (!attachmentId.trim()) throw new MockServiceError("validation_failed", "Avatar is missing");
    this.profile.avatarUrl = deterministicAvatar;
    return structuredClone(this.profile);
  }

  public async searchUsers(query: string): Promise<UserProfile[]> {
    await this.pause("users.search");
    const normalized = query.trim().toLowerCase();
    if (!normalized) return [];
    return structuredClone(
      people.filter((person) =>
        `${person.displayName} ${person.username}`.toLowerCase().includes(normalized),
      ),
    );
  }

  public async listFriends(): Promise<UserProfile[]> {
    await this.pause("friends.list");
    return structuredClone(this.workspace.friends);
  }

  public async listRequests(): Promise<FriendRequest[]> {
    await this.pause("friends.requests");
    return structuredClone(this.workspace.requests);
  }

  public async sendRequest(userId: string): Promise<FriendRequest> {
    await this.pause("friends.send");
    const user = people.find((candidate) => candidate.id === userId);
    if (!user) throw new MockServiceError("not_found", "User not found");
    const existing = this.workspace.requests.find((request) => request.user.id === userId);
    if (existing) return structuredClone(existing);
    const request = {
      id: this.nextId("request"),
      direction: "outgoing" as const,
      user,
      createdAt: "2026-07-13T12:00:00.000Z",
    };
    this.workspace.requests.push(request);
    this.emit("friend.requested", { request });
    return structuredClone(request);
  }

  public async acceptRequest(requestId: string): Promise<UserProfile> {
    await this.pause("friends.accept");
    const index = this.workspace.requests.findIndex(
      (request) => request.id === requestId && request.direction === "incoming",
    );
    const request = this.workspace.requests[index];
    if (!request) throw new MockServiceError("not_found", "Friend request not found");
    this.workspace.requests.splice(index, 1);
    this.workspace.friends.push(request.user);
    this.emit("friend.request.accepted", { user: request.user });
    return structuredClone(request.user);
  }

  public async declineRequest(requestId: string): Promise<void> {
    await this.pause("friends.decline");
    this.workspace.requests = this.workspace.requests.filter((request) => request.id !== requestId);
  }

  public async cancelRequest(requestId: string): Promise<void> {
    await this.pause("friends.cancel");
    this.workspace.requests = this.workspace.requests.filter((request) => request.id !== requestId);
  }

  public async removeFriend(userId: string): Promise<void> {
    await this.pause("friends.remove");
    this.workspace.friends = this.workspace.friends.filter((friend) => friend.id !== userId);
  }

  private readonly directCalls = new Map<string, DirectCall>();

  public async listDirectCalls(): Promise<DirectCall[]> {
    await this.pause("calls.list");
    return structuredClone([...this.directCalls.values()]);
  }

  public async commandDirectCall(
    conversationId: string,
    command: DirectCallCommand,
  ): Promise<DirectCall> {
    await this.pause("calls.command");
    if (!this.workspace.conversations.some((item) => item.id === conversationId))
      throw new Error("Conversation not found");
    const previous = this.directCalls.get(conversationId);
    if (
      command.action !== "start" &&
      (!previous ||
        previous.call_id !== command.call_id ||
        !["ringing", "accepted"].includes(previous.state))
    )
      throw new Error("This call is no longer available");
    const call: DirectCall = {
      conversation_id: conversationId,
      call_id: command.call_id,
      caller_id: previous?.caller_id ?? this.profile.id,
      state:
        command.action === "start"
          ? "ringing"
          : command.action === "accept"
            ? "accepted"
            : command.action === "decline"
              ? "declined"
              : "ended",
      expires_at: new Date(Date.now() + 90000).toISOString(),
    };
    this.directCalls.set(conversationId, call);
    return structuredClone(call);
  }

  public async listConversations(): Promise<ConversationSummary[]> {
    await this.pause("conversations.list");
    return structuredClone(this.workspace.conversations);
  }

  public async openOrCreate(userId: string): Promise<ConversationSummary> {
    await this.pause("conversations.open");
    const existing = this.workspace.conversations.find(
      (conversation) => conversation.participant.id === userId,
    );
    if (existing) return structuredClone(existing);
    const participant = people.find((person) => person.id === userId);
    if (!participant) throw new MockServiceError("not_found", "User not found");
    const conversation = {
      id: this.nextId("dm"),
      participant,
      lastMessage: "Start a new conversation",
      lastMessageAt: "2026-07-13T12:00:00.000Z",
      unreadCount: 0,
      muted: false,
    };
    this.workspace.conversations.unshift(conversation);
    this.workspace.messagesByScope[conversation.id] = [];
    return structuredClone(conversation);
  }

  public async markRead(conversationId: string, messageId: string): Promise<void> {
    void messageId;
    await this.pause("conversations.read");
    const conversation = this.workspace.conversations.find(
      (candidate) => candidate.id === conversationId,
    );
    if (conversation) conversation.unreadCount = 0;
  }

  public async listServers(): Promise<CommunityServer[]> {
    await this.pause("servers.list");
    return structuredClone(this.workspace.servers);
  }

  public async createServer(name: string): Promise<CommunityServer> {
    await this.pause("servers.create");
    const id = this.nextId("server");
    const channelId = this.nextId("channel");
    const server: CommunityServer = {
      id,
      name: name.trim(),
      initials: name
        .split(/\s+/u)
        .map((part) => part[0])
        .join("")
        .slice(0, 2)
        .toUpperCase(),
      accent: "sky",
      capabilities: {
        create_invites: true,
        manage_channels: true,
        manage_roles: true,
        manage_invites: true,
        manage_messages: true,
        manage_messages_channel_ids: [channelId],
        kick_members: true,
        ban_members: true,
        moderate_members: true,
        view_audit_log: true,
        timeout_until: null,
        server_time: new Date().toISOString(),
      },
      ownerId: this.profile.id,
      memberships: [{ memberId: this.nextId("member"), userId: this.profile.id }],
      members: [this.profile],
      channels: [
        {
          id: channelId,
          serverId: id,
          name: "welcome",
          kind: "text",
          categoryId: null,
          position: 0,
          slowmodeSeconds: 0,
          unreadCount: 0,
          muted: false,
          permissions: {
            viewChannel: true,
            sendMessages: true,
            attachFiles: true,
            manageMessages: true,
            connectVoice: true,
            shareVideo: true,
            shareScreen: true,
          },
        },
      ],
    };
    this.workspace.servers.push(server);
    this.workspace.messagesByScope[channelId] = [];
    this.rolesByServer.set(id, [
      {
        id: this.nextId("role"),
        serverId: id,
        name: "@everyone",
        position: 0,
        permissions: 0,
        managed: true,
      },
      {
        id: this.nextId("role"),
        serverId: id,
        name: "Community member",
        position: 1,
        permissions: 0,
        managed: false,
      },
    ]);
    return structuredClone(server);
  }

  public async listRoles(serverId: string): Promise<ServerRole[]> {
    await this.pause("roles.list");
    const server = this.workspace.servers.find((item) => item.id === serverId);
    if (!server) throw new MockServiceError("server_not_found", "Server not found");
    if (!server.capabilities?.manage_roles)
      throw new MockServiceError("permission_denied", "Role management denied");
    return structuredClone(this.rolesByServer.get(serverId) ?? []);
  }

  public async updateRole(roleId: string, input: RoleUpdateInput): Promise<ServerRole> {
    await this.pause("roles.update");
    const roles = [...this.rolesByServer.values()].find((items) =>
      items.some((role) => role.id === roleId),
    );
    const role = roles?.find((item) => item.id === roleId);
    if (!role) throw new MockServiceError("role_not_found", "Role not found");
    const server = this.workspace.servers.find((item) => item.id === role.serverId);
    if (!server?.capabilities?.manage_roles)
      throw new MockServiceError("permission_denied", "Role management denied");
    if (role.managed)
      throw new MockServiceError("managed_role", "Managed roles cannot be modified");
    if (input.name !== undefined) role.name = input.name;
    if (input.permissions !== undefined) role.permissions = input.permissions;
    this.auditAction(server.id, "role.updated", role.id, {
      fields: Object.keys(input),
    });
    this.emit("role.updated", { server_id: server.id, role_id: role.id, action: "role.updated" });
    return structuredClone(role);
  }

  public async joinInvitation(code: string): Promise<CommunityServer> {
    await this.pause("servers.join");
    if (code.trim().toUpperCase() !== "ORBIT-2026") {
      throw new MockServiceError("invite_invalid", "That invitation is invalid or has expired.");
    }
    const joined = await this.createServer("Signal Commons");
    const server = this.workspace.servers.find((item) => item.id === joined.id)!;
    const guest = people[1]!;
    server.members.push(guest);
    server.memberships?.push({ memberId: this.nextId("member"), userId: guest.id });
    return structuredClone(server);
  }

  public async listMembers(serverId: string): Promise<UserProfile[]> {
    await this.pause("servers.members");
    const server = this.workspace.servers.find((candidate) => candidate.id === serverId);
    if (!server) throw new MockServiceError("not_found", "Server not found");
    return structuredClone(server.members);
  }

  private moderationTarget(serverId: string, memberId: string, capability: string) {
    const server = this.workspace.servers.find((candidate) => candidate.id === serverId);
    const capabilities = server?.capabilities as Record<string, unknown> | undefined;
    if (!server || capabilities?.[capability] !== true)
      throw new MockServiceError("permission_denied", "You do not have permission for this action");
    const membership = server.memberships?.find((item) => item.memberId === memberId);
    if (!membership) throw new MockServiceError("member_not_found", "Member not found");
    if (membership.userId === this.profile.id || membership.userId === server.ownerId)
      throw new MockServiceError("owner_protected", "This member cannot be moderated");
    return { server, membership };
  }

  private removeMembership(serverId: string, memberId: string, capability: string) {
    const { server, membership } = this.moderationTarget(serverId, memberId, capability);
    server.members = server.members.filter((member) => member.id !== membership.userId);
    server.memberships = server.memberships?.filter((item) => item.memberId !== memberId) ?? [];
    this.emit("member.left", { server_id: serverId, member_id: memberId });
  }

  public async kickMember(serverId: string, memberId: string, reason?: string): Promise<void> {
    await this.pause("servers.kick");
    this.removeMembership(serverId, memberId, "kick_members");
    this.auditAction(serverId, "member.kicked", memberId, reason ? { reason } : {});
  }

  public async banMember(serverId: string, memberId: string, reason?: string): Promise<void> {
    await this.pause("servers.ban");
    const { server, membership } = this.moderationTarget(serverId, memberId, "ban_members");
    const target = server.members.find((member) => member.id === membership.userId);
    if (!target) throw new MockServiceError("member_not_found", "Member not found");
    const bans = this.bans.get(serverId) ?? [];
    bans.unshift({
      id: this.nextId("ban"),
      server_id: serverId,
      user: { id: target.id, username: target.username, display_name: target.displayName },
      moderator: {
        id: this.profile.id,
        username: this.profile.username,
        display_name: this.profile.displayName,
      },
      reason: reason ?? null,
      created_at: new Date().toISOString(),
    });
    this.bans.set(serverId, bans);
    this.removeMembership(serverId, memberId, "ban_members");
    this.auditAction(serverId, "member.banned", memberId, reason ? { reason } : {});
  }

  public async timeoutMember(
    serverId: string,
    memberId: string,
    durationSeconds: number,
    reason?: string,
  ): Promise<void> {
    await this.pause("servers.timeout");
    const { membership } = this.moderationTarget(serverId, memberId, "moderate_members");
    membership.timeoutUntil = new Date(Date.now() + durationSeconds * 1000).toISOString();
    this.emit("member.updated", { server_id: serverId, member_id: memberId });
    this.auditAction(serverId, "member.timed_out", memberId, reason ? { reason } : {});
  }

  public async removeMemberTimeout(
    serverId: string,
    memberId: string,
    reason?: string,
  ): Promise<void> {
    await this.pause("servers.timeout");
    const { membership } = this.moderationTarget(serverId, memberId, "moderate_members");
    delete membership.timeoutUntil;
    this.emit("member.updated", { server_id: serverId, member_id: memberId });
    this.auditAction(serverId, "member.timeout_removed", memberId, reason ? { reason } : {});
  }

  public async listAuditLogs(
    serverId: string,
    filters: ServerAuditFilters = {},
    cursor?: string,
  ): Promise<ServerAuditPage> {
    await this.pause("servers.audit");
    const server = this.workspace.servers.find((item) => item.id === serverId);
    if (!server?.capabilities?.view_audit_log)
      throw new MockServiceError("permission_denied", "Audit log access denied");
    const entries = (this.audit.get(serverId) ?? []).filter(
      (item) =>
        (!filters.action || item.action === filters.action) &&
        (!filters.actorId || item.actor_id === filters.actorId),
    );
    const offset = Number(cursor ?? 0);
    return {
      items: structuredClone(entries.slice(offset, offset + 50)),
      next_cursor: entries.length > offset + 50 ? String(offset + 50) : null,
    };
  }

  public async listBans(serverId: string, search = "", cursor?: string): Promise<ServerBanPage> {
    await this.pause("servers.bans");
    const server = this.workspace.servers.find((item) => item.id === serverId);
    if (!server?.capabilities?.ban_members)
      throw new MockServiceError("permission_denied", "Ban list access denied");
    const term = search.trim().toLocaleLowerCase();
    const bans = (this.bans.get(serverId) ?? []).filter(
      (item) =>
        item.user.username.toLocaleLowerCase().includes(term) ||
        item.user.display_name.toLocaleLowerCase().includes(term),
    );
    const offset = Number(cursor ?? 0);
    return {
      items: structuredClone(bans.slice(offset, offset + 50)),
      next_cursor: bans.length > offset + 50 ? String(offset + 50) : null,
    };
  }

  public async unbanMember(serverId: string, userId: string, reason?: string): Promise<void> {
    await this.pause("servers.unban");
    const server = this.workspace.servers.find((item) => item.id === serverId);
    if (!server?.capabilities?.ban_members)
      throw new MockServiceError("permission_denied", "Unban access denied");
    const bans = this.bans.get(serverId) ?? [];
    const banned = bans.find((item) => item.user.id === userId);
    if (!banned) throw new MockServiceError("ban_not_found", "Active ban not found");
    this.bans.set(
      serverId,
      bans.filter((item) => item.user.id !== userId),
    );
    this.auditAction(serverId, "member.unbanned", userId, reason ? { reason } : {});
    this.emit("member.updated", { server_id: serverId, user_id: userId });
  }

  private readonly invitations = new Map<string, Invitation>();

  public async createInvitation(serverId: string, input: InvitationInput): Promise<Invitation> {
    await this.pause("invites.create");
    const server = this.workspace.servers.find((item) => item.id === serverId);
    if (!server?.capabilities?.create_invites)
      throw new MockServiceError("permission_denied", "You do not have permission for this action");
    const id = this.nextId("invite");
    const invite: Invitation = {
      id,
      code: id,
      server: {
        id: server.id,
        name: server.name,
        owner_id: this.profile.id,
        description: null,
        icon_storage_id: null,
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      channel_id: null,
      creator_id: this.profile.id,
      created_at: new Date().toISOString(),
      expires_at:
        input.expires_in_seconds === null
          ? null
          : new Date(Date.now() + (input.expires_in_seconds ?? 86400) * 1000).toISOString(),
      max_uses: input.max_uses ?? null,
      uses: 0,
    };
    this.invitations.set(id, invite);
    return structuredClone(invite);
  }

  public async listInvitations(serverId: string): Promise<Invitation[]> {
    await this.pause("invites.list");
    if (!this.workspace.servers.find((item) => item.id === serverId)?.capabilities?.manage_invites)
      throw new MockServiceError("permission_denied", "You do not have permission for this action");
    return structuredClone(
      [...this.invitations.values()].filter((item) => item.server.id === serverId),
    );
  }

  public async revokeInvitation(inviteId: string): Promise<void> {
    await this.pause("invites.revoke");
    this.invitations.delete(inviteId);
  }

  public async createChannel(serverId: string, input: ChannelInput): Promise<Channel> {
    await this.pause("channels.create");
    const server = this.workspace.servers.find((item) => item.id === serverId);
    if (!server?.capabilities?.manage_channels)
      throw new MockServiceError("permission_denied", "You do not have permission for this action");
    if (input.kind === "category" && input.categoryId) {
      throw new MockServiceError("invalid_category", "Category channels cannot be nested");
    }
    const category = input.categoryId
      ? server.channels.find((item) => item.id === input.categoryId)
      : undefined;
    if (input.categoryId && category?.kind !== "category")
      throw new MockServiceError("invalid_category", "Category must belong to this server");
    const channel: Channel = {
      id: this.nextId("channel"),
      serverId,
      name: input.name,
      kind: input.kind,
      categoryId: input.categoryId ?? null,
      position: server.channels.length,
      slowmodeSeconds: 0,
      unreadCount: 0,
      muted: false,
      permissions: {
        viewChannel: true,
        sendMessages: true,
        attachFiles: true,
        manageMessages: true,
        connectVoice: true,
        shareVideo: true,
        shareScreen: true,
      },
    };
    server.channels.push(channel);
    if (channel.kind !== "category") this.workspace.messagesByScope[channel.id] = [];
    if (input.position !== undefined) {
      const ordered = server.channels.filter((item) => item.id !== channel.id);
      ordered.splice(Math.max(0, Math.min(input.position, ordered.length)), 0, channel);
      ordered.forEach((item, position) => {
        item.position = position;
      });
    }
    this.emit("channel.created", { server_id: serverId, channel_id: channel.id });
    return structuredClone(channel);
  }

  public async updateChannel(channelId: string, input: ChannelUpdateInput): Promise<Channel> {
    await this.pause("channels.update");
    const server = this.workspace.servers.find((item) =>
      item.channels.some((channel) => channel.id === channelId),
    );
    if (!server?.capabilities?.manage_channels)
      throw new MockServiceError("permission_denied", "Channel management denied");
    const channel = server.channels.find((item) => item.id === channelId);
    if (!channel) throw new MockServiceError("channel_not_found", "Channel not found");
    const changesCategory = Object.prototype.hasOwnProperty.call(input, "categoryId");
    const categoryId = changesCategory ? (input.categoryId ?? null) : channel.categoryId;
    if (channel.kind === "category" && categoryId !== null)
      throw new MockServiceError("invalid_category", "Category channels cannot be nested");
    const category = categoryId
      ? server.channels.find((item) => item.id === categoryId)
      : undefined;
    if (categoryId && category?.kind !== "category")
      throw new MockServiceError("invalid_category", "Category must belong to this server");

    if (input.name !== undefined) channel.name = input.name;
    if (changesCategory) channel.categoryId = categoryId;
    if (input.slowmodeSeconds !== undefined) channel.slowmodeSeconds = input.slowmodeSeconds;
    if (input.position !== undefined) {
      const ordered = [...server.channels].sort((left, right) => left.position - right.position);
      const currentIndex = ordered.findIndex((item) => item.id === channelId);
      ordered.splice(currentIndex, 1);
      ordered.splice(Math.max(0, Math.min(input.position, ordered.length)), 0, channel);
      ordered.forEach((item, position) => {
        item.position = position;
      });
    }
    this.emit("channel.updated", {
      server_id: server.id,
      channel_id: channelId,
      ...(changesCategory ? { category_id: channel.categoryId } : {}),
      ...(input.position !== undefined ? { position: channel.position } : {}),
    });
    return structuredClone(channel);
  }

  public async deleteChannel(channelId: string): Promise<void> {
    await this.pause("channels.delete");
    const server = this.workspace.servers.find((item) =>
      item.channels.some((channel) => channel.id === channelId),
    );
    if (!server?.capabilities?.manage_channels)
      throw new MockServiceError("permission_denied", "Channel management denied");
    const channel = server.channels.find((item) => item.id === channelId);
    if (!channel) throw new MockServiceError("channel_not_found", "Channel not found");
    if (channel.kind === "category") {
      server.channels.forEach((child) => {
        if (child.categoryId === channelId) child.categoryId = null;
      });
    }
    server.channels = server.channels.filter((item) => item.id !== channelId);
    server.channels
      .sort((left, right) => left.position - right.position)
      .forEach((item, position) => {
        item.position = position;
      });
    delete this.workspace.messagesByScope[channelId];
    this.emit("channel.deleted", { server_id: server.id, channel_id: channelId });
  }

  public async listChannels(serverId: string): Promise<Channel[]> {
    await this.pause("channels.list");
    const server = this.workspace.servers.find((candidate) => candidate.id === serverId);
    return structuredClone(server?.channels ?? []);
  }

  public async updateSlowmode(
    channelId: string,
    seconds: number,
    reason?: string,
  ): Promise<Channel> {
    await this.pause("channels.slowmode");
    const server = this.workspace.servers.find((item) =>
      item.channels.some((channel) => channel.id === channelId),
    );
    if (!server?.capabilities?.manage_channels)
      throw new MockServiceError("permission_denied", "Channel management denied");
    const channel = server.channels.find((item) => item.id === channelId)!;
    if (channel.kind !== "text" || !Number.isInteger(seconds) || seconds < 0 || seconds > 21600)
      throw new MockServiceError("invalid_slowmode", "Invalid slowmode interval");
    const previous = channel.slowmodeSeconds ?? 0;
    channel.slowmodeSeconds = seconds;
    this.auditAction(server.id, "channel.updated", channelId, {
      previous_slowmode_seconds: previous,
      slowmode_seconds: seconds,
      ...(reason ? { reason } : {}),
    });
    this.emit("channel.updated", {
      server_id: server.id,
      channel_id: channelId,
      slowmode_seconds: seconds,
    });
    return structuredClone(channel);
  }

  public async listMessages(scopeId: string, cursor?: string): Promise<MessagePage> {
    await this.pause("messages.list");
    const items = this.workspace.messagesByScope[scopeId] ?? [];
    if (cursor === "older") return { items: [] };
    return {
      items: structuredClone(items),
      ...(items.length >= 50 ? { nextCursor: "older" } : {}),
    };
  }

  public async sendMessage(input: SendMessageInput): Promise<ChatMessage> {
    await this.pause("messages.send");
    const existing = Object.values(this.workspace.messagesByScope)
      .flat()
      .find((message) => message.clientNonce === input.clientNonce);
    if (existing) return structuredClone(existing);
    const reply = input.replyToId ? this.findMessage(input.replyToId).message : undefined;
    const message: ChatMessage = {
      id: this.nextId("message"),
      clientNonce: input.clientNonce,
      scopeId: input.scopeId,
      author: this.profile,
      content: input.content,
      createdAt: new Date(Date.UTC(2026, 6, 13, 12, this.idCounter % 60)).toISOString(),
      ...(reply
        ? {
            replyTo: {
              id: reply.id,
              authorName: reply.author.displayName,
              excerpt: reply.content.slice(0, 80),
            },
          }
        : {}),
      reactions: [],
      attachments: (input.attachmentIds ?? []).map((id) => ({
        id,
        filename: "uploaded-file.txt",
        contentType: "text/plain",
        size: 128,
        kind: "file" as const,
      })),
      delivery: "confirmed",
    };
    (this.workspace.messagesByScope[input.scopeId] ??= []).push(message);
    this.emit("message.created", { message });
    return structuredClone(message);
  }

  public async editMessage(messageId: string, content: string): Promise<ChatMessage> {
    await this.pause("messages.edit");
    const found = this.findMessage(messageId);
    return this.replaceMessage({ ...found.message, content, editedAt: "2026-07-13T12:30:00.000Z" });
  }

  public async deleteMessage(messageId: string): Promise<ChatMessage> {
    await this.pause("messages.delete");
    const found = this.findMessage(messageId);
    return this.replaceMessage({
      ...found.message,
      content: "",
      deletedAt: "2026-07-13T12:31:00.000Z",
      attachments: [],
    });
  }

  public async moderatorDeleteMessage(messageId: string): Promise<ChatMessage> {
    await this.pause("messages.moderator-delete");
    const found = this.findMessage(messageId);
    if (found.message.author.id === this.profile.id)
      throw new MockServiceError("invalid_moderation_target", "Delete your own messages normally");
    const deleted = this.replaceMessage({
      ...found.message,
      content: "",
      deletedAt: "2026-07-13T12:32:00.000Z",
      attachments: [],
      reactions: [],
    });
    this.emit("message.deleted", { message_id: messageId, message: deleted });
    return deleted;
  }

  public async searchMessages(input: MessageSearchInput): Promise<MessageSearchPage> {
    await this.pause("messages.search");
    const text = input.query?.trim().toLocaleLowerCase() ?? "";
    const after = input.after ? Date.parse(input.after) : -Infinity;
    const before = input.before ? Date.parse(input.before) : Infinity;
    const offset = input.cursor ? Number(input.cursor) : 0;
    const matches = Object.entries(this.workspace.messagesByScope)
      .filter(([scopeId]) => !input.scope || input.scope.id === scopeId)
      .flatMap(([scopeId, messages]) => {
        const conversation = this.workspace.conversations.find((item) => item.id === scopeId);
        const server = this.workspace.servers.find((item) =>
          item.channels.some((channel) => channel.id === scopeId),
        );
        const channel = server?.channels.find((item) => item.id === scopeId);
        return messages
          .filter(
            (message) =>
              !message.deletedAt &&
              (!text || message.content.toLocaleLowerCase().includes(text)) &&
              (!input.hasAttachments || message.attachments.length > 0) &&
              (!input.authorId || message.author.id === input.authorId) &&
              Date.parse(message.createdAt) >= after &&
              Date.parse(message.createdAt) < before,
          )
          .map((message) => ({
            messageId: message.id,
            scope: channel
              ? { kind: "channel" as const, id: scopeId }
              : { kind: "conversation" as const, id: scopeId },
            ...(server ? { serverId: server.id, serverName: server.name } : {}),
            scopeName: channel?.name ?? conversation?.participant.displayName ?? "Conversation",
            authorId: message.author.id,
            author: structuredClone(message.author),
            createdAt: message.createdAt,
            excerpt: message.content.slice(0, 200) || "Attachment",
            attachmentCount: message.attachments.length,
          }));
      })
      .sort((a, b) => b.createdAt.localeCompare(a.createdAt));
    const items = matches.slice(offset, offset + 25);
    return {
      items,
      ...(offset + 25 < matches.length ? { nextCursor: String(offset + 25) } : {}),
    };
  }

  public async listPinnedMessages(
    scope: SearchScope,
    cursor?: string,
  ): Promise<PinnedMessagesPage> {
    await this.pause("messages.pins.list");
    const conversation = this.workspace.conversations.find((item) => item.id === scope.id);
    const server = this.workspace.servers.find((item) =>
      item.channels.some((channel) => channel.id === scope.id),
    );
    const channel = server?.channels.find((item) => item.id === scope.id);
    if ((scope.kind === "channel") !== Boolean(channel)) return { items: [] };
    const offset = cursor ? Number(cursor) : 0;
    const pinned = (this.workspace.messagesByScope[scope.id] ?? [])
      .filter((message) => message.isPinned)
      .sort((first, second) =>
        (this.messagePinDates.get(second.id) ?? "").localeCompare(
          this.messagePinDates.get(first.id) ?? "",
        ),
      );
    const items = pinned.slice(offset, offset + 50).map((message) => ({
      messageId: message.id,
      scope,
      scopeName: channel?.name ?? conversation?.participant.displayName ?? "Conversation",
      ...(server ? { serverId: server.id, serverName: server.name } : {}),
      authorId: message.deletedAt ? null : message.author.id,
      author: message.deletedAt ? null : structuredClone(message.author),
      createdAt: message.createdAt,
      content: message.deletedAt ? null : message.content || "Attachment",
      deletedAt: message.deletedAt ?? null,
      pinnedAt: this.messagePinDates.get(message.id) ?? message.createdAt,
    }));
    return {
      items,
      ...(offset + 50 < pinned.length ? { nextCursor: String(offset + 50) } : {}),
    };
  }

  public async pinMessage(messageId: string): Promise<void> {
    await this.pause("messages.pin");
    const found = this.findMessage(messageId);
    if (found.message.deletedAt)
      throw new MockServiceError("message_deleted", "Deleted messages cannot be pinned.");
    if (found.message.isPinned) return;
    const pinnedAt = new Date().toISOString();
    this.messagePinDates.set(messageId, pinnedAt);
    const channel = this.workspace.servers.some((item) =>
      item.channels.some((candidate) => candidate.id === found.scopeId),
    );
    this.replaceMessage({ ...found.message, isPinned: true });
    this.emit("message.pin_updated", {
      message_id: messageId,
      scope_id: found.scopeId,
      channel_id: channel ? found.scopeId : null,
      direct_conversation_id: channel ? null : found.scopeId,
      is_pinned: true,
      pinned_at: pinnedAt,
    });
  }

  public async unpinMessage(messageId: string): Promise<void> {
    await this.pause("messages.unpin");
    const found = this.findMessage(messageId);
    if (!found.message.isPinned) return;
    this.messagePinDates.delete(messageId);
    const channel = this.workspace.servers.some((item) =>
      item.channels.some((candidate) => candidate.id === found.scopeId),
    );
    this.replaceMessage({ ...found.message, isPinned: false });
    this.emit("message.pin_updated", {
      message_id: messageId,
      scope_id: found.scopeId,
      channel_id: channel ? found.scopeId : null,
      direct_conversation_id: channel ? null : found.scopeId,
      is_pinned: false,
      pinned_at: null,
    });
  }

  public async listReactionUsers(messageId: string, emoji: string) {
    const message = this.findMessage(messageId).message;
    const reaction = message.reactions.find((item) => item.emoji === emoji);
    return {
      items: Array.from({ length: Math.min(reaction?.count ?? 0, 25) }, (_, index) => ({
        userId: `mock-reaction-${index}`,
        user: index === 0 ? message.author : null,
      })),
    };
  }

  public async toggleReaction(messageId: string, emoji: string): Promise<ChatMessage> {
    await this.pause("messages.react");
    const found = this.findMessage(messageId);
    const reactions = [...found.message.reactions];
    const index = reactions.findIndex((reaction) => reaction.emoji === emoji);
    const existing = reactions[index];
    if (existing?.reactedByMe) {
      if (existing.count <= 1) reactions.splice(index, 1);
      else reactions[index] = { ...existing, count: existing.count - 1, reactedByMe: false };
    } else if (existing)
      reactions[index] = { ...existing, count: existing.count + 1, reactedByMe: true };
    else reactions.push({ emoji, count: 1, reactedByMe: true });
    return this.replaceMessage({ ...found.message, reactions });
  }

  public async upload(
    request: UploadRequest,
    onProgress: (progress: number) => void,
    signal: AbortSignal,
  ): Promise<Attachment> {
    await this.pause("uploads.start", 0.25);
    const item: UploadItem = {
      id: this.nextId("upload"),
      name: request.name,
      contentType: request.contentType,
      size: request.size,
      progress: 0,
      status: "uploading",
    };
    this.uploadItems.push(item);
    for (const progress of [0.15, 0.38, 0.68, 1]) {
      if (signal.aborted) {
        item.status = "cancelled";
        throw new DOMException("Upload cancelled", "AbortError");
      }
      await this.pause("uploads.progress", 0.2);
      item.progress = progress;
      onProgress(progress);
    }
    const attachment: Attachment = {
      id: this.nextId("attachment"),
      filename: request.name,
      contentType: request.contentType,
      size: request.size,
      kind:
        request.purpose === "voice-message"
          ? "voice"
          : request.contentType.startsWith("image/")
            ? "image"
            : "file",
      ...(request.purpose === "voice-message"
        ? { durationMs: 6_400, waveform: [0.2, 0.5, 0.8, 0.4, 0.7, 0.3, 0.9, 0.5] }
        : {}),
    };
    item.status = "completed";
    item.attachment = attachment;
    return structuredClone(attachment);
  }

  public async download(attachmentId: string): Promise<Uint8Array> {
    void attachmentId;
    await this.pause("uploads.download");
    return new TextEncoder().encode("OrbitChat deterministic attachment\n");
  }

  public async getMediaToken(
    resourceId: string,
    resourceType: CallResourceType = "voice_channel",
  ): Promise<MediaToken> {
    await this.pause("media.token");
    return {
      url: "wss://livekit.invalid",
      token: "mock-scoped-token",
      room: `${resourceType === "direct_call" ? "direct" : "channel"}-${resourceId}`,
      expiresAt: "2026-07-13T13:00:00.000Z",
    };
  }

  public async listDevices(): Promise<MediaDevice[]> {
    await this.pause("media.devices");
    return [
      { id: "fake-microphone", label: "Synthetic microphone", kind: "audioinput" },
      { id: "fake-speaker", label: "Silent test output", kind: "audiooutput" },
      { id: "fake-camera", label: "Color-bar camera", kind: "videoinput" },
    ];
  }

  public async startMicrophoneTest(
    deviceId: string | undefined,
    onLevel: (level: number) => void,
  ): Promise<{ kind: "synthetic"; stop: () => void }> {
    void deviceId;
    await this.pause("media.microphone-test");
    onLevel(0.62);
    return { kind: "synthetic", stop: () => onLevel(0) };
  }

  public async startCameraPreview(
    deviceId: string | undefined,
    element: HTMLVideoElement,
  ): Promise<{ kind: "synthetic"; stop: () => void }> {
    void deviceId;
    void element;
    await this.pause("media.camera-preview");
    return { kind: "synthetic", stop: () => undefined };
  }

  public getState(): RealtimeConnectionState {
    return this.connectionState;
  }

  public async connect(): Promise<void> {
    this.setConnectionState("connecting");
    await this.pause("realtime.connect");
    this.setConnectionState("connected");
  }

  public async disconnect(): Promise<void> {
    await this.pause("realtime.disconnect", 0.2);
    this.setConnectionState("idle");
  }

  public async setPresence(): Promise<boolean> {
    await this.pause("realtime.presence", 0.05);
    return this.connectionState === "connected";
  }

  public async sendTyping(scopeId: string, typing: boolean): Promise<void> {
    await this.pause("realtime.typing", 0.05);
    this.sequence += 1;
    const event: RealtimeEvent = {
      id: this.nextId("typing"),
      type: typing ? "typing.started" : "typing.stopped",
      sequence: this.sequence,
      data: { scopeId, userId: this.profile.id },
    };
    this.eventListeners.forEach((listener) => listener(event));
  }

  public subscribe(listener: (event: RealtimeEvent) => void): () => void {
    this.eventListeners.add(listener);
    return () => this.eventListeners.delete(listener);
  }

  public subscribeState(listener: (state: RealtimeConnectionState) => void): () => void {
    this.stateListeners.add(listener);
    listener(this.connectionState);
    return () => this.stateListeners.delete(listener);
  }

  public async simulateReconnect(): Promise<void> {
    this.setConnectionState("offline");
    await this.pause("realtime.offline", 0.4);
    this.setConnectionState("reconnecting");
    await this.pause("realtime.reconnect", 0.4);
    this.setConnectionState("connected");
  }

  public emitDuplicate(event: RealtimeEvent): void {
    if (event.type === "call.state_changed") {
      const parsed = directCallSchema.safeParse(event.data.call);
      if (parsed.success) this.directCalls.set(parsed.data.conversation_id, parsed.data);
    }
    this.eventListeners.forEach((listener) => {
      listener(structuredClone(event));
      listener(structuredClone(event));
    });
  }
}
