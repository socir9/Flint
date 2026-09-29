import { directCallSchema } from "../../src/renderer/features/calls/signaling";
import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { ChatMessage, Session, WorkspaceSnapshot } from "../../src/renderer/domain/models";
import { createOptimisticMessage } from "../../src/renderer/features/messages/optimistic";
import { ServiceProvider, createMockServices } from "../../src/renderer/services/context";
import { ApiClientError } from "../../src/renderer/services/api/ApiClient";
import { DeterministicMockClient } from "../../src/renderer/services/mock/DeterministicMockClient";
import {
  createFixtureSnapshot,
  currentUser,
  people,
} from "../../src/renderer/services/mock/fixtures";
import {
  WorkspaceProvider,
  initialWorkspaceState,
  useWorkspace,
  workspaceReducer,
  type WorkspaceState,
} from "../../src/renderer/state/workspace";
import { useNotifications } from "../../src/renderer/state/notifications";
import type { NotificationTarget } from "../../src/shared/ipc";

const session: Session = {
  user: currentUser,
  accessToken: "test-access",
  expiresAt: "2026-07-13T14:00:00.000Z",
};

function readyState(snapshot: WorkspaceSnapshot = createFixtureSnapshot()): WorkspaceState {
  return { ...initialWorkspaceState, authStatus: "ready", session, snapshot };
}

