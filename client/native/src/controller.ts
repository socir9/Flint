import { mapConcurrent } from "../../src/shared/concurrency";
import {
  initialWorkspaceState,
  workspaceReducer,
  type WorkspaceAction,
} from "../../src/renderer/state/workspace-core";
import { ApiClientError } from "../../src/renderer/services/api/ApiClient";
import type { ApiClient } from "../../src/renderer/services/api/ApiClient";
import type {
  RealtimeService,
  RegistrationInput,
  LoginInput,
  RealtimeEvent,
} from "../../src/renderer/services/ports";
import type { ChatMessage, Session, WorkspaceSnapshot } from "../../src/renderer/domain/models";
import { isChatMessage, isUserProfile, readTypingEvent } from "../../src/renderer/domain/guards";
import { createOptimisticMessage } from "../../src/renderer/features/messages/optimistic";
import {
  MessageDraftStore,
  type MessageDraftStorage,
} from "../../src/renderer/features/messages/draft-store";
import { TypingThrottle } from "../../src/renderer/features/messages/typing-throttle";
import { registrationErrors } from "../../src/renderer/features/auth/validation";
import { validateUpload } from "../../src/renderer/features/uploads/upload-queue";
import type { UploadRequest } from "../../src/renderer/services/ports";

export type ClientApi = Pick<
  ApiClient,
  | "restoreSession"
  | "login"
  | "register"
  | "logout"
  | "logoutAll"
  | "listFriends"
  | "listRequests"
  | "listConversations"
  | "listServers"
  | "listMessages"
  | "sendMessage"
  | "markRead"
  | "editMessage"
  | "deleteMessage"
  | "toggleReaction"
  | "pinMessage"
  | "unpinMessage"
  | "openOrCreate"
  | "searchUsers"
  | "sendRequest"
  | "acceptRequest"
  | "declineRequest"
  | "cancelRequest"
  | "removeFriend"
  | "createServer"
  | "joinInvitation"
  | "updateProfile"
  | "getProfile"
  | "searchMessages"
  | "listPinnedMessages"
  | "upload"
  | "download"
  | "createInvitation"
  | "listInvitations"
  | "revokeInvitation"
  | "createChannel"
  | "updateChannel"
  | "deleteChannel"
  | "updateSlowmode"
  | "listDirectCalls"
  | "commandDirectCall"
>;

export class NativeController {
  state = structuredClone(initialWorkspaceState);
  scopeId = "";
  serverId = "";
  focused = true;
  readonly drafts: MessageDraftStore;
  private listeners = new Set<() => void>();
  private generation = 0;
  private refreshPromise: Promise<void> | undefined;
  private dirty = false;
  private loading = new Set<string>();
  private sending = new Set<string>();
  private seen = new Set<string>();
  private cleanup: Array<() => void> = [];
  private fallback: ReturnType<typeof setInterval> | undefined;
  private typing: TypingThrottle;
  private uploads = new Map<
    string,
    { scopeId: string; request: UploadRequest; abort: AbortController }
  >();
  private expiryTimer: ReturnType<typeof setTimeout> | undefined;
  private timeoutRefresh: ReturnType<typeof setTimeout> | undefined;

