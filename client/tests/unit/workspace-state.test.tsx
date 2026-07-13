import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { ChatMessage, Session, WorkspaceSnapshot } from "../../src/renderer/domain/models";
import { createOptimisticMessage } from "../../src/renderer/features/messages/optimistic";
import { ServiceProvider, createMockServices } from "../../src/renderer/services/context";
import { DeterministicMockClient } from "../../src/renderer/services/mock/DeterministicMockClient";
import { createFixtureSnapshot, currentUser } from "../../src/renderer/services/mock/fixtures";
import {
  WorkspaceProvider,
  initialWorkspaceState,
  useWorkspace,
  workspaceReducer,
  type WorkspaceState,
} from "../../src/renderer/state/workspace";
import { usePreferences } from "../../src/renderer/state/preferences";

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
});

describe("workspace provider orchestration", () => {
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
          email: "orbit@example.com",
          username: "orbit.user",
          displayName: "Orbit User",
          password: "long-enough-password",
        }),
      ).toBe(true);
    });
    expect(result.current.state.session?.user.displayName).toBe("Orbit User");
    await act(async () => result.current.logout());
  });

  it("suppresses duplicate incoming-message notifications", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    const showNotification = vi.fn(async () => true);
    services.platform = { ...services.platform, showNotification };
    usePreferences.setState({ desktopNotifications: true, mentionNotifications: true });
    window.location.hash = "#/app/friends";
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
    const incoming = createFixtureSnapshot().messagesByScope["dm-niko"]![0]!;
    act(() => {
      mock.emitDuplicate({
        id: "event-incoming-notification",
        type: "message.created",
        sequence: 900,
        data: { message: { ...incoming, id: "message-incoming-notification" } },
      });
    });
    await waitFor(() => expect(showNotification).toHaveBeenCalledOnce());
    expect(showNotification).toHaveBeenCalledWith({
      title: incoming.author.displayName,
      body: incoming.content,
    });
    usePreferences.setState({ desktopNotifications: false, mentionNotifications: true });
  });
});