describe("workspace reducer", () => {
  it("covers authentication, errors, connection, collections, and reset transitions", () => {
    expect(workspaceReducer(initialWorkspaceState, { type: "anonymous" })).toMatchObject({
      authStatus: "anonymous",
      connection: "idle",
    });
    let state = workspaceReducer(initialWorkspaceState, { type: "authenticating" });
    expect(state).toMatchObject({ authStatus: "authenticating", error: null });
    state = workspaceReducer(state, { type: "loading", session });
    expect(state).toMatchObject({ authStatus: "loading-workspace", session });
    const snapshot = createFixtureSnapshot();
    state = workspaceReducer(state, { type: "ready", session, snapshot });
    state = workspaceReducer(state, { type: "connection", state: "reconnecting" });
    expect(state.connection).toBe("reconnecting");
    state = workspaceReducer(state, { type: "set-friends", friends: [], requests: [] });
    state = workspaceReducer(state, { type: "set-conversations", conversations: [] });
    state = workspaceReducer(state, { type: "set-servers", servers: [] });
    expect(state.snapshot).toMatchObject({
      friends: [],
      requests: [],
      conversations: [],
      servers: [],
    });
    state = workspaceReducer(state, { type: "error", message: "Offline" });
    expect(state).toMatchObject({ authStatus: "ready", error: "Offline" });
    state = workspaceReducer(state, { type: "clear-error" });
    expect(state.error).toBeNull();
    expect(workspaceReducer(state, { type: "logout" })).toMatchObject({
      authStatus: "anonymous",
      session: null,
    });
    expect(
      workspaceReducer(initialWorkspaceState, { type: "error", message: "Could not restore" }),
    ).toMatchObject({ authStatus: "anonymous", error: "Could not restore" });
  });

  it("propagates profile edits through the portable workspace graph", () => {
    const updated = { ...currentUser, displayName: "Ada Orbit", customStatus: "Exploring" };
    const state = workspaceReducer(readyState(), { type: "update-profile", user: updated });
    expect(state.session?.user).toEqual(updated);
    expect(state.snapshot.servers[0]?.members[0]).toEqual(updated);
    expect(
      Object.values(state.snapshot.messagesByScope)
        .flat()
        .filter((message) => message.author.id === updated.id)
        .every((message) => message.author.displayName === "Ada Orbit"),
    ).toBe(true);
  });

  it("clears direct and channel unread counters without discarding messages", () => {
    let state = workspaceReducer(readyState(), { type: "mark-read", scopeId: "dm-niko" });
    expect(state.snapshot.conversations.find((item) => item.id === "dm-niko")?.unreadCount).toBe(0);
    state = workspaceReducer(state, { type: "mark-read", scopeId: "channel-lobby" });
    expect(
      state.snapshot.servers
        .flatMap((server) => server.channels)
        .find((channel) => channel.id === "channel-lobby")?.unreadCount,
    ).toBe(0);
    expect(state.snapshot.messagesByScope["channel-lobby"]?.length).toBeGreaterThan(0);
  });

  it("loads, prepends, deduplicates, and reconciles message delivery", () => {
    let state = readyState({
      friends: [],
      requests: [],
      conversations: [],
      servers: [],
      messagesByScope: {},
    });
    const first: ChatMessage = {
      id: "message-1",
      scopeId: "scope-1",
      author: currentUser,
      content: "One",
      createdAt: "2026-07-13T12:00:00.000Z",
      reactions: [],
      attachments: [],
      delivery: "confirmed",
    };
    const older = { ...first, id: "message-0", content: "Older" };
    state = workspaceReducer(state, {
      type: "set-messages",
      scopeId: "scope-1",
      messages: [first],
    });
    state = workspaceReducer(state, {
      type: "prepend-messages",
      scopeId: "scope-1",
      messages: [older, first],
    });
    expect(state.snapshot.messagesByScope["scope-1"]?.map((message) => message.id)).toEqual([
      "message-0",
      "message-1",
    ]);
    const optimistic = createOptimisticMessage({
      scopeId: "scope-1",
      content: "Pending",
      clientNonce: "nonce-1",
      author: currentUser,
      createdAt: "2026-07-13T12:01:00.000Z",
    });
    state = workspaceReducer(state, { type: "optimistic-message", message: optimistic });
    state = workspaceReducer(state, {
      type: "fail-message",
      scopeId: "scope-1",
      clientNonce: "nonce-1",
    });
    expect(state.snapshot.messagesByScope["scope-1"]?.at(-1)?.delivery).toBe("failed");
    state = workspaceReducer(state, {
      type: "retry-message",
      scopeId: "scope-1",
      clientNonce: "nonce-1",
    });
    const confirmed = { ...optimistic, id: "message-2", delivery: "confirmed" as const };
    state = workspaceReducer(state, { type: "confirm-message", message: confirmed });
    expect(state.snapshot.messagesByScope["scope-1"]?.at(-1)).toEqual(confirmed);
    const edited = { ...confirmed, content: "Edited" };
    state = workspaceReducer(state, { type: "replace-message", message: edited });
    expect(state.snapshot.messagesByScope["scope-1"]?.at(-1)?.content).toBe("Edited");
    const otherScope = { ...first, id: "other", scopeId: "scope-2" };
    state = workspaceReducer(state, { type: "optimistic-message", message: otherScope });
    expect(state.snapshot.messagesByScope["scope-2"]).toEqual([otherScope]);
  });

  it("preserves unresolved messages and drops optimistic copies confirmed by refresh", () => {
    const snapshot = createFixtureSnapshot();
    const pending = createOptimisticMessage({
      scopeId: "removed-scope",
      content: "Still sending",
      clientNonce: "pending-refresh",
      author: currentUser,
      createdAt: "2026-07-13T12:05:00.000Z",
    });
    const confirmedPending = createOptimisticMessage({
      scopeId: "dm-niko",
      content: "Confirmed during refresh",
      clientNonce: "confirmed-refresh",
      author: currentUser,
      createdAt: "2026-07-13T12:06:00.000Z",
    });
    let state = workspaceReducer(readyState(snapshot), {
      type: "optimistic-message",
      message: pending,
    });
    state = workspaceReducer(state, {
      type: "optimistic-message",
      message: confirmedPending,
    });
    const confirmed = {
      ...confirmedPending,
      id: "confirmed-refresh-message",
      delivery: "confirmed" as const,
    };
    state = workspaceReducer(state, {
      type: "refresh",
      snapshot: {
        ...snapshot,
        friends: [],
        requests: [],
        messagesByScope: {
          ...snapshot.messagesByScope,
          "dm-niko": [...snapshot.messagesByScope["dm-niko"]!, confirmed],
        },
      },
    });
    expect(state.snapshot.friends).toEqual([]);
    expect(state.snapshot.messagesByScope["removed-scope"]).toEqual([pending]);
    expect(
      state.snapshot.messagesByScope["dm-niko"]?.filter(
        (message) => message.clientNonce === "confirmed-refresh",
      ),
    ).toEqual([confirmed]);
  });

  it("handles message actions and unread updates for previously unseen scopes", () => {
    const message: ChatMessage = {
      id: "new-message",
      scopeId: "new-scope",
      author: currentUser,
      content: "New",
      createdAt: "2026-07-13T12:00:00.000Z",
      reactions: [],
      attachments: [],
      delivery: "confirmed",
    };
    let state = readyState({
      friends: [],
      requests: [],
      conversations: [],
      servers: [],
      messagesByScope: {},
    });
    state = workspaceReducer(state, { type: "mark-read", scopeId: "unknown" });
    expect(state.unreadMarkers.unknown).toBe(0);
    state = workspaceReducer(state, {
      type: "prepend-messages",
      scopeId: "prepend-scope",
      messages: [message],
    });
    state = workspaceReducer(state, { type: "confirm-message", message });
    state = workspaceReducer(state, {
      type: "fail-message",
      scopeId: "fail-scope",
      clientNonce: "missing",
    });
    state = workspaceReducer(state, {
      type: "retry-message",
      scopeId: "retry-scope",
      clientNonce: "missing",
    });
    state = workspaceReducer(state, {
      type: "replace-message",
      message: { ...message, scopeId: "replace-scope" },
    });
    expect(state.snapshot.messagesByScope["prepend-scope"]).toEqual([message]);
    expect(state.snapshot.messagesByScope["new-scope"]).toEqual([message]);
    expect(state.snapshot.messagesByScope["fail-scope"]).toEqual([]);
    expect(state.snapshot.messagesByScope["retry-scope"]).toEqual([]);
    expect(state.snapshot.messagesByScope["replace-scope"]).toEqual([]);
    expect(
      workspaceReducer(initialWorkspaceState, {
        type: "update-profile",
        user: currentUser,
      }).session,
    ).toBeNull();
  });

  it("updates reply, upload queue, and typing state", () => {
    const message = createFixtureSnapshot().messagesByScope["dm-niko"]![0]!;
    let state = readyState();
    state = workspaceReducer(state, { type: "reply", message });
    expect(state.replyTo).toEqual(message);
    state = workspaceReducer(state, {
      type: "upload",
      action: {
        type: "enqueue",
        item: {
          id: "upload-1",
          name: "note.txt",
          size: 1,
          contentType: "text/plain",
          progress: 0,
          status: "queued",
        },
      },
    });
    expect(state.uploads).toHaveLength(1);
    state = workspaceReducer(state, { type: "typing", scopeId: "dm-niko", users: ["Niko"] });
    expect(state.typingUsers["dm-niko"]).toEqual(["Niko"]);
    state = workspaceReducer(state, {
      type: "typing-event",
      scopeId: "dm-niko",
      userId: "user-luma",
      typing: true,
    });
    state = workspaceReducer(state, {
      type: "typing-event",
      scopeId: "dm-niko",
      userId: "user-luma",
      typing: true,
    });
    expect(state.typingUsers["dm-niko"]).toEqual(["Niko", "user-luma"]);
    state = workspaceReducer(state, {
      type: "typing-event",
      scopeId: "dm-niko",
      userId: "user-luma",
      typing: false,
    });
    expect(state.typingUsers["dm-niko"]).toEqual(["Niko"]);
    state = workspaceReducer(state, { type: "reply", message: null });
    expect(state.replyTo).toBeNull();
  });

  it("validates direct-call events and deduplicates incoming call state", () => {
    const signal = {
      conversation_id: "dm-niko",
      caller_id: "user-niko",
      call_id: "call-1",
      state: "ringing",
      expires_at: "2026-09-05T13:00:00Z",
    };
    expect(directCallSchema.parse(signal)).toEqual(signal);
    expect(
      directCallSchema.safeParse({ resource_type: "voice_channel", state: "joined" }).success,
    ).toBe(false);

    const call = {
      conversationId: "dm-niko",
      caller: createFixtureSnapshot().conversations[0]!.participant,
    };
    let state = workspaceReducer(readyState(), { type: "incoming-call", call });
    const deduplicated = workspaceReducer(state, { type: "incoming-call", call });
    expect(deduplicated).toBe(state);
    state = workspaceReducer(state, { type: "activate-direct-call", conversationId: "dm-niko" });
    expect(state).toMatchObject({ activeDirectCallId: "dm-niko", incomingCall: null });
    expect(workspaceReducer(state, { type: "incoming-call", call })).toBe(state);
    state = workspaceReducer(state, {
      type: "deactivate-direct-call",
      conversationId: "dm-niko",
    });
    expect(state.activeDirectCallId).toBeNull();
  });
});

