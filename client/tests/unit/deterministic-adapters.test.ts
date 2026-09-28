import { describe, expect, it, vi } from "vitest";

import { DeterministicCallAdapter } from "../../src/renderer/services/mock/DeterministicCallAdapter";
import {
  DeterministicMockClient,
  MockServiceError,
} from "../../src/renderer/services/mock/DeterministicMockClient";
import type { RealtimeEvent } from "../../src/renderer/services/ports";

describe("deterministic application adapter", () => {
  it("handles authentication, profiles, search, and deterministic failure injection", async () => {
    const client = new DeterministicMockClient({ latencyMs: 0 });
    await expect(client.restoreSession()).resolves.toBeNull();
    await expect(client.login({ identifier: "", password: "wrong" })).rejects.toMatchObject({
      code: "invalid_credentials",
    });
    await expect(
      client.register({ username: "x", displayName: "X", password: "short" }),
    ).rejects.toMatchObject({ code: "validation_failed" });
    const session = await client.login({ identifier: "ada", password: "orbit-demo" });
    expect(session.accessToken).toContain("mock-access");
    await expect(client.restoreSession()).resolves.toEqual(session);
    await expect(client.getProfile("user-niko")).resolves.toMatchObject({ username: "niko" });
    await expect(client.getProfile("missing")).rejects.toMatchObject({ code: "not_found" });
    await expect(client.searchUsers("  ")).resolves.toEqual([]);
    await expect(client.searchUsers("LUMA")).resolves.toHaveLength(1);
    await expect(
      client.updateProfile({ displayName: "Ada North", bio: "Updated", customStatus: "Testing" }),
    ).resolves.toMatchObject({ displayName: "Ada North" });
    const profileWithAvatar = await client.updateAvatar("attachment-avatar");
    expect(profileWithAvatar.avatarUrl).toMatch(/^data:image\/svg\+xml/u);
    await expect(client.updateAvatar("  ")).rejects.toMatchObject({ code: "validation_failed" });
    client.failNext("users.search");
    await expect(client.searchUsers("niko")).rejects.toEqual(
      expect.objectContaining({ name: "MockServiceError", code: "simulated_failure" }),
    );
    await client.logout();
    await expect(client.restoreSession()).resolves.toBeNull();
    await client.register({
      username: "new.user",
      displayName: "New User",
      password: "long-enough-password",
    });
    await client.logoutAll();
    await expect(client.restoreSession()).resolves.toBeNull();
  });

  it("implements friend request and conversation workflows", async () => {
    const client = new DeterministicMockClient({ latencyMs: 0 });
    const events: RealtimeEvent[] = [];
    const unsubscribe = client.subscribe((event) => events.push(event));
    expect(await client.listFriends()).toHaveLength(2);
    expect(await client.listRequests()).toHaveLength(2);
    const existing = await client.sendRequest("user-mara");
    expect(existing.id).toBe("request-mara");
    const created = await client.sendRequest("user-jules");
    // Jules already has an incoming request, so that request is returned unchanged.
    expect(created.id).toBe("request-jules");
    await expect(client.sendRequest("missing")).rejects.toMatchObject({ code: "not_found" });
    const accepted = await client.acceptRequest("request-jules");
    expect(accepted.username).toBe("jules");
    await expect(client.acceptRequest("missing")).rejects.toMatchObject({ code: "not_found" });
    const outgoing = await client.sendRequest("user-mara");
    await client.cancelRequest(outgoing.id);
    const newOutgoing = await client.sendRequest("user-mara");
    await client.declineRequest(newOutgoing.id);
    await client.removeFriend("user-niko");
    expect(await client.listFriends()).not.toEqual(
      expect.arrayContaining([expect.objectContaining({ id: "user-niko" })]),
    );
    expect(events.some((event) => event.type === "friend.request.accepted")).toBe(true);

    const existingConversation = await client.openOrCreate("user-niko");
    expect(existingConversation.id).toBe("dm-niko");
    const createdConversation = await client.openOrCreate("user-mara");
    expect(createdConversation.participant.id).toBe("user-mara");
    await expect(client.openOrCreate("missing")).rejects.toMatchObject({ code: "not_found" });
    await client.markRead("dm-niko", "msg-n-4");
    expect(
      (await client.listConversations()).find((item) => item.id === "dm-niko")?.unreadCount,
    ).toBe(0);
    await client.markRead("missing", "message");
    unsubscribe();
  });

  it("creates and joins communities and reads channels and members", async () => {
    const client = new DeterministicMockClient({ latencyMs: 0 });
    expect(await client.listServers()).toHaveLength(2);
    const created = await client.createServer("Quiet Studio");
    expect(created).toMatchObject({ name: "Quiet Studio", initials: "QS" });
    expect(await client.listChannels(created.id)).toHaveLength(1);
    expect(await client.listChannels("missing")).toEqual([]);
    expect(await client.listMembers(created.id)).toHaveLength(1);
    await expect(client.listMembers("missing")).rejects.toMatchObject({ code: "not_found" });
    await expect(client.joinInvitation("expired")).rejects.toMatchObject({
      code: "invite_invalid",
    });
    await expect(client.joinInvitation(" orbit-2026 ")).resolves.toMatchObject({
      name: "Signal Commons",
    });
  });

  it("moderates deterministic members through the same capability and target rules", async () => {
    const client = new DeterministicMockClient({ latencyMs: 0 });
    const events: string[] = [];
    client.subscribe((event) => events.push(event.type));
    const joined = await client.joinInvitation("ORBIT-2026");
    const self = joined.memberships!.find((item) => item.userId === joined.ownerId)!;
    const guest = joined.memberships!.find((item) => item.userId !== joined.ownerId)!;
    await expect(client.kickMember(joined.id, self.memberId)).rejects.toMatchObject({
      code: "owner_protected",
    });
    await expect(client.banMember(joined.id, "missing")).rejects.toMatchObject({
      code: "member_not_found",
    });
    await expect(client.kickMember("server-drift", guest.memberId)).rejects.toMatchObject({
      code: "permission_denied",
    });
    await client.timeoutMember(joined.id, guest.memberId, 60);
    let server = (await client.listServers()).find((item) => item.id === joined.id)!;
    expect(
      server.memberships?.find((item) => item.memberId === guest.memberId)?.timeoutUntil,
    ).toEqual(expect.any(String));
    await client.removeMemberTimeout(joined.id, guest.memberId);
    server = (await client.listServers()).find((item) => item.id === joined.id)!;
    expect(
      server.memberships?.find((item) => item.memberId === guest.memberId)?.timeoutUntil,
    ).toBeUndefined();
    await client.kickMember(joined.id, guest.memberId);
    expect(await client.listMembers(joined.id)).toHaveLength(1);
    await expect(client.banMember(joined.id, guest.memberId)).rejects.toMatchObject({
      code: "member_not_found",
    });
    expect(events).toEqual(["member.updated", "member.updated", "member.left"]);

    const other = (await client.listMessages("channel-lobby")).items.find(
      (message) => message.author.id !== joined.ownerId,
    )!;
    const moderated = await client.moderatorDeleteMessage(other.id);
    expect(moderated).toMatchObject({ content: "", attachments: [], reactions: [] });
    expect(moderated.deletedAt).toEqual(expect.any(String));
    const own = await client.sendMessage({
      scopeId: "channel-lobby",
      content: "Mine",
      clientNonce: "moderation-own",
    });
    await expect(client.moderatorDeleteMessage(own.id)).rejects.toMatchObject({
      code: "invalid_moderation_target",
    });
  });

  it("supports history, idempotent sends, replies, edits, deletion, and reaction branches", async () => {
    const client = new DeterministicMockClient({ latencyMs: 0 });
    const lobby = await client.listMessages("channel-lobby");
    expect(lobby.items).toHaveLength(72);
    expect(lobby.nextCursor).toBe("older");
    await expect(client.listMessages("channel-lobby", "older")).resolves.toEqual({ items: [] });
    await expect(client.listMessages("unknown")).resolves.toEqual({ items: [] });

    const input = {
      scopeId: "dm-niko",
      content: "Replying",
      clientNonce: "nonce-42",
      replyToId: "msg-n-1",
      attachmentIds: ["attachment-1"],
    };
    const sent = await client.sendMessage(input);
    expect(sent).toMatchObject({ delivery: "confirmed", replyTo: { id: "msg-n-1" } });
    expect(sent.attachments).toHaveLength(1);
    await expect(client.sendMessage(input)).resolves.toEqual(sent);
    const plain = await client.sendMessage({
      scopeId: "new-scope",
      content: "First",
      clientNonce: "nonce-new",
    });
    expect(plain.replyTo).toBeUndefined();
    await expect(
      client.sendMessage({ ...input, clientNonce: "bad-reply", replyToId: "missing" }),
    ).rejects.toMatchObject({ code: "not_found" });

    const edited = await client.editMessage(sent.id, "Edited");
    expect(edited.content).toBe("Edited");
    expect(typeof edited.editedAt).toBe("string");
    let reaction = await client.toggleReaction("msg-n-3", "✨");
    expect(reaction.reactions[0]).toMatchObject({ count: 1, reactedByMe: false });
    reaction = await client.toggleReaction("msg-n-3", "✨");
    expect(reaction.reactions[0]).toMatchObject({ count: 2, reactedByMe: true });
    reaction = await client.toggleReaction(sent.id, "🌿");
    expect(reaction.reactions[0]).toMatchObject({ count: 1, reactedByMe: true });
    reaction = await client.toggleReaction(sent.id, "🌿");
    expect(reaction.reactions).toEqual([]);
    const deleted = await client.deleteMessage(sent.id);
    expect(deleted.content).toBe("");
    expect(typeof deleted.deletedAt).toBe("string");
    await expect(client.editMessage("missing", "x")).rejects.toBeInstanceOf(MockServiceError);
  });

  it("searches deterministic messages with combined filters and stable cursors", async () => {
    const client = new DeterministicMockClient({ latencyMs: 0 });
    const attachmentsOnly = await client.searchMessages({ query: "  ", hasAttachments: true });
    expect(attachmentsOnly.items).toHaveLength(1);
    expect(attachmentsOnly.items[0]).toMatchObject({
      messageId: "msg-lobby-013",
      scope: { kind: "channel", id: "channel-lobby" },
      authorId: "user-ada",
      attachmentCount: 1,
    });

    const filtered = await client.searchMessages({
      query: "FIELD NOTE 13",
      authorId: "user-ada",
      scope: { kind: "channel", id: "channel-lobby" },
      hasAttachments: true,
      after: "2026-07-13T08:12:00.000Z",
      before: "2026-07-13T08:13:00.000Z",
    });
    expect(filtered.items.map((item) => item.messageId)).toEqual(["msg-lobby-013"]);
    await expect(
      client.searchMessages({
        ...{
          query: "FIELD NOTE 13",
          authorId: "user-ada",
          scope: { kind: "channel", id: "channel-lobby" },
          hasAttachments: true,
          after: "2026-07-13T08:13:00.000Z",
          before: "2026-07-13T08:14:00.000Z",
        },
      }),
    ).resolves.toMatchObject({ items: [] });

    const first = await client.searchMessages({ query: "field note" });
    const firstCursor = first.nextCursor;
    expect(firstCursor).toBe("25");
    if (firstCursor === undefined) throw new Error("Expected another search page");
    const second = await client.searchMessages({ query: "field note", cursor: firstCursor });
    const secondCursor = second.nextCursor;
    expect(secondCursor).toBe("50");
    if (secondCursor === undefined) throw new Error("Expected a third search page");
    const third = await client.searchMessages({ query: "field note", cursor: secondCursor });
    const allItems = [...first.items, ...second.items, ...third.items];
    expect(first.items).toHaveLength(25);
    expect(first.nextCursor).toBe("25");
    expect(second.nextCursor).toBe("50");
    expect(third.nextCursor).toBeUndefined();
    expect(allItems).toHaveLength(71);
    expect(new Set(allItems.map((item) => item.messageId)).size).toBe(allItems.length);
    expect(allItems[0]?.messageId).toBe("msg-lobby-072");
    expect(allItems.at(-1)?.messageId).toBe("msg-lobby-001");
  });

  it("paginates scoped pins, masks deleted messages, and emits idempotent transitions", async () => {
    const client = new DeterministicMockClient({ latencyMs: 0 });
    const events: RealtimeEvent[] = [];
    client.subscribe((event) => events.push(event));
    const lobbyMessages = (await client.listMessages("channel-lobby")).items;
    for (const message of lobbyMessages.slice(0, 51)) await client.pinMessage(message.id);

    const channelScope = { kind: "channel", id: "channel-lobby" } as const;
    const first = await client.listPinnedMessages(channelScope);
    const second = await client.listPinnedMessages(channelScope, first.nextCursor);
    const complete = [...first.items, ...second.items];
    expect(first.items).toHaveLength(50);
    expect(first.nextCursor).toBe("50");
    expect(second.items).toHaveLength(1);
    expect(second.nextCursor).toBeUndefined();
    expect(new Set(complete.map((item) => item.messageId)).size).toBe(51);
    expect(
      (await client.listPinnedMessages(channelScope)).items.map((item) => item.messageId),
    ).toEqual(first.items.map((item) => item.messageId));
    expect(await client.listPinnedMessages({ kind: "conversation", id: "channel-lobby" })).toEqual({
      items: [],
    });

    await client.deleteMessage("msg-lobby-013");
    await expect(client.pinMessage("msg-lobby-013")).rejects.toMatchObject({
      code: "message_deleted",
    });
    const refreshed = [
      ...(await client.listPinnedMessages(channelScope)).items,
      ...(await client.listPinnedMessages(channelScope, first.nextCursor)).items,
    ];
    const deletedPin = refreshed.find((item) => item.messageId === "msg-lobby-013");
    expect(deletedPin).toMatchObject({
      authorId: null,
      author: null,
      content: null,
    });
    expect(typeof deletedPin?.deletedAt).toBe("string");
    expect(JSON.stringify(deletedPin)).not.toContain("navigation-sketch.png");

    await client.pinMessage("msg-n-1");
    await expect(
      client.listPinnedMessages({ kind: "conversation", id: "dm-niko" }),
    ).resolves.toMatchObject({ items: [expect.objectContaining({ messageId: "msg-n-1" })] });
    const eventsBeforeNoop = events.length;
    await client.pinMessage("msg-lobby-014");
    expect(events).toHaveLength(eventsBeforeNoop);
    await client.unpinMessage("msg-lobby-014");
    const eventsAfterUnpin = events.length;
    await client.unpinMessage("msg-lobby-014");
    expect(events).toHaveLength(eventsAfterUnpin);
    expect(events.at(-1)).toMatchObject({
      type: "message.pin_updated",
      data: { message_id: "msg-lobby-014", is_pinned: false, pinned_at: null },
    });
  });

  it("uploads, cancels, downloads, and provides scoped media metadata", async () => {
    const client = new DeterministicMockClient({ latencyMs: 0 });
    const progress: number[] = [];
    const file = await client.upload(
      { name: "note.txt", contentType: "text/plain", size: 128, purpose: "attachment" },
      (value) => progress.push(value),
      new AbortController().signal,
    );
    expect(file.kind).toBe("file");
    expect(progress).toEqual([0.15, 0.38, 0.68, 1]);
    const image = await client.upload(
      { name: "image.png", contentType: "image/png", size: 256, purpose: "avatar" },
      vi.fn(),
      new AbortController().signal,
    );
    expect(image.kind).toBe("image");
    const voice = await client.upload(
      { name: "voice.webm", contentType: "audio/webm", size: 512, purpose: "voice-message" },
      vi.fn(),
      new AbortController().signal,
    );
    expect(voice).toMatchObject({ kind: "voice", durationMs: 6_400 });
    expect(client.uploads()).toHaveLength(3);
    const downloaded = await client.download(file.id);
    expect(downloaded.byteLength).toBeGreaterThan(0);
    expect(new TextDecoder().decode(downloaded)).toContain("deterministic attachment");

    const aborted = new AbortController();
    aborted.abort();
    await expect(
      client.upload(
        { name: "cancel.txt", contentType: "text/plain", size: 1, purpose: "attachment" },
        vi.fn(),
        aborted.signal,
      ),
    ).rejects.toMatchObject({ name: "AbortError" });
    expect(client.uploads().at(-1)?.status).toBe("cancelled");
    await expect(client.getMediaToken("voice-room")).resolves.toMatchObject({
      room: "channel-voice-room",
    });
    await expect(client.getMediaToken("dm-niko", "direct_call")).resolves.toMatchObject({
      room: "direct-dm-niko",
    });
    await expect(client.listDevices()).resolves.toEqual(
      expect.arrayContaining([expect.objectContaining({ id: "fake-microphone" })]),
    );
    const levels: number[] = [];
    const microphoneTest = await client.startMicrophoneTest("fake-microphone", (level) =>
      levels.push(level),
    );
    expect(microphoneTest.kind).toBe("synthetic");
    microphoneTest.stop();
    expect(levels).toEqual([0.62, 0]);
    const cameraPreview = await client.startCameraPreview(
      "fake-camera",
      document.createElement("video"),
    );
    expect(cameraPreview.kind).toBe("synthetic");
    expect(cameraPreview.stop()).toBeUndefined();
  });

  it("publishes connection, typing, reconnect, and duplicate scenarios", async () => {
    const client = new DeterministicMockClient({ latencyMs: 0 });
    const states: string[] = [];
    const events: RealtimeEvent[] = [];
    const unsubscribeState = client.subscribeState((state) => states.push(state));
    const unsubscribeEvent = client.subscribe((event) => events.push(event));
    expect(client.getState()).toBe("idle");
    await client.connect();
    await client.sendTyping("dm-niko", true);
    await client.sendTyping("dm-niko", false);
    await client.simulateReconnect();
    const duplicate: RealtimeEvent = {
      id: "dup",
      type: "presence.changed",
      sequence: 99,
      data: {},
    };
    client.emitDuplicate(duplicate);
    await client.disconnect();
    expect(states).toEqual([
      "idle",
      "connecting",
      "connected",
      "offline",
      "reconnecting",
      "connected",
      "idle",
    ]);
    expect(events.filter((event) => event.id === "dup")).toHaveLength(2);
    expect(events.slice(0, 2).map((event) => event.type)).toEqual([
      "typing.started",
      "typing.stopped",
    ]);
    unsubscribeState();
    unsubscribeEvent();
  });
});