  pendingUploads() {
    return this.state.uploads.filter((item) => this.uploads.get(item.id)?.scopeId === this.scopeId);
  }
  async queueUpload(request: UploadRequest): Promise<void> {
    if (!this.canSend() || request.targetId !== this.scopeId)
      throw new Error("Select a writable conversation before attaching files.");
    const error = validateUpload(request);
    if (error) throw new Error(error);
    const id = crypto.randomUUID();
    this.uploads.set(id, { scopeId: this.scopeId, request, abort: new AbortController() });
    this.dispatch({
      type: "upload",
      action: {
        type: "enqueue",
        item: {
          id,
          name: request.name,
          contentType: request.contentType,
          size: request.size,
          purpose: request.purpose,
          progress: 0,
          status: "queued",
        },
      },
    });
    await this.retryUpload(id);
  }
  async retryUpload(id: string): Promise<void> {
    const entry = this.uploads.get(id);
    if (!entry) return;
    entry.abort.abort();
    entry.abort = new AbortController();
    const signal = entry.abort.signal;
    const generation = this.generation;
    this.dispatch({ type: "upload", action: { type: "start", id } });
    try {
      const attachment = await this.api.upload(
        entry.request,
        (progress) => {
          if (!signal.aborted && generation === this.generation)
            this.dispatch({ type: "upload", action: { type: "progress", id, progress } });
        },
        signal,
      );
      if (!signal.aborted && generation === this.generation)
        this.dispatch({ type: "upload", action: { type: "complete", id, attachment } });
    } catch (error) {
      if (!signal.aborted && generation === this.generation)
        this.dispatch({
          type: "upload",
          action: {
            type: "fail",
            id,
            error: error instanceof Error ? error.message : "Upload failed",
          },
        });
    }
  }
  removeUpload(id: string): void {
    this.uploads.get(id)?.abort.abort();
    this.uploads.delete(id);
    this.dispatch({ type: "upload", action: { type: "remove", id } });
  }
  private cancelUploads(): void {
    this.uploads.forEach((entry) => entry.abort.abort());
    this.uploads.clear();
  }