describe("workspace provider orchestration", () => {
  it("keeps older history chronological when the API page is newest-first", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const originalListMessages = mock.listMessages.bind(mock);
    const originalOldest = createFixtureSnapshot().messagesByScope["dm-niko"]![0]!;
    const newerOlderMessage = {
      ...originalOldest,
      id: "older-page-newer",
      content: "Newer message in older page",
      createdAt: new Date(Date.parse(originalOldest.createdAt) - 60_000).toISOString(),
    };
    const oldestMessage = {
      ...originalOldest,
      id: "older-page-oldest",
      content: "Oldest message in older page",
      createdAt: new Date(Date.parse(originalOldest.createdAt) - 120_000).toISOString(),
    };
    vi.spyOn(mock, "listMessages").mockImplementation(async (scopeId, cursor) => {
      if (scopeId === "dm-niko" && cursor === "older")
        return { items: [newerOlderMessage, oldestMessage], nextCursor: "older-again" };
      return originalListMessages(scopeId, cursor);
    });
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    await act(async () => {
      await result.current.login({ identifier: "ada", password: "orbit-demo" });
    });
    const initialIds = result.current.state.snapshot.messagesByScope["dm-niko"]!.map(
      (message) => message.id,
    );

    await act(async () => {
      expect(await result.current.loadEarlier("dm-niko")).toEqual({
        hasMore: true,
        targetFound: false,
      });
    });

    expect(
      result.current.state.snapshot.messagesByScope["dm-niko"]?.map((message) => message.id),
    ).toEqual(["older-page-oldest", "older-page-newer", ...initialIds]);
  });

  it("returns a server-relative slowmode wait without leaving a failed optimistic message", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    await act(async () => {
      expect(await result.current.login({ identifier: "ada", password: "orbit-demo" })).toBe(true);
    });
    vi.spyOn(mock, "sendMessage").mockRejectedValueOnce(
      new ApiClientError(
        "Wait before sending another message",
        429,
        "channel_slowmode",
        {},
        {
          retry_at: "2099-01-01T00:00:30Z",
          server_time: "2099-01-01T00:00:00Z",
          retry_after_seconds: 30,
        },
      ),
    );
    const started = performance.now();
    let resultStatus: unknown;
    await act(async () => {
      resultStatus = await result.current.sendMessage("channel-lobby", "Keep this draft");
    });
    expect(resultStatus).toBe("slowmode");
    expect(result.current.state.snapshot.messagesByScope["channel-lobby"]).not.toContainEqual(
      expect.objectContaining({ content: "Keep this draft" }),
    );
    const deadline = result.current.state.slowmodeWaits["channel-lobby"]?.deadline;
    expect(deadline).toBeGreaterThanOrEqual(started + 29_000);
    expect(deadline).toBeLessThan(performance.now() + 30_000);
  });

  it("drops a failed retry rejected by slowmode and starts the same cooldown", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    await act(async () => {
      expect(await result.current.login({ identifier: "ada", password: "orbit-demo" })).toBe(true);
    });
    vi.spyOn(mock, "sendMessage")
      .mockRejectedValueOnce(new Error("Network unavailable"))
      .mockRejectedValueOnce(
        new ApiClientError(
          "Wait before sending",
          429,
          "channel_slowmode",
          {},
          {
            retry_at: "2099-01-01T00:00:30Z",
            server_time: "2099-01-01T00:00:00Z",
          },
        ),
      );
    await act(async () => {
      expect(await result.current.sendMessage("channel-lobby", "Retry me")).toBe("failed");
    });
    const failed = result.current.state.snapshot.messagesByScope["channel-lobby"]?.at(-1);
    expect(failed?.delivery).toBe("failed");
    await act(async () => result.current.retryMessage(failed!));
    expect(result.current.state.snapshot.messagesByScope["channel-lobby"]).not.toContainEqual(
      expect.objectContaining({ clientNonce: failed?.clientNonce }),
    );
    expect(result.current.state.slowmodeWaits["channel-lobby"]?.deadline).toBeGreaterThan(
      performance.now() + 29_000,
    );
  });

  it("orchestrates auth, relationships, communities, messages, uploads, and logout", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const clearSession = vi.fn(async () => undefined);
    services.platform = { ...services.platform, clearSession };
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));

    await act(async () => {
      expect(await result.current.login({ identifier: "ada", password: "wrong" })).toBe(false);
    });
    expect(result.current.state.error).toMatch(/sign you in/u);
    act(() => result.current.clearError());
    await act(async () => {
      expect(await result.current.login({ identifier: "ada", password: "orbit-demo" })).toBe(true);
    });
    expect(result.current.state.authStatus).toBe("ready");
    expect(result.current.state.connection).toBe("connected");
    await act(async () =>
      result.current.markRead(
        "dm-niko",
        result.current.state.snapshot.messagesByScope["dm-niko"]!.at(-1)!.id,
      ),
    );
    expect(
      result.current.state.snapshot.conversations.find((item) => item.id === "dm-niko")
        ?.unreadCount,
    ).toBe(0);
    await act(async () => {
      expect(
        await result.current.updateProfile({
          displayName: "Ada Updated",
          bio: "Updated bio",
          customStatus: "In review",
        }),
      ).toMatchObject({ displayName: "Ada Updated" });
    });
    expect(result.current.state.session?.user.displayName).toBe("Ada Updated");
    await act(async () => {
      const profileWithAvatar = await result.current.updateAvatar("attachment-avatar");
      expect(profileWithAvatar.avatarUrl).toContain("data:image/svg+xml");
    });

    await act(async () => {
      await result.current.refreshRelationships();
      expect(await result.current.searchUsers("Mara")).toHaveLength(1);
      await result.current.acceptFriendRequest("request-jules");
      await result.current.cancelFriendRequest("request-mara");
      await result.current.sendFriendRequest("user-mara");
      await result.current.removeFriend("user-luma");
    });
    expect(result.current.state.snapshot.friends.some((friend) => friend.id === "user-luma")).toBe(
      false,
    );
    const maraRequest = result.current.state.snapshot.requests.find(
      (request) => request.user.id === "user-mara",
    );
    expect(maraRequest).toBeDefined();
    await act(async () => {
      await result.current.declineFriendRequest(maraRequest!.id);
      const conversation = await result.current.openConversation("user-mara");
      expect(conversation.participant.username).toBe("mara");
      expect(await result.current.createServer("Test Circle")).toMatchObject({
        name: "Test Circle",
      });
      expect(await result.current.joinServer("ORBIT-2026")).toMatchObject({
        name: "Signal Commons",
      });
    });

    const original = result.current.state.snapshot.messagesByScope["dm-niko"]![0]!;
    act(() => result.current.setReply(original));
    await act(async () => {
      await result.current.sendMessage("dm-niko", "Provider message");
    });
    const sent = result.current.state.snapshot.messagesByScope["dm-niko"]!.at(-1)!;
    expect(sent).toMatchObject({ content: "Provider message", delivery: "confirmed" });
    await act(async () => {
      await result.current.editMessage(sent.id, "Provider edit");
      await result.current.toggleReaction(sent.id, "✨");
      await result.current.loadEarlier("dm-niko");
    });
    expect(result.current.state.snapshot.messagesByScope["dm-niko"]!.at(-1)).toMatchObject({
      content: "Provider edit",
      reactions: [expect.objectContaining({ emoji: "✨" })],
    });
    await act(async () => result.current.deleteMessage(sent.id));
    expect(
      result.current.state.snapshot.messagesByScope["dm-niko"]!.at(-1)?.deletedAt,
    ).toBeTruthy();

    await act(async () => {
      expect(
        await result.current.queueUpload({
          name: "empty.txt",
          size: 0,
          contentType: "text/plain",
          purpose: "attachment",
        }),
      ).toBeNull();
    });
    expect(result.current.state.error).toContain("empty");
    act(() => result.current.clearError());
    await act(async () => {
      expect(
        await result.current.queueUpload({
          name: "note.txt",
          size: 128,
          contentType: "text/plain",
          purpose: "attachment",
        }),
      ).toMatchObject({ filename: "note.txt" });
    });
    expect(result.current.state.uploads.at(-1)?.status).toBe("completed");
    mock.failNext("uploads.start");
    await act(async () => {
      expect(
        await result.current.queueUpload({
          name: "retry.txt",
          size: 64,
          contentType: "text/plain",
          purpose: "attachment",
        }),
      ).toBeNull();
    });
    const failedUpload = result.current.state.uploads.at(-1)!;
    expect(failedUpload.status).toBe("failed");
    await act(async () => {
      expect(await result.current.retryUpload(failedUpload.id)).toMatchObject({
        filename: "retry.txt",
      });
      expect(await result.current.retryUpload("missing")).toBeNull();
    });
    expect(result.current.state.uploads.at(-1)?.status).toBe("completed");
    act(() => result.current.cancelUpload("missing"));

    mock.failNext("messages.send");
    await act(async () => result.current.sendMessage("dm-niko", "Will fail"));
    const failed = result.current.state.snapshot.messagesByScope["dm-niko"]!.at(-1)!;
    expect(failed.delivery).toBe("failed");
    await act(async () => result.current.retryMessage(failed));
    expect(result.current.state.snapshot.messagesByScope["dm-niko"]!.at(-1)?.delivery).toBe(
      "confirmed",
    );
    await act(async () => result.current.retryMessage(original));

    mock.failNext("servers.create");
    await act(async () => expect(await result.current.createServer("Fail")).toBeNull());
    mock.failNext("servers.join");
    await act(async () => expect(await result.current.joinServer("ORBIT-2026")).toBeNull());

    await act(async () => result.current.logout(true));
    expect(result.current.state.authStatus).toBe("anonymous");
    expect(clearSession).toHaveBeenCalledOnce();
  });

  it("revalidates relationship events once and refreshes all workspace state after reconnect", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const fixture = createFixtureSnapshot();
    let requests = structuredClone(fixture.requests);
    let friends = structuredClone(fixture.friends);
    const listRequests = vi
      .spyOn(mock, "listRequests")
      .mockImplementation(async () => structuredClone(requests));
    const listFriends = vi
      .spyOn(mock, "listFriends")
      .mockImplementation(async () => structuredClone(friends));
    const listConversations = vi.spyOn(mock, "listConversations");
    const listServers = vi.spyOn(mock, "listServers");
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    await act(async () => {
      await result.current.login({ identifier: "ada", password: "orbit-demo" });
    });

    requests = [
      ...requests,
      {
        id: "request-live-mara",
        direction: "incoming",
        user: people.find((person) => person.id === "user-mara")!,
        createdAt: "2026-07-17T10:00:00.000Z",
      },
    ];
    act(() => {
      mock.emitDuplicate({
        id: "event-live-request",
        type: "friend.requested",
        sequence: 901,
        data: { request_id: "request-live-mara" },
      });
    });
    await waitFor(() =>
      expect(
        result.current.state.snapshot.requests.some(
          (request) => request.id === "request-live-mara",
        ),
      ).toBe(true),
    );
    expect(listRequests).toHaveBeenCalledTimes(2);
    expect(listFriends).toHaveBeenCalledTimes(2);

    act(() => {
      for (const type of ["friend.request.rejected", "friend.removed", "user.blocked"] as const) {
        mock.emitDuplicate({
          id: `event-${type}`,
          type,
          sequence: 902,
          data: {},
        });
      }
    });
    await waitFor(() => expect(listRequests).toHaveBeenCalledTimes(3));

    friends = [...friends, people.find((person) => person.id === "user-mara")!];
    await act(async () => mock.simulateReconnect());
    await waitFor(() =>
      expect(
        result.current.state.snapshot.friends.some((friend) => friend.id === "user-mara"),
      ).toBe(true),
    );
    expect(listRequests).toHaveBeenCalledTimes(4);
    expect(listFriends).toHaveBeenCalledTimes(4);
    expect(listConversations).toHaveBeenCalledTimes(2);
    expect(listServers).toHaveBeenCalledTimes(2);
  });

  it("polls selected state only while realtime is unavailable", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const listeners = new Set<(state: WorkspaceState["connection"]) => void>();
    let connection: WorkspaceState["connection"] = "idle";
    const publish = (next: WorkspaceState["connection"]) => {
      connection = next;
      listeners.forEach((listener) => listener(next));
    };
    services.realtime = {
      getState: () => connection,
      connect: async () => undefined,
      disconnect: async () => publish("idle"),
      setPresence: async () => true,
      sendTyping: async () => undefined,
      subscribe: () => () => undefined,
      subscribeState: (listener) => {
        listeners.add(listener);
        listener(connection);
        return () => listeners.delete(listener);
      },
    };
    const listFriends = vi.spyOn(mock, "listFriends");
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider fallbackPollMs={10}>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    await act(async () => {
      await result.current.login({ identifier: "ada", password: "orbit-demo" });
    });
    expect(listFriends).toHaveBeenCalledTimes(1);

    await waitFor(() => expect(listFriends.mock.calls.length).toBeGreaterThan(1));
    const callsWhileIdle = listFriends.mock.calls.length;
    act(() => publish("offline"));
    await waitFor(() => expect(listFriends.mock.calls.length).toBeGreaterThan(callsWhileIdle));
    act(() => publish("connected"));
    await waitFor(() => expect(result.current.state.connection).toBe("connected"));
    await waitFor(() => expect(listFriends.mock.calls.length).toBeGreaterThan(callsWhileIdle + 1));
    const callsAfterReconnect = listFriends.mock.calls.length;
    await new Promise((resolve) => setTimeout(resolve, 35));
    expect(listFriends).toHaveBeenCalledTimes(callsAfterReconnect);
  });

  it("registers a valid account through the same protected boundary", async () => {
    const services = createMockServices();
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    await act(async () => {
      expect(
        await result.current.register({
          username: "orbit.user",
          displayName: "Orbit User",
          password: "long-enough-password",
        }),
      ).toBe(true);
    });
    expect(result.current.state.session?.user.displayName).toBe("Orbit User");
    await act(async () => result.current.logout());
  });

  it("handles incoming direct calls, accept, decline, dedupe, and active-call suppression", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    await act(async () => {
      await result.current.login({ identifier: "ada", password: "orbit-demo" });
    });

    act(() => {
      mock.emitDuplicate({
        id: "event-call-local",
        type: "call.state_changed",
        sequence: 700,
        data: {
          resource_type: "direct_call",
          conversation_id: "dm-niko",
          user_id: currentUser.id,
          state: "joined",
          call: {
            conversation_id: "dm-niko",
            call_id: "call-test",
            caller_id: currentUser.id,
            state: "ringing",
            expires_at: new Date(Date.now() + 90000).toISOString(),
          },
        },
      });
    });
    expect(result.current.state.incomingCall).toBeNull();

    act(() => {
      mock.emitDuplicate({
        id: "event-call-incoming",
        type: "call.state_changed",
        sequence: 701,
        data: {
          resource_type: "direct_call",
          conversation_id: "dm-niko",
          user_id: "user-niko",
          state: "joined",
          call: {
            conversation_id: "dm-niko",
            call_id: "call-test",
            caller_id: "user-niko",
            state: "ringing",
            expires_at: new Date(Date.now() + 90000).toISOString(),
          },
        },
      });
    });
    await waitFor(() =>
      expect(result.current.state.incomingCall).toMatchObject({
        conversationId: "dm-niko",
        caller: { id: "user-niko" },
      }),
    );
    const firstIncoming = result.current.state.incomingCall;
    act(() => {
      mock.emitDuplicate({
        id: "event-call-incoming-repeat",
        type: "call.state_changed",
        sequence: 702,
        data: {
          resource_type: "direct_call",
          conversation_id: "dm-niko",
          user_id: "user-niko",
          state: "joined",
          call: {
            conversation_id: "dm-niko",
            call_id: "call-test",
            caller_id: "user-niko",
            state: "ringing",
            expires_at: new Date(Date.now() + 90000).toISOString(),
          },
        },
      });
    });
    expect(result.current.state.incomingCall).toBe(firstIncoming);

    await act(async () => {
      expect(await result.current.acceptIncomingCall()).toBe("dm-niko");
    });
    expect(result.current.state).toMatchObject({
      incomingCall: null,
      activeDirectCallId: "dm-niko",
    });
    expect(services.calls.getSnapshot()).toMatchObject({
      status: "connected",
      resourceType: "direct_call",
      resourceId: "dm-niko",
    });
    act(() => {
      mock.emitDuplicate({
        id: "event-call-active-repeat",
        type: "call.state_changed",
        sequence: 703,
        data: {
          resource_type: "direct_call",
          conversation_id: "dm-niko",
          user_id: "user-niko",
          state: "joined",
          call: {
            conversation_id: "dm-niko",
            call_id: "call-test",
            caller_id: "user-niko",
            state: "ringing",
            expires_at: new Date(Date.now() + 90000).toISOString(),
          },
        },
      });
    });
    expect(result.current.state.incomingCall).toBeNull();

    await act(async () => result.current.endDirectCall("dm-niko"));
    act(() => {
      mock.emitDuplicate({
        id: "event-call-decline",
        type: "call.state_changed",
        sequence: 704,
        data: {
          resource_type: "direct_call",
          conversation_id: "dm-niko",
          user_id: "user-niko",
          state: "joined",
          call: {
            conversation_id: "dm-niko",
            call_id: "call-test-next",
            caller_id: "user-niko",
            state: "ringing",
            expires_at: new Date(Date.now() + 90000).toISOString(),
          },
        },
      });
    });
    await waitFor(() => expect(result.current.state.incomingCall).not.toBeNull());
    act(() => result.current.declineIncomingCall());
    await waitFor(() => expect(result.current.state.incomingCall).toBeNull());
  });

  it("does not resurrect a cancelled call from a late replay", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    await act(async () => {
      await result.current.login({ identifier: "ada", password: "orbit-demo" });
    });
    const call = {
      conversation_id: "dm-niko",
      call_id: "late-call",
      caller_id: "user-niko",
      expires_at: new Date(Date.now() + 90000).toISOString(),
    };
    act(() => {
      mock.emitDuplicate({
        id: "terminal-first",
        type: "call.state_changed",
        sequence: 910,
        data: { call: { ...call, state: "ended" } },
      });
    });
    act(() => {
      mock.emitDuplicate({
        id: "late-ringing",
        type: "call.state_changed",
        sequence: 911,
        data: { call: { ...call, state: "ringing" } },
      });
    });
    expect(result.current.state.incomingCall).toBeNull();
  });

  it("retries a hangup after network restoration without rejoining media", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    await act(async () => {
      await result.current.login({ identifier: "ada", password: "orbit-demo" });
    });
    await act(async () => {
      await result.current.startDirectCall("dm-niko");
    });
    const command = vi
      .spyOn(mock, "commandDirectCall")
      .mockRejectedValueOnce(new TypeError("Network unavailable"));
    await act(async () => {
      await result.current.endDirectCall();
    });
    expect(result.current.state.activeDirectCallId).toBeNull();
    await act(async () => {
      await mock.simulateReconnect();
    });
    await waitFor(() => expect(command).toHaveBeenCalledTimes(2));
    expect((await mock.listDirectCalls())[0]?.state).toBe("ended");
    expect(result.current.state.activeDirectCallId).toBeNull();
  });

  it("restores unread pages, updates badges and validates notification navigation against the active account", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const snapshot = createFixtureSnapshot();
    const original = snapshot.messagesByScope["dm-niko"]![0]!;
    const listMessages = mock.listMessages.bind(mock);
    const pages = vi.spyOn(mock, "listMessages").mockImplementation(async (scopeId, cursor) => {
      if (scopeId !== "dm-niko") return listMessages(scopeId, cursor);
      if (!cursor)
        return { items: [{ ...original, id: "own", author: currentUser }], nextCursor: "page-two" };
      if (cursor === "page-two")
        return {
          items: [{ ...original, id: "mention", content: `@${currentUser.username}` }],
          nextCursor: "page-three",
        };
      return { items: [{ ...original, id: "other" }] };
    });
    let activate: ((target: NotificationTarget) => void) | undefined;
    const unsubscribe = vi.fn();
    const badge = vi.fn(async () => false);
    services.platform = {
      ...services.platform,
      setUnreadBadge: badge,
      onNotificationClick: (listener) => {
        activate = listener;
        return unsubscribe;
      },
    };
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result, unmount } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    await act(async () => {
      await result.current.login({ identifier: "ada", password: "orbit-demo" });
    });
    expect(pages).toHaveBeenCalledWith("dm-niko", "page-three");
    expect(result.current.state.snapshot.messagesByScope["dm-niko"]).toHaveLength(3);
    expect(
      result.current.state.snapshot.messagesByScope["dm-niko"]?.map((message) => message.id),
    ).toEqual(["mention", "other", "own"]);
    expect(badge).toHaveBeenCalledWith(expect.any(Number));
    window.location.hash = "#/app/friends";
    act(() => activate?.({ userId: "another-user", scopeId: "dm-niko", messageId: "mention" }));
    expect(window.location.hash).toBe("#/app/friends");
    act(() => activate?.({ userId: currentUser.id, scopeId: "missing", messageId: "mention" }));
    expect(window.location.hash).toBe("#/app/friends");
    act(() => activate?.({ userId: currentUser.id, scopeId: "dm-niko", messageId: "mention" }));
    expect(window.location.hash).toContain("/app/dm/dm-niko?message=mention");
    act(() =>
      activate?.({
        userId: currentUser.id,
        scopeId: "channel-lobby",
        serverId: "wrong",
        messageId: "mention",
      }),
    );
    expect(window.location.hash).toContain("/app/dm/dm-niko?message=mention");
    act(() =>
      activate?.({
        userId: currentUser.id,
        scopeId: "channel-lobby",
        serverId: "server-drift",
        messageId: "mention",
      }),
    );
    expect(window.location.hash).toContain(
      "/app/server/server-drift/channel-lobby?message=mention",
    );
    await act(async () => {
      await result.current.markRead("dm-niko", "mention");
    });
    expect(
      result.current.state.snapshot.conversations.find((scope) => scope.id === "dm-niko")
        ?.unreadCount,
    ).toBe(0);
    unmount();
    expect(unsubscribe).toHaveBeenCalledOnce();
  });

  it("respects focus, exact mentions, muted sources and preview privacy on real event handling", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const showNotification = vi.fn(async () => true);
    const focused = vi.spyOn(document, "hasFocus").mockReturnValue(false);
    services.platform = { ...services.platform, showNotification };
    useNotifications
      .getState()
      .updatePolicy(currentUser.id, { enabled: true, mode: "mentions", preview: false });
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    await act(async () => {
      await result.current.login({ identifier: "ada", password: "orbit-demo" });
    });
    const original = createFixtureSnapshot().messagesByScope["dm-niko"]![0]!;
    let sequence = 1000;
    const emit = async (
      message: Partial<ChatMessage>,
      type: "message.created" | "message.updated" = "message.created",
    ) => {
      sequence += 1;
      await act(async () => {
        mock.emitDuplicate({
          id: `event-${sequence}`,
          sequence,
          type,
          data: { message: { ...original, id: `message-${sequence}`, ...message } },
        });
      });
    };
    await emit({ content: `@${currentUser.username}2` });
    await emit({ content: currentUser.displayName });
    await emit({
      content: "reply only",
      replyTo: { id: "reply", authorName: currentUser.username, excerpt: "hello" },
    });
    expect(showNotification).not.toHaveBeenCalled();
    focused.mockReturnValue(true);
    await emit({ content: `@${currentUser.username}` });
    expect(showNotification).not.toHaveBeenCalled();
    focused.mockReturnValue(false);
    await emit({ content: `@${currentUser.username}`, scopeId: "unknown" });
    await emit({ content: `@${currentUser.username}`, deletedAt: original.createdAt });
    await emit({ content: `@${currentUser.username}`, author: currentUser });
    await emit({ content: `@${currentUser.username}` }, "message.updated");
    expect(showNotification).not.toHaveBeenCalled();
    await emit({ content: `@${currentUser.username}` });
    expect(showNotification).toHaveBeenLastCalledWith(
      expect.objectContaining({ title: "OrbitChat", body: "You were mentioned" }),
    );
    useNotifications.getState().setOverride(currentUser.id, "dm:dm-niko", "none");
    await emit({ content: `@${currentUser.username}` });
    expect(showNotification).toHaveBeenCalledOnce();
    useNotifications.getState().setOverride(currentUser.id, "server:server-drift", "none");
    await emit({ content: `@${currentUser.username}`, scopeId: "channel-lobby" });
    expect(showNotification).toHaveBeenCalledOnce();
    useNotifications.getState().setOverride(currentUser.id, "channel:channel-lobby", "all");
    useNotifications.getState().updatePolicy(currentUser.id, { preview: true });
    await emit({ content: "", scopeId: "channel-lobby" });
    expect(showNotification).toHaveBeenLastCalledWith(
      expect.objectContaining({
        title: original.author.displayName,
        body: "Sent an attachment",
        target: {
          userId: currentUser.id,
          scopeId: "channel-lobby",
          messageId: `message-${sequence}`,
          serverId: "server-drift",
        },
      }),
    );
    await emit({ content: "Visible preview", scopeId: "channel-lobby" });
    expect(showNotification).toHaveBeenLastCalledWith(
      expect.objectContaining({ body: "Visible preview" }),
    );
    useNotifications.setState({ policies: {} });
    focused.mockRestore();
  });

  it("restores incoming-message notifications when a temporary mute expires", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const showNotification = vi.fn(async () => true);
    const focused = vi.spyOn(document, "hasFocus").mockReturnValue(false);
    services.platform = { ...services.platform, showNotification };
    useNotifications.getState().updatePolicy(currentUser.id, { enabled: true, mode: "all" });
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result, unmount } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    await act(async () => {
      await result.current.login({ identifier: "ada", password: "orbit-demo" });
    });

    vi.useFakeTimers();
    const now = Date.now();
    useNotifications.getState().setMute(currentUser.id, "dm:dm-niko", "one-hour", now);
    const original = createFixtureSnapshot().messagesByScope["dm-niko"]![0]!;
    const emit = (id: string, sequence: number) => {
      act(() => {
        mock.emitDuplicate({
          id: `event-${id}`,
          sequence,
          type: "message.created",
          data: {
            message: { ...original, id: `message-${id}`, content: "Hello from Niko" },
          },
        });
      });
    };

    try {
      emit("muted", 8000);
      expect(showNotification).not.toHaveBeenCalled();
      await vi.advanceTimersByTimeAsync(3_600_000);
      emit("unmuted", 8001);
      expect(showNotification).toHaveBeenCalledOnce();
      expect(showNotification).toHaveBeenCalledWith(
        expect.objectContaining({ body: "New message" }),
      );
    } finally {
      unmount();
      focused.mockRestore();
      vi.useRealTimers();
      useNotifications.setState({ policies: {}, storageError: false });
    }
  });

  it("suppresses duplicate incoming-message notifications", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const showNotification = vi.fn(async () => true);
    services.platform = { ...services.platform, showNotification };
    useNotifications.getState().updatePolicy(currentUser.id, { enabled: true });
    window.location.hash = "#/app/friends";
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    const incoming = createFixtureSnapshot().messagesByScope["dm-niko"]![0]!;
    act(() => {
      mock.emitDuplicate({
        id: "event-anonymous-notification",
        type: "message.created",
        sequence: 899,
        data: { message: { ...incoming, id: "message-anonymous-notification" } },
      });
    });
    expect(showNotification).not.toHaveBeenCalled();
    await act(async () => {
      await result.current.login({ identifier: "ada", password: "orbit-demo" });
    });
    act(() => {
      mock.emitDuplicate({
        id: "event-incoming-notification",
        type: "message.created",
        sequence: 900,
        data: {
          message: { ...incoming, id: "message-incoming-notification", content: "" },
        },
      });
    });
    await waitFor(() => expect(showNotification).toHaveBeenCalledOnce());
    expect(showNotification).toHaveBeenCalledWith({
      title: "OrbitChat",
      body: "New message",
      target: {
        userId: currentUser.id,
        scopeId: "dm-niko",
        messageId: "message-incoming-notification",
      },
    });
    useNotifications.setState({ policies: {} });
  });
});