describe("deterministic call adapter", () => {
  it("only reflects media tracks after operations resolve", async () => {
    const adapter = new DeterministicCallAdapter(0);
    const snapshots: string[] = [];
    const unsubscribe = adapter.subscribe((snapshot) => snapshots.push(snapshot.status));
    expect(adapter.getSnapshot().status).toBe("idle");
    await adapter.join("channel-hush");
    expect(adapter.getSnapshot()).toMatchObject({
      status: "connected",
      microphoneEnabled: true,
      resourceType: "voice_channel",
      resourceId: "channel-hush",
    });
    expect(adapter.getSnapshot().participants).toHaveLength(3);
    await adapter.setMicrophone(false);
    expect(adapter.getSnapshot().participants[0]?.microphone).toBe("muted");
    await adapter.setMicrophone(true);
    await adapter.setDeafened(true);
    expect(adapter.getSnapshot()).toMatchObject({ deafened: true, microphoneEnabled: false });
    await adapter.setDeafened(false);
    await adapter.setCamera(true);
    expect(adapter.getSnapshot().participants[0]?.camera).toBe("on");
    await adapter.setCamera(false);
    await adapter.selectDevice("audioinput", "mic-2");
    await adapter.selectDevice("audiooutput", "speaker-2");
    await adapter.selectDevice("videoinput", "camera-2");
    expect(adapter.getSnapshot().selectedDevices).toEqual({
      microphoneId: "mic-2",
      speakerId: "speaker-2",
      cameraId: "camera-2",
    });
    await adapter.startScreenShare({
      sourceId: "screen:1",
      sourceName: "Synthetic bars",
      systemAudioRequested: true,
      systemAudioAvailable: false,
      quality: "detail",
      frameRate: 15,
    });
    expect(adapter.getSnapshot().screenShare).toMatchObject({
      status: "active",
      systemAudioRequested: true,
      systemAudioActive: false,
    });
    await adapter.stopScreenShare();
    expect(adapter.getSnapshot().screenShare.status).toBe("idle");
    await adapter.leave();
    expect(adapter.getSnapshot()).toMatchObject({
      status: "idle",
      resourceType: null,
      resourceId: null,
    });
    await adapter.join("dm-niko", "direct_call");
    expect(adapter.getSnapshot()).toMatchObject({
      resourceType: "direct_call",
      resourceId: "dm-niko",
    });
    expect(adapter.getSnapshot().participants).toHaveLength(2);
    await adapter.leave();
    expect(snapshots).toContain("joining");
    unsubscribe();
  });

  it("activates system audio only when both requested and available", async () => {
    const adapter = new DeterministicCallAdapter();
    await adapter.join("channel");
    await adapter.startScreenShare({
      sourceId: "screen:1",
      sourceName: "Screen",
      systemAudioRequested: true,
      systemAudioAvailable: true,
      quality: "motion",
      frameRate: 60,
    });
    expect(adapter.getSnapshot().screenShare.systemAudioActive).toBe(true);
  });
});