  constructor(
    readonly api: ClientApi,
    readonly realtime: RealtimeService,
    storage: MessageDraftStorage,
    private readonly clearSession: () => Promise<void>,
    private readonly beforeLogout: () => Promise<void> = async () => undefined,
  ) {
    this.drafts = new MessageDraftStore(storage);
    this.typing = new TypingThrottle(
      (active) => {
        if (this.scopeId) void realtime.sendTyping(this.scopeId, active).catch(() => undefined);
      },
      {
        now: Date.now,
        setTimeout,
        clearTimeout: (id) => clearTimeout(id as ReturnType<typeof setTimeout>),
      },
    );
  }
  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    listener();
    return () => {
      this.listeners.delete(listener);
    };
  }
  private emit(): void {
    this.listeners.forEach((listener) => listener());
  }
  dispatch(action: WorkspaceAction): void {
    const previousServers = this.state.snapshot.servers;
    this.state = workspaceReducer(this.state, action);
    if (previousServers !== this.state.snapshot.servers) {
      if (this.timeoutRefresh) clearTimeout(this.timeoutRefresh);
      this.timeoutRefresh = undefined;
      const deadlines = this.state.snapshot.servers
        .map((server) => server.timeoutRefreshAt)
        .filter((value): value is number => typeof value === "number");
      if (this.state.session && deadlines.length) {
        const delay = Math.min(
          Math.max(Math.min(...deadlines) - Date.now(), 0) + 1000,
          2_147_000_000,
        );
        this.timeoutRefresh = setTimeout(() => {
          void this.refresh().catch((error) => this.report(error));
        }, delay);
      }
    }
    this.emit();
  }
  report(error: unknown): void {
    this.dispatch({
      type: "error",
      message: error instanceof Error ? error.message : "The operation failed.",
    });
  }

  async start(): Promise<void> {
    this.cleanup.push(this.realtime.subscribe((event) => this.receive(event)));
    this.cleanup.push(
      this.realtime.subscribeState((connection) => {
        const previous = this.state.connection;
        this.dispatch({ type: "connection", state: connection });
        if (this.fallback) clearInterval(this.fallback);
        this.fallback = undefined;
        if (connection === "connected" && ["reconnecting", "offline", "failed"].includes(previous))
          void this.refresh().catch((error) => this.report(error));
        if (this.state.session && connection !== "connected")
          this.fallback = setInterval(() => {
            void this.refresh().catch(() => undefined);
          }, 30_000);
      }),
    );
    const generation = ++this.generation;
    try {
      const session = await this.api.restoreSession();
      if (generation !== this.generation) return;
      if (session) await this.load(session, generation);
      else this.dispatch({ type: "anonymous" });
    } catch (error) {
      if (generation === this.generation) {
        this.dispatch({ type: "anonymous" });
        this.report(error);
      }
    }
  }
  async authenticate(input: LoginInput | RegistrationInput): Promise<void> {
    const generation = ++this.generation;
    if ("username" in input) {
      const errors = registrationErrors(input);
      if (Object.keys(errors).length) {
        this.dispatch({
          type: "error",
          message: Object.values(errors).join(" "),
          fieldErrors: errors,
        });
        return;
      }
    }
    this.dispatch({ type: "authenticating" });
    try {
      const session =
        "username" in input ? await this.api.register(input) : await this.api.login(input);
      if (generation === this.generation) await this.load(session, generation);
    } catch (error) {
      if (generation === this.generation) this.report(error);
    }
  }
  private async snapshot(userId: string): Promise<WorkspaceSnapshot> {
    const [friends, requests, conversations, servers] = await Promise.all([
      this.api.listFriends(),
      this.api.listRequests(),
      this.api.listConversations(),
      this.api.listServers(),
    ]);
    const scopes = [
      ...conversations,
      ...servers.flatMap((server) => server.channels.filter((channel) => channel.kind === "text")),
    ];
    const entries = await mapConcurrent(scopes, async (scope) => {
      const page = await this.api.listMessages(scope.id);
      const messages = new Map(page.items.map((message) => [message.id, message]));
      const seen = new Set<string>();
      let cursor = page.nextCursor;
      while (
        cursor &&
        !seen.has(cursor) &&
        [...messages.values()].filter(
          (message) => message.author.id !== userId && !message.deletedAt,
        ).length < scope.unreadCount
      ) {
        seen.add(cursor);
        const older = await this.api.listMessages(scope.id, cursor);
        older.items.forEach((message) => messages.set(message.id, message));
        cursor = older.nextCursor;
      }
      return [
        scope.id,
        [...messages.values()].sort(
          (a, b) => a.createdAt.localeCompare(b.createdAt) || a.id.localeCompare(b.id),
        ),
      ] as const;
    });
    return {
      friends,
      requests,
      conversations,
      servers,
      messagesByScope: Object.fromEntries(entries),
    };
  }
  private async load(session: Session, generation: number): Promise<void> {
    this.dispatch({ type: "loading", session });
    const snapshot = await this.snapshot(session.user.id);
    if (generation !== this.generation) return;
    this.dispatch({ type: "ready", session, snapshot });
    await this.realtime.connect();
  }
  async refresh(): Promise<void> {
    this.dirty = true;
    if (this.refreshPromise) return this.refreshPromise;
    const generation = this.generation;
    const operation = (async () => {
      await Promise.resolve();
      while (this.dirty && this.state.session && generation === this.generation) {
        this.dirty = false;
        const snapshot = await this.snapshot(this.state.session.user.id);
        if (generation !== this.generation) return;
        if (!this.dirty) {
          // Apply access revocation through the existing reducer before merging.
          this.dispatch({ type: "set-servers", servers: snapshot.servers });
          this.dispatch({ type: "refresh", snapshot });
          if (this.scopeId && !this.hasScope(this.scopeId)) this.selectScope("");
        }
      }
    })();
    this.refreshPromise = operation;
    try {
      await operation;
    } finally {
      if (this.refreshPromise === operation) this.refreshPromise = undefined;
    }
  }
  private hasScope(id: string): boolean {
    return (
      this.state.snapshot.conversations.some((dm) => dm.id === id) ||
      this.state.snapshot.servers.some((server) =>
        server.channels.some((channel) => channel.id === id && channel.kind !== "category"),
      )
    );
  }
  selectServer(id: string): void {
    const server = this.state.snapshot.servers.find((item) => item.id === id);
    this.serverId = server?.id ?? "";
    this.selectScope(server?.channels.find((channel) => channel.kind === "text")?.id ?? "");
  }
  selectScope(id: string): void {
    if (id && !this.hasScope(id)) return;
    this.typing.stop();
    this.scopeId = id;
    const server = this.state.snapshot.servers.find((item) =>
      item.channels.some((channel) => channel.id === id),
    );
    if (id) this.serverId = server?.id ?? "";
    this.emit();
    void this.markRead().catch((error) => this.report(error));
  }
  draft(): string {
    return this.drafts.get(this.state.session?.user.id ?? "", this.scopeId);
  }
  setDraft(value: string): void {
    if (!this.drafts.set(this.state.session?.user.id ?? "", this.scopeId, value))
      this.report(new Error("Draft could not be saved."));
    if (value) this.typing.input();
    else this.typing.stop();
  }
  canSend(): boolean {
    if (!this.state.session || !this.scopeId) return false;
    const server = this.state.snapshot.servers.find((item) => item.id === this.serverId);
    const channel = server?.channels.find((item) => item.id === this.scopeId);
    if (
      channel &&
      (channel.kind !== "text" ||
        !channel.permissions.sendMessages ||
        server?.capabilities?.timeout_until)
    )
      return false;
    const wait = this.state.slowmodeWaits[this.scopeId];
    return (
      !wait ||
      wait.deadline <= performance.now() ||
      (channel &&
        wait.intervalSeconds !== undefined &&
        channel.slowmodeSeconds !== wait.intervalSeconds) === true
    );
  }
  async send(content: string): Promise<boolean> {
    const session = this.state.session;
    const scopeId = this.scopeId;
    const uploads = this.pendingUploads();
    const attachments = uploads.flatMap((item) =>
      item.status === "completed" && item.attachment ? [item.attachment] : [],
    );
    if (
      !session ||
      !this.canSend() ||
      (!content.trim() && !attachments.length) ||
      this.sending.has(scopeId) ||
      uploads.some((item) => item.status !== "completed")
    )
      return false;
    this.sending.add(scopeId);
    this.typing.stop();
    const generation = this.generation;
    const message = createOptimisticMessage({
      scopeId,
      content: content.trim(),
      clientNonce: crypto.randomUUID(),
      author: session.user,
      createdAt: new Date().toISOString(),
    });
    message.attachments = attachments;
    if (this.state.replyTo?.scopeId === scopeId)
      message.replyTo = {
        id: this.state.replyTo.id,
        authorId: this.state.replyTo.author.id,
        authorName: this.state.replyTo.author.displayName,
        excerpt: this.state.replyTo.content.slice(0, 160),
      };
    this.dispatch({ type: "optimistic-message", message });
    try {
      const confirmed = await this.api.sendMessage({
        scopeId,
        content: message.content,
        clientNonce: message.clientNonce!,
        attachmentIds: attachments.map((item) => item.id),
        ...(message.replyTo ? { replyToId: message.replyTo.id } : {}),
      });
      if (generation !== this.generation) return false;
      this.dispatch({ type: "confirm-message", message: confirmed });
      this.dispatch({
        type: "reply-sent",
        ...(message.replyTo ? { messageId: message.replyTo.id } : {}),
      });
      if (this.drafts.get(session.user.id, scopeId) === content)
        this.drafts.clear(session.user.id, scopeId);
      uploads.forEach((item) => this.removeUpload(item.id));
      this.emit();
      return true;
    } catch (error) {
      if (generation !== this.generation) return false;
      if (error instanceof ApiClientError && error.code === "channel_slowmode") {
        const wait =
          Date.parse(String(error.details.retry_at)) -
          Date.parse(String(error.details.server_time));
        if (Number.isFinite(wait) && wait > 0 && wait <= 21_600_000) {
          this.dispatch({
            type: "slowmode-blocked",
            scopeId,
            clientNonce: message.clientNonce!,
            deadline: performance.now() + wait,
          });
          if (this.expiryTimer) clearTimeout(this.expiryTimer);
          this.expiryTimer = setTimeout(() => this.emit(), wait + 1);
          this.report(new Error(`Slowmode: try again in ${Math.ceil(wait / 1000)} seconds.`));
          return false;
        }
      }
      this.dispatch({ type: "fail-message", scopeId, clientNonce: message.clientNonce! });
      this.report(error);
      return false;
    } finally {
      this.sending.delete(scopeId);
    }
  }
  async retry(message: ChatMessage): Promise<void> {
    if (!message.clientNonce || message.delivery !== "failed") return;
    const generation = this.generation;
    this.dispatch({
      type: "retry-message",
      scopeId: message.scopeId,
      clientNonce: message.clientNonce,
    });
    try {
      const confirmed = await this.api.sendMessage({
        scopeId: message.scopeId,
        content: message.content,
        clientNonce: message.clientNonce,
        ...(message.replyTo ? { replyToId: message.replyTo.id } : {}),
        attachmentIds: message.attachments.map((item) => item.id),
      });
      if (generation === this.generation) {
        this.dispatch({ type: "confirm-message", message: confirmed });
        this.state.uploads
          .filter(
            (item) =>
              item.attachment &&
              message.attachments.some((attachment) => attachment.id === item.attachment!.id),
          )
          .forEach((item) => this.removeUpload(item.id));
      }
    } catch (error) {
      if (generation === this.generation) {
        this.dispatch({
          type: "fail-message",
          scopeId: message.scopeId,
          clientNonce: message.clientNonce,
        });
        this.report(error);
      }
    }
  }
  async earlier(): Promise<void> {
    const scopeId = this.scopeId;
    const generation = this.generation;
    if (!scopeId || this.loading.has(scopeId)) return;
    this.loading.add(scopeId);
    try {
      const page = await this.api.listMessages(scopeId, "older");
      if (generation === this.generation)
        this.dispatch({ type: "prepend-messages", scopeId, messages: [...page.items].reverse() });
    } finally {
      this.loading.delete(scopeId);
    }
  }
  async markRead(): Promise<void> {
    const scopeId = this.scopeId;
    const generation = this.generation;
    const message = this.state.snapshot.messagesByScope[scopeId]?.at(-1);
    if (!this.focused || !message) return;
    if (this.state.snapshot.conversations.some((dm) => dm.id === scopeId))
      await this.api.markRead(scopeId, message.id);
    if (generation === this.generation) this.dispatch({ type: "mark-read", scopeId });
  }
  private receive(event: RealtimeEvent): void {
    if (!this.state.session || this.seen.has(event.id)) return;
    this.seen.add(event.id);
    if (this.seen.size > 2048) this.seen.delete(this.seen.values().next().value!);
    if (event.type === "user.profile_updated" && isUserProfile(event.data.user))
      this.dispatch({ type: "update-profile", user: event.data.user });
    else if (
      [
        "message.created",
        "message.updated",
        "message.deleted",
        "reaction.added",
        "reaction.removed",
      ].includes(event.type)
    ) {
      if (isChatMessage(event.data.message))
        this.dispatch({ type: "confirm-message", message: event.data.message });
      if (event.type === "message.deleted" && typeof event.data.message_id === "string")
        this.dispatch({ type: "invalidate-reply", messageId: event.data.message_id });
      if (event.type === "message.created" || event.type === "message.deleted")
        void this.refresh().catch((error) => this.report(error));
    } else if (event.type === "typing.started" || event.type === "typing.stopped") {
      const typing = readTypingEvent(event.data);
      if (typing)
        this.dispatch({ type: "typing-event", ...typing, typing: event.type === "typing.started" });
    } else if (event.type === "message.pin_updated") {
      const { scope_id, message_id, is_pinned } = event.data;
      if (
        typeof scope_id === "string" &&
        typeof message_id === "string" &&
        typeof is_pinned === "boolean"
      )
        this.dispatch({
          type: "message-pin",
          scopeId: scope_id,
          messageId: message_id,
          isPinned: is_pinned,
        });
    } else if (!event.type.startsWith("call."))
      void this.refresh().catch((error) => this.report(error));
  }
  async logout(all = false): Promise<void> {
    this.typing.stop();
    this.generation++;
    this.cancelUploads();
    await this.beforeLogout();
    if (all) await this.api.logoutAll();
    else await this.api.logout();
    try {
      await this.clearSession();
    } finally {
      await this.realtime.disconnect();
      this.seen.clear();
      this.scopeId = "";
      this.serverId = "";
      this.dispatch({ type: "logout" });
    }
  }
  async dispose(): Promise<void> {
    this.generation++;
    this.typing.stop();
    this.cancelUploads();
    if (this.expiryTimer) clearTimeout(this.expiryTimer);
    if (this.timeoutRefresh) clearTimeout(this.timeoutRefresh);
    if (this.fallback) clearInterval(this.fallback);
    this.cleanup.forEach((fn) => fn());
    await this.realtime.disconnect();
  }
}