it("keeps newer reaction snapshots during refresh and invalidates an unloaded reply target", () => {
  let state = readyState();
  const original = state.snapshot.messagesByScope["dm-niko"]![0]!;
  const current = {
    ...original,
    reactionsRevision: 4,
    reactions: [{ emoji: "👍", count: 2, reactedByMe: true }],
  };
  state.snapshot.messagesByScope["dm-niko"] = [
    current,
    {
      ...original,
      id: "reply-only",
      replyTo: { id: "unloaded-original", authorName: "Original author", excerpt: "Previous text" },
    },
  ];
  const refreshed = structuredClone(state.snapshot);
  refreshed.messagesByScope["dm-niko"]![0] = { ...current, reactionsRevision: 3, reactions: [] };
  state = workspaceReducer(state, { type: "refresh", snapshot: refreshed });
  expect(state.snapshot.messagesByScope["dm-niko"]![0]?.reactions[0]?.count).toBe(2);
  state = workspaceReducer(state, { type: "invalidate-reply", messageId: "unloaded-original" });
  expect(state.snapshot.messagesByScope["dm-niko"]![1]?.replyTo).toMatchObject({
    unavailable: true,
    excerpt: "Original message unavailable",
  });
  state = workspaceReducer(state, { type: "reply", message: current });
  expect(workspaceReducer(state, { type: "reply-sent", messageId: "different" }).replyTo).toBe(
    current,
  );
  expect(workspaceReducer(state, { type: "reply-sent", messageId: current.id }).replyTo).toBeNull();
});

describe("moderation state synchronization", () => {
  it("drops cached content, typing and replies for servers whose access was revoked", () => {
    const snapshot = createFixtureSnapshot();
    const lobbyMessage = snapshot.messagesByScope["channel-lobby"]![0]!;
    let state: WorkspaceState = {
      ...readyState(snapshot),
      replyTo: lobbyMessage,
      typingUsers: { "channel-lobby": ["user-niko"], "dm-niko": ["user-niko"] },
    };
    state = workspaceReducer(state, {
      type: "set-servers",
      servers: snapshot.servers.filter((server) => server.id !== "server-drift"),
    });
    expect(state.snapshot.messagesByScope["channel-lobby"]).toBeUndefined();
    expect(state.snapshot.messagesByScope["channel-garden"]).toBeDefined();
    expect(state.snapshot.messagesByScope["dm-niko"]).toBeDefined();
    expect(state.typingUsers).toEqual({ "dm-niko": ["user-niko"] });
    expect(state.replyTo).toBeNull();
    const unchanged = workspaceReducer(state, {
      type: "set-servers",
      servers: state.snapshot.servers,
    });
    expect(unchanged.snapshot.messagesByScope).toBe(state.snapshot.messagesByScope);
  });

  it("deletes as moderator, leaves revoked voice rooms and refreshes when a timeout ends", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>
        <WorkspaceProvider>{children}</WorkspaceProvider>
      </ServiceProvider>
    );
    const { result } = renderHook(() => useWorkspace(), { wrapper });
    await waitFor(() => expect(result.current.state.authStatus).toBe("anonymous"));
    await act(async () => {
      await result.current.login({ identifier: "ada", password: "orbit-demo" });
    });
    const target = result.current.state.snapshot.messagesByScope["channel-lobby"]!.find(
      (message) => message.author.id !== currentUser.id,
    )!;
    await act(async () => result.current.moderatorDeleteMessage(target.id, "Spam"));
    expect(
      result.current.state.snapshot.messagesByScope["channel-lobby"]!.find(
        (message) => message.id === target.id,
      )?.deletedAt,
    ).toBeTruthy();

    const leave = vi.spyOn(services.calls, "leave").mockResolvedValue(undefined);
    vi.spyOn(services.calls, "getSnapshot").mockReturnValue({
      ...services.calls.getSnapshot(),
      status: "connected",
      resourceType: "voice_channel",
      resourceId: "channel-hush",
    });
    const remaining = result.current.state.snapshot.servers.filter(
      (server) => server.id !== "server-drift",
    );
    const timedOut = remaining.map((server, index) =>
      index === 0
        ? {
            ...server,
            capabilities: {
              create_invites: false,
              manage_channels: false,
              manage_roles: false,
              manage_invites: false,
              manage_messages: false,
              manage_messages_channel_ids: [],
              kick_members: false,
              ban_members: false,
              moderate_members: false,
              view_audit_log: false,
              // A client clock far ahead of the server must not strand the refresh.
              timeout_until: "2000-01-01T00:00:00.000Z",
              server_time: "1999-12-31T23:59:59.900Z",
            },
            timeoutRefreshAt: Date.now() - 60_000,
          }
        : server,
    );
    const listServers = vi.spyOn(services.servers, "listServers").mockResolvedValue(timedOut);
    await act(async () => result.current.refreshServers());
    await waitFor(() => expect(leave).toHaveBeenCalledTimes(1));
    listServers.mockClear();
    listServers.mockResolvedValue(remaining);
    await waitFor(() => expect(listServers).toHaveBeenCalled(), { timeout: 4000 });
  });
});
