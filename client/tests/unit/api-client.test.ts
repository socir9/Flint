import { webcrypto } from "node:crypto";

import { afterEach, describe, expect, it, vi } from "vitest";

import type { OrbitChatPlatformApi } from "../../src/shared/ipc";
import type { UpdateState } from "../../src/shared/update";
import type { RealtimeEnvelope } from "../../src/renderer/generated/realtime";
import { ApiClient } from "../../src/renderer/services/api/ApiClient";
import { resolveServiceMode } from "../../src/renderer/services/service-mode";

const user = {
  id: "00000000-0000-4000-8000-000000000001",
  username: "alice",
  display_name: "Alice",
  avatar_storage_id: null,
  created_at: "2026-07-13T10:00:00Z",
};
const bob = {
  id: "00000000-0000-4000-8000-000000000002",
  username: "bob",
  display_name: "Bob",
  avatar_storage_id: null,
  created_at: "2026-07-13T10:00:00Z",
};
const profile = {
  ...user,
  bio: "Orbiting",
  banner_storage_id: null,
  accent_color: null,
  presence_preference: "everyone",
  status_text: "Available",
};
const auth = {
  access_token: "access-token",
  token_type: "Bearer",
  expires_in: 900,
  session: {
    id: "00000000-0000-4000-8000-000000000010",
    device_name: "OrbitChat Desktop",
    created_at: "2026-07-13T10:00:00Z",
    last_used_at: "2026-07-13T10:00:00Z",
    expires_at: "2026-08-13T10:00:00Z",
    current: true,
  },
};
const conversation = {
  id: "00000000-0000-4000-8000-000000000020",
  participants: [user, bob],
  created_at: "2026-07-13T10:00:00Z",
  last_activity_at: "2026-07-13T10:00:00Z",
};
const server = {
  id: "00000000-0000-4000-8000-000000000030",
  owner_id: user.id,
  name: "Orbit Base",
  description: null,
  icon_storage_id: null,
  created_at: "2026-07-13T10:00:00Z",
  updated_at: "2026-07-13T10:00:00Z",
};
const channel = {
  id: "00000000-0000-4000-8000-000000000040",
  server_id: server.id,
  type: "text",
  name: "general",
  topic: null,
  category_id: null,
  position: 0,
  is_private: false,
  media_settings: {},
  created_at: "2026-07-13T10:00:00Z",
  updated_at: "2026-07-13T10:00:00Z",
};

const unavailableUpdateState: UpdateState = {
  status: "failed",
  currentVersion: "0.1.0",
  distribution: "development",
  lastCheckedAt: null,
  errorCode: "source-unavailable",
  message: "Updates are unavailable in this test.",
  retryable: false,
};

const platform: OrbitChatPlatformApi = {
  getAppInfo: async () => ({
    name: "OrbitChat",
    version: "0.1.0",
    platform: "win32",
    testMode: true,
  }),
  getSessionStatus: async () => ({ hasPersistentSession: false, protectedStorageAvailable: true }),
  clearSession: async () => undefined,
  getDesktopPreferences: async () => ({ closeToTray: false, trayAvailable: false }),
  setCloseToTray: async () => ({ closeToTray: false, trayAvailable: false }),
  setDesktopState: async () => undefined,
  onDesktopAction: () => () => undefined,
  pickFiles: async () => [],
  readFileChunk: async () => new Uint8Array(),
  saveFile: async () => ({ status: "saved" }),
  showNotification: async () => false,
  listScreenSources: async () => [],
  selectScreenSource: async () => false,
  openExternal: async () => false,
  getUpdateState: async () => unavailableUpdateState,
  checkForUpdates: async () => unavailableUpdateState,
  downloadUpdate: async () => unavailableUpdateState,
  applyUpdate: async () => unavailableUpdateState,
  cancelUpdate: async () => undefined,
  onUpdateState: () => () => undefined,
};

function json(value: unknown, status = 200): Response {
  return new Response(status === 204 ? null : JSON.stringify(value), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

type Handler = (url: URL, method: string, init: RequestInit) => Response | Promise<Response>;

function api(handler: Handler): ApiClient {
  const implementation = vi.fn(async (input: URL | RequestInfo, init: RequestInit = {}) => {
    const url =
      input instanceof URL ? input : new URL(typeof input === "string" ? input : input.url);
    return handler(url, init.method ?? "GET", init);
  }) as unknown as typeof fetch;
  return new ApiClient({
    baseUrl: "http://api.test/api/v1/",
    platform,
    fetchImplementation: implementation,
  });
}

function authenticationRoutes(url: URL, method: string): Response | undefined {
  if (
    method === "POST" &&
    ["/api/v1/auth/login", "/api/v1/auth/register", "/api/v1/auth/refresh"].includes(url.pathname)
  )
    return json(auth);
  if (method === "GET" && url.pathname === "/api/v1/users/me") return json(profile);
  return undefined;
}

async function login(client: ApiClient) {
  return client.login({ identifier: "alice", password: "correct horse battery staple" });
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("realtime authentication lifetime", () => {
  it("refreshes an expired token once for concurrent reconnect attempts", async () => {
    let now = 1_000_000;
    vi.spyOn(Date, "now").mockImplementation(() => now);
    let refreshes = 0;
    const client = api((url, method) => {
      if (url.pathname === "/api/v1/auth/refresh") {
        refreshes += 1;
        return json({ ...auth, access_token: "fresh-token" });
      }
      return authenticationRoutes(url, method) ?? json({});
    });
    await login(client);
    now += 900_001;
    expect(await Promise.all([client.realtimeToken(), client.realtimeToken()])).toEqual([
      "fresh-token",
      "fresh-token",
    ]);
    expect(refreshes).toBe(1);
  });

  it("cannot restore a token from a refresh overtaken by logout", async () => {
    let now = 1_000_000;
    vi.spyOn(Date, "now").mockImplementation(() => now);
    let resolveRefresh!: (response: Response) => void;
    const refreshStarted = vi.fn();
    const client = api((url, method) => {
      if (url.pathname === "/api/v1/auth/refresh") {
        refreshStarted();
        return new Promise<Response>((resolve) => {
          resolveRefresh = resolve;
        });
      }
      if (url.pathname === "/api/v1/auth/logout") return json(null, 204);
      return authenticationRoutes(url, method) ?? json({});
    });
    await login(client);
    now += 900_001;
    const pending = client.realtimeToken();
    const rejected = expect(pending).rejects.toMatchObject({ name: "AbortError" });
    await vi.waitFor(() => expect(refreshStarted).toHaveBeenCalledOnce());
    await client.logout();
    resolveRefresh(json({ ...auth, access_token: "stale-token" }));
    await rejected;
    await login(client);
    expect(await client.realtimeToken()).toBe("access-token");
  });
});

describe("backend registration validation", () => {
  it("preserves safe 422 field locations and reasons", async () => {
    const client = api(() =>
      json(
        {
          error: {
            code: "validation_failed",
            message: "Request validation failed",
            details: [
              {
                location: ["body", "password"],
                message: "String should have at least 12 characters",
              },
              { location: ["body", "display_name"], message: "Value error, value cannot be blank" },
              null,
              { location: "bad", message: 1 },
            ],
          },
        },
        422,
      ),
    );
    await expect(
      client.register({ username: "alice", displayName: "Alice", password: "short" }),
    ).rejects.toMatchObject({
      status: 422,
      fieldErrors: {
        password: "String should have at least 12 characters",
        displayName: "Value error, value cannot be blank",
      },
      message:
        "Password: String should have at least 12 characters Display name: Value error, value cannot be blank",
    });
  });
  it("retains a useful fallback for malformed error bodies", async () => {
    const client = api(() => json({ error: { details: "bad" } }, 422));
    await expect(
      client.register({ username: "alice", displayName: "Alice", password: "abcdefghijkl" }),
    ).rejects.toThrow("OrbitChat API request failed (422)");
  });
});
describe("slowmode errors", () => {
  it("preserves server-relative retry details for the message composer", async () => {
    const details = {
      retry_at: "2026-07-13T10:00:30Z",
      server_time: "2026-07-13T10:00:00Z",
      retry_after_seconds: 30,
    };
    const client = api(() =>
      json(
        {
          error: {
            code: "channel_slowmode",
            message: "Wait before sending another message",
            details,
          },
        },
        429,
      ),
    );
    await expect(
      client.sendMessage({ scopeId: channel.id, content: "Hello", clientNonce: "slow-retry" }),
    ).rejects.toMatchObject({ status: 429, code: "channel_slowmode", details });
  });
});
describe("server management API", () => {
  it("uses canonical request types and endpoints for channels and invitations", async () => {
    const requests: Array<{ path: string; method: string; body: unknown }> = [];
    const invite = {
      id: "invite-id",
      code: "invite-code",
      server,
      creator_id: user.id,
      expires_at: null,
    };
    const client = api((url, method, init) => {
      requests.push({
        path: url.pathname,
        method,
        body: typeof init.body === "string" ? (JSON.parse(init.body) as unknown) : null,
      });
      if (url.pathname.endsWith("/channels")) return json({ ...channel, type: "voice" }, 201);
      if (method === "DELETE") return json(null, 204);
      return json(method === "GET" ? { items: [invite] } : invite);
    });
    expect((await client.createChannel(server.id, { kind: "voice", name: "voice" })).kind).toBe(
      "voice",
    );
    expect(client.realtimeTargetKind(channel.id)).toBe("channel");
    expect((await client.createInvitation(server.id, { expires_in_seconds: 3600 })).code).toBe(
      "invite-code",
    );
    expect(await client.listInvitations(server.id)).toHaveLength(1);
    await client.revokeInvitation("invite-id");
    expect(requests.map((item) => [item.method, item.body])).toEqual([
      ["POST", { type: "voice", name: "voice" }],
      ["POST", { expires_in_seconds: 3600 }],
      ["GET", null],
      ["DELETE", null],
    ]);
  });

  it("maps category channels and sends category plus position in one PATCH", async () => {
    const category = { ...channel, id: "category-id", type: "category", name: "Voice" };
    const child = {
      ...channel,
      id: "voice-id",
      type: "voice",
      name: "briefing",
      category_id: category.id,
      position: 1,
    };
    const requests: Array<{ path: string; method: string; body: unknown }> = [];
    const client = api((url, method, init) => {
      requests.push({
        path: url.pathname,
        method,
        body: typeof init.body === "string" ? (JSON.parse(init.body) as unknown) : null,
      });
      if (url.pathname.endsWith("/channels") && method === "POST")
        return json({ ...category, position: 0 }, 201);
      if (url.pathname.endsWith("/channels") && method === "GET")
        return json({ items: [category, child] });
      if (method === "PATCH") return json({ ...child, category_id: null, position: 0 });
      if (method === "DELETE") return json(null, 204);
      return json({});
    });

    const created = await client.createChannel(server.id, {
      name: "Voice",
      kind: "category",
      position: 0,
    });
    expect(created).toMatchObject({ kind: "category", categoryId: null, position: 0 });
    const channels = await client.listChannels(server.id);
    expect(channels.map((item) => [item.kind, item.categoryId, item.position])).toEqual([
      ["category", null, 0],
      ["voice", "category-id", 1],
    ]);

    await client.updateChannel("voice-id", { categoryId: null, position: 0 });
    await client.deleteChannel("category-id");
    expect(requests.find((request) => request.method === "PATCH")).toMatchObject({
      path: "/api/v1/channels/voice-id",
      body: { category_id: null, position: 0 },
    });
    expect(requests.find((request) => request.method === "DELETE")).toMatchObject({
      path: "/api/v1/channels/category-id",
      body: null,
    });
  });

  it("maps role responses and sends an exact permission bitmask to the role endpoint", async () => {
    const role = {
      id: "role-id",
      server_id: server.id,
      name: "Operator",
      position: 2,
      permissions: 34,
      managed: false,
      created_at: "2026-07-13T10:00:00Z",
      updated_at: "2026-07-13T10:00:00Z",
    };
    const requests: Array<{ path: string; method: string; body: unknown }> = [];
    const client = api((url, method, init) => {
      requests.push({
        path: url.pathname,
        method,
        body: typeof init.body === "string" ? (JSON.parse(init.body) as unknown) : null,
      });
      return json(method === "GET" ? { items: [role] } : role);
    });
    expect(await client.listRoles(server.id)).toEqual([
      {
        id: role.id,
        serverId: server.id,
        name: "Operator",
        position: 2,
        permissions: 34,
        managed: false,
      },
    ]);
    expect(await client.updateRole(role.id, { permissions: 34 })).toMatchObject({
      id: role.id,
      permissions: 34,
    });
    expect(requests).toEqual([
      { path: `/api/v1/servers/${server.id}/roles`, method: "GET", body: null },
      { path: `/api/v1/roles/${role.id}`, method: "PATCH", body: { permissions: 34 } },
    ]);
  });

  it("surfaces permission denial from the backend for manually attempted mutations", async () => {
    const client = api(() =>
      json(
        {
          error: {
            code: "permission_denied",
            message: "You do not have permission for this action",
          },
        },
        403,
      ),
    );
    await expect(
      client.createChannel(server.id, { kind: "text", name: "hidden" }),
    ).rejects.toMatchObject({ status: 403 });
    await expect(client.listRoles(server.id)).rejects.toMatchObject({ status: 403 });
    await expect(client.updateRole("foreign-role", { permissions: 32 })).rejects.toMatchObject({
      status: 403,
    });
    await expect(
      client.createInvitation(server.id, { expires_in_seconds: 86400 }),
    ).rejects.toMatchObject({ status: 403 });
    await expect(client.revokeInvitation("unrelated")).rejects.toMatchObject({ status: 403 });
  });
});

describe("production service selection", () => {
  it("defaults release builds to real services and confines mocks to tests", () => {
    expect(resolveServiceMode({ MODE: "production", PROD: true })).toBe("real");
    expect(resolveServiceMode({ MODE: "production", PROD: true, VITE_SERVICE_MODE: "" })).toBe(
      "real",
    );
    expect(resolveServiceMode({ MODE: "production", PROD: true, VITE_SERVICE_MODE: "real" })).toBe(
      "real",
    );
    expect(resolveServiceMode({ MODE: "test", PROD: true, VITE_SERVICE_MODE: "mock" })).toBe(
      "mock",
    );
    expect(
      resolveServiceMode({ MODE: "development", PROD: false, VITE_SERVICE_MODE: "mock" }),
    ).toBe("mock");
    expect(() =>
      resolveServiceMode({ MODE: "production", PROD: true, VITE_SERVICE_MODE: "mock" }),
    ).toThrow("forbidden");
    expect(() => resolveServiceMode({ VITE_SERVICE_MODE: "surprise" })).toThrow("Unsupported");
  });
});

describe("real API client", () => {
  it("validates endpoints and handles unauthenticated, retry, and non-JSON failures", async () => {
    expect(
      new ApiClient({
        baseUrl: "https://api.test/api/v1",
        platform,
      }).realtimeUrl(),
    ).toBe("wss://api.test/api/v1/realtime");
    expect(
      () =>
        new ApiClient({
          baseUrl: "file:///api/v1/",
          platform,
        }),
    ).toThrow("HTTP or HTTPS");

    const unauthenticated = api(() => json({}, 401));
    await expect(unauthenticated.restoreSession()).resolves.toBeNull();

    let profileAttempts = 0;
    const retrying = api((url, method) => {
      const common = authenticationRoutes(url, method);
      if (common) return common;
      if (url.pathname === `/api/v1/users/${bob.id}` && profileAttempts++ === 0)
        return json({}, 401);
      if (url.pathname === `/api/v1/users/${bob.id}`) return json(bob);
      return new Response("unavailable", { status: 503 });
    });
    await login(retrying);
    expect((await retrying.getProfile(bob.id)).id).toBe(bob.id);
    await expect(retrying.getProfile("unavailable")).rejects.toMatchObject({
      status: 503,
      code: "request_failed",
      message: "OrbitChat API request failed (503).",
    });
  });

  it("authenticates, refreshes, updates profiles, searches, and reports safe API errors", async () => {
    const client = api((url, method) => {
      const common = authenticationRoutes(url, method);
      if (common) return common;
      if (method === "PATCH" && url.pathname === "/api/v1/users/me")
        return json({ ...profile, display_name: "Alice Updated" });
      if (url.pathname === "/api/v1/users/search") return json({ items: [bob], next_cursor: null });
      if (url.pathname === `/api/v1/users/${bob.id}`) return json(bob);
      if (method === "POST" && url.pathname === "/api/v1/auth/logout") return json(null, 204);
      return json(
        { error: { code: "invalid_request", message: "Safe failure", request_id: "r1" } },
        422,
      );
    });

    expect((await login(client)).user.username).toBe("alice");
    expect(await client.realtimeToken()).toBe("access-token");
    expect(client.realtimeUrl()).toBe("ws://api.test/api/v1/realtime");
    expect(
      (await client.updateProfile({ displayName: "Alice Updated", bio: "Hi" })).displayName,
    ).toBe("Alice Updated");
    expect(await client.searchUsers("bo")).toEqual([expect.objectContaining({ username: "bob" })]);
    expect((await client.getProfile(bob.id)).username).toBe("bob");
    await expect(client.updateAvatar("upload")).resolves.toMatchObject({ id: user.id });
    await client.logout();
    expect((await client.restoreSession())?.user.id).toBe(user.id);
    await expect(client.getProfile("missing")).rejects.toMatchObject({
      status: 422,
      code: "invalid_request",
    });
  });

  it("maps relationship, conversation, server, channel, and member workflows", async () => {
    const friendRequest = {
      id: "00000000-0000-4000-8000-000000000050",
      sender: bob,
      recipient: user,
      direction: "incoming",
      state: "pending",
      created_at: "2026-07-13T10:00:00Z",
      responded_at: null,
    };
    const member = {
      id: "00000000-0000-4000-8000-000000000060",
      server_id: server.id,
      user: bob,
      nickname: null,
      joined_at: "2026-07-13T10:00:00Z",
      state: "active",
      role_ids: [],
    };
    const client = api((url, method) => {
      const common = authenticationRoutes(url, method);
      if (common) return common;
      if (url.pathname === "/api/v1/friends")
        return json({ items: [{ user: bob, created_at: friendRequest.created_at }] });
      if (url.pathname === "/api/v1/friends/requests")
        return json(
          method === "GET" ? { items: [friendRequest] } : friendRequest,
          method === "POST" ? 201 : 200,
        );
      if (url.pathname.endsWith("/accept") || url.pathname.endsWith("/reject"))
        return json(friendRequest);
      if (url.pathname.startsWith("/api/v1/friends/") && method === "DELETE")
        return json(null, 204);
      if (url.pathname === "/api/v1/direct-conversations")
        return json(
          method === "GET" ? { items: [conversation] } : conversation,
          method === "POST" ? 201 : 200,
        );
      if (url.pathname.endsWith("/read-state")) return json({});
      if (url.pathname === "/api/v1/servers")
        return json(method === "GET" ? { items: [server] } : server);
      if (url.pathname === `/api/v1/servers/${server.id}/channels`)
        return json({ items: [channel] });
      if (url.pathname === `/api/v1/servers/${server.id}/members`) return json({ items: [member] });
      if (url.pathname.endsWith("/capabilities"))
        return json({ create_invites: true, manage_channels: true, manage_invites: true });
      if (url.pathname.endsWith("/join")) return json({ server, member });
      return json(null, 204);
    });
    await login(client);
    expect(await client.listFriends()).toEqual([expect.objectContaining({ username: "bob" })]);
    expect(await client.listRequests()).toEqual([
      expect.objectContaining({ direction: "incoming" }),
    ]);
    expect((await client.sendRequest(bob.id)).user.id).toBe(bob.id);
    expect((await client.acceptRequest(friendRequest.id)).id).toBe(bob.id);
    await client.declineRequest(friendRequest.id);
    await expect(client.cancelRequest(friendRequest.id)).rejects.toThrow("not supported");
    await client.removeFriend(bob.id);
    expect((await client.listConversations())[0]?.participant.id).toBe(bob.id);
    expect((await client.openOrCreate(bob.id)).id).toBe(conversation.id);
    await client.markRead(conversation.id, "00000000-0000-4000-8000-000000000070");
    expect(await client.listServers()).toEqual([
      expect.objectContaining({ channels: [expect.objectContaining({ name: "general" })] }),
    ]);
    expect((await client.createServer("Orbit Base")).members[0]?.id).toBe(bob.id);
    expect((await client.joinInvitation("invite")).id).toBe(server.id);
    expect(client.realtimeTargetKind(channel.id)).toBe("channel");
  });

  it("maps message history, idempotent sends, edits, deletion, and reaction toggles", async () => {
    let reacted = false;
    const message = () => ({
      id: "00000000-0000-4000-8000-000000000070",
      author_id: bob.id,
      direct_conversation_id: conversation.id,
      channel_id: null,
      content: "Hello",
      reply_to_id: null,
      created_at: "2026-07-13T10:00:00Z",
      edited_at: null,
      deleted_at: null,
      idempotency_key: "nonce",
      client_nonce: "nonce",
      reactions: reacted
        ? [
            { user_id: bob.id, emoji: "✨", created_at: "2026-07-13T10:00:00Z" },
            { user_id: user.id, emoji: "✨", created_at: "2026-07-13T10:00:00Z" },
          ]
        : [],
      attachments: [
        {
          id: "00000000-0000-4000-8000-000000000071",
          upload_id: "00000000-0000-4000-8000-000000000071",
          filename: "voice.webm",
          content_type: "audio/webm",
          size: 10,
          checksum_sha256: "a".repeat(64),
          position: 0,
          image_width: null,
          image_height: null,
          voice: { codec: "opus", duration_ms: 250, mime_type: "audio/webm", waveform: [1, 2] },
        },
        {
          id: "00000000-0000-4000-8000-000000000072",
          upload_id: "00000000-0000-4000-8000-000000000072",
          filename: "image.png",
          content_type: "image/png",
          size: 11,
          checksum_sha256: "b".repeat(64),
          position: 1,
          image_width: 1,
          image_height: 1,
          voice: null,
        },
        {
          id: "00000000-0000-4000-8000-000000000073",
          upload_id: "00000000-0000-4000-8000-000000000073",
          filename: "audio.ogg",
          content_type: "audio/ogg",
          size: 12,
          checksum_sha256: "c".repeat(64),
          position: 2,
          image_width: null,
          image_height: null,
          voice: null,
        },
        {
          id: "00000000-0000-4000-8000-000000000074",
          upload_id: "00000000-0000-4000-8000-000000000074",
          filename: "notes.txt",
          content_type: "text/plain",
          size: 13,
          checksum_sha256: "d".repeat(64),
          position: 3,
          image_width: null,
          image_height: null,
          voice: null,
        },
      ],
    });
    const client = api((url, method) => {
      const common = authenticationRoutes(url, method);
      if (common) return common;
      if (url.pathname === "/api/v1/direct-conversations") return json({ items: [conversation] });
      if (url.pathname === `/api/v1/direct-conversations/${conversation.id}/messages`)
        return json(method === "GET" ? { items: [message()], next_cursor: "next" } : message());
      if (url.pathname === `/api/v1/messages/${message().id}/reactions` && method === "POST") {
        reacted = true;
        return json({});
      }
      if (url.pathname.endsWith("/reactions/%E2%9C%A8") && method === "DELETE") {
        reacted = false;
        return json(null, 204);
      }
      if (url.pathname === `/api/v1/messages/${message().id}`) return json(message());
      return json({});
    });
    await login(client);
    await client.listConversations();
    const normalized = client.normalizeRealtimeEvent({
      version: 1,
      event_id: "00000000-0000-4000-8000-000000000099",
      sequence: 1,
      type: "message.created",
      occurred_at: "2026-07-13T10:00:00Z",
      data: { message: message() },
    } satisfies RealtimeEnvelope);
    expect(normalized.data.message).toMatchObject({
      scopeId: conversation.id,
      author: { id: bob.id },
      delivery: "confirmed",
    });
    expect((await client.listMessages(conversation.id)).items[0]).toMatchObject({
      content: "Hello",
      delivery: "confirmed",
    });
    expect((await client.listMessages(conversation.id, "older")).nextCursor).toBe("next");
    expect(
      (
        await client.sendMessage({
          scopeId: conversation.id,
          content: "Hello",
          clientNonce: "nonce",
        })
      ).id,
    ).toBe(message().id);
    await client.editMessage(message().id, "Edited");
    await client.deleteMessage(message().id);
    expect((await client.toggleReaction(message().id, "✨")).reactions[0]?.reactedByMe).toBe(true);
    expect((await client.toggleReaction(message().id, "✨")).reactions).toEqual([]);
  });

  it("uploads scoped bytes through storage, downloads content, and requests media grants", async () => {
    vi.stubGlobal("crypto", webcrypto);
    class FakeXmlHttpRequest {
      public status = 204;
      private readonly listeners = new Map<string, (event: ProgressEvent) => void>();
      public readonly upload = {
        addEventListener: (name: string, listener: (event: ProgressEvent) => void) =>
          this.listeners.set(`upload:${name}`, listener),
      };
      public addEventListener(name: string, listener: (event: ProgressEvent) => void) {
        this.listeners.set(name, listener);
      }
      public open() {}
      public send() {
        this.listeners.get("upload:progress")?.({
          lengthComputable: true,
          loaded: 4,
          total: 4,
        } as ProgressEvent);
        this.listeners.get("load")?.({} as ProgressEvent);
      }
      public abort() {
        this.listeners.get("abort")?.({} as ProgressEvent);
      }
    }
    vi.stubGlobal("XMLHttpRequest", FakeXmlHttpRequest);
    const prepared = {
      id: "00000000-0000-4000-8000-000000000080",
      state: "pending",
      purpose: "attachment",
      filename: "note.txt",
      claimed_content_type: "text/plain",
      detected_content_type: null,
      expected_size: 4,
      actual_size: null,
      checksum_sha256: null,
      created_at: "2026-07-13T10:00:00Z",
      expires_at: "2026-07-13T11:00:00Z",
      completed_at: null,
      image_width: null,
      image_height: null,
      voice: null,
      download_path: null,
      upload_method: "POST",
      upload_url: "http://storage.test/upload",
      upload_fields: { key: "object" },
    };
    const completed = {
      ...prepared,
      state: "ready",
      actual_size: 4,
      detected_content_type: "text/plain",
      checksum_sha256: "a".repeat(64),
      download_path: `/api/v1/uploads/${prepared.id}/content`,
    };
    const mediaRequests: Record<string, unknown>[] = [];
    const client = api((url, method, init) => {
      const common = authenticationRoutes(url, method);
      if (common) return common;
      if (url.pathname === "/api/v1/direct-conversations") return json({ items: [conversation] });
      if (url.pathname === "/api/v1/uploads/prepare") return json(prepared, 201);
      if (url.pathname.endsWith("/complete")) return json(completed);
      if (url.pathname.endsWith("/content")) return new Response(new Uint8Array([1, 2, 3]));
      if (url.pathname === "/api/v1/media/token") {
        if (typeof init.body !== "string") throw new Error("Expected a JSON media request body");
        mediaRequests.push(JSON.parse(init.body) as Record<string, unknown>);
        return json({
          server_url: "ws://livekit.test",
          participant_token: "media",
          room_name: "room",
          participant_identity: "alice",
          resource_type: "voice_channel",
          resource_id: channel.id,
          publish_sources: ["microphone"],
          expires_at: "2026-07-13T11:00:00Z",
        });
      }
      return json({ method });
    });
    await login(client);
    await client.listConversations();
    const progress: number[] = [];
    const attachment = await client.upload(
      {
        name: "note.txt",
        contentType: "text/plain",
        size: 4,
        purpose: "attachment",
        targetId: conversation.id,
        source: { kind: "blob", blob: new Blob(["test"]) },
      },
      (value) => progress.push(value),
      new AbortController().signal,
    );
    expect(attachment).toMatchObject({ filename: "note.txt", kind: "file" });
    expect(progress.at(-1)).toBe(1);
    expect(await client.download(prepared.id)).toEqual(new Uint8Array([1, 2, 3]));
    expect(await client.getMediaToken(channel.id)).toMatchObject({ token: "media", room: "room" });
    expect(await client.getMediaToken(conversation.id, "direct_call")).toMatchObject({
      token: "media",
      room: "room",
    });
    expect(mediaRequests).toEqual([
      {
        resource_type: "voice_channel",
        resource_id: channel.id,
        publish_sources: ["microphone", "camera", "screen_share", "screen_share_audio"],
      },
      {
        resource_type: "direct_call",
        resource_id: conversation.id,
        publish_sources: ["microphone", "camera", "screen_share", "screen_share_audio"],
      },
    ]);
    await expect(
      client.upload(
        { name: "x", contentType: "text/plain", size: 1, purpose: "attachment" },
        vi.fn(),
        new AbortController().signal,
      ),
    ).rejects.toThrow("active conversation");
  });
});

describe("read-state recovery", () => {
  it("loads authoritative unread counters each time conversations and channels are revalidated", async () => {
    let unread = 3;
    const client = api((url, method) => {
      const authenticated = authenticationRoutes(url, method);
      if (authenticated) return authenticated;
      if (url.pathname.endsWith("/read-state"))
        return json({ unread_count: unread, last_read_message_id: null });
      if (url.pathname.endsWith("/direct-conversations")) return json({ items: [conversation] });
      if (url.pathname.endsWith("/channels")) return json({ items: [channel] });
      return json({});
    });
    await login(client);
    expect((await client.listConversations())[0]?.unreadCount).toBe(3);
    expect((await client.listChannels(server.id))[0]?.unreadCount).toBe(3);
    unread = 0;
    expect((await client.listConversations())[0]?.unreadCount).toBe(0);
    expect((await client.listChannels(server.id))[0]?.unreadCount).toBe(0);
  });
});

describe("real avatar profile contract", () => {
  it("assigns the uploaded resource and refreshes the existing profile cache on realtime changes", async () => {
    const client = api((url, method, init) => {
      if (url.pathname === "/api/v1/users/me" && method === "PATCH") {
        expect(JSON.parse(typeof init.body === "string" ? init.body : "null")).toEqual({
          avatar_upload_id: "avatar-one",
        });
        return json({ ...profile, avatar_storage_id: "avatar-one" });
      }
      return json(user);
    });
    const updated = await client.updateAvatar("avatar-one");
    expect(updated.avatarStorageId).toBe("avatar-one");
    const event = client.normalizeRealtimeEvent({
      version: 1,
      event_id: "event",
      sequence: 1,
      occurred_at: user.created_at,
      type: "user.profile_updated",
      data: { user: { ...user, avatar_storage_id: "avatar-two" } },
    });
    expect(event.data.user).toMatchObject({ avatarStorageId: "avatar-two" });
    expect((await client.getProfile(user.id)).avatarStorageId).toBe("avatar-two");
    client.normalizeRealtimeEvent({
      ...event,
      data: { user: { ...user, avatar_storage_id: null } },
    });
    expect((await client.getProfile(user.id)).avatarStorageId).toBeUndefined();
  });
  it("preserves the current cache when an avatar assignment fails", async () => {
    const client = api((_url, method) =>
      method === "PATCH"
        ? json(
            {
              error: {
                code: "avatar_invalid",
                message: "Choose a completed avatar upload",
                request_id: "r",
              },
            },
            422,
          )
        : json({ ...user, avatar_storage_id: "existing" }),
    );
    await client.getProfile(user.id);
    await expect(client.updateAvatar("invalid")).rejects.toMatchObject({ code: "avatar_invalid" });
    expect((await client.getProfile(user.id)).avatarStorageId).toBe("existing");
  });
});

describe("authoritative message interactions", () => {
  it("normalizes reaction snapshots, deduplicates rows, and rejects stale reaction revisions", () => {
    const client = api(() => json({}));
    const response = {
      id: "message-live",
      author_id: bob.id,
      channel_id: channel.id,
      direct_conversation_id: null,
      content: "Hello",
      created_at: user.created_at,
      edited_at: null,
      deleted_at: null,
      attachments: [],
      client_nonce: null,
      idempotency_key: "message-live",
      reactions_revision: 2,
      reactions: [{ emoji: "👍", user_id: bob.id, created_at: user.created_at }],
      reply_to_id: "original",
      reply: {
        id: "original",
        author_id: bob.id,
        author_name: "Bob",
        excerpt: "<img>safe excerpt",
        unavailable: false,
      },
    };
    const event = {
      version: 1,
      event_id: crypto.randomUUID(),
      type: "reaction.added",
      sequence: 1,
      occurred_at: user.created_at,
      data: { message: response },
    } as RealtimeEnvelope;
    const first = client.normalizeRealtimeEvent(event).data.message as {
      reactions: unknown[];
      replyTo: { excerpt: string };
    };
    expect(first.reactions).toEqual([{ emoji: "👍", count: 1, reactedByMe: false }]);
    expect(first.replyTo.excerpt).toBe("<img>safe excerpt");
    const duplicate = client.normalizeRealtimeEvent({
      ...event,
      data: { message: { ...response, reactions: [...response.reactions, ...response.reactions] } },
    });
    expect((duplicate.data.message as { reactions: unknown[] }).reactions).toHaveLength(1);
    const late = client.normalizeRealtimeEvent({
      ...event,
      type: "reaction.removed",
      data: { message: { ...response, reactions_revision: 1, reactions: [] } },
    });
    expect((late.data.message as { reactions: unknown[] }).reactions).toHaveLength(1);
    const removed = client.normalizeRealtimeEvent({
      ...event,
      type: "reaction.removed",
      data: { message: { ...response, reactions_revision: 3, reactions: [] } },
    });
    expect((removed.data.message as { reactions: unknown[] }).reactions).toEqual([]);
  });
});

describe("server moderation requests", () => {
  it("loads audit and ban pages, updates slowmode, and unbans with a reason", async () => {
    const calls: Array<{ method: string; path: string; query: string; body: unknown }> = [];
    const ban = {
      id: "ban-id",
      server_id: server.id,
      user: { id: bob.id, username: "bob", display_name: "Bob" },
      moderator: { id: user.id, username: "alice", display_name: "Alice" },
      reason: "Spam",
      created_at: "2026-07-13T10:00:00Z",
    };
    const entry = {
      id: "audit-id",
      server_id: server.id,
      actor_id: user.id,
      actor_username: "alice",
      action: "member.banned",
      target_type: "server_member",
      target_id: bob.id,
      occurred_at: "2026-07-13T10:00:00Z",
      metadata_safe: { reason: "Spam" },
    };
    const client = api((url, method, init) => {
      calls.push({
        method,
        path: url.pathname,
        query: url.search,
        body: typeof init.body === "string" ? JSON.parse(init.body) : undefined,
      });
      if (url.pathname.endsWith("/audit-logs"))
        return json({ items: [entry], next_cursor: "next-audit" });
      if (url.pathname.endsWith("/bans")) return json({ items: [ban], next_cursor: "next-ban" });
      if (url.pathname.endsWith("/unban")) return json(null, 204);
      return json({ ...channel, slowmode_seconds: 30 });
    });

    expect(
      (await client.listAuditLogs(server.id, { action: "member.banned" }, "audit+cursor")).items,
    ).toEqual([entry]);
    expect((await client.listBans(server.id, "bob &", "ban+cursor")).items).toEqual([ban]);
    expect((await client.updateSlowmode(channel.id, 30, "  Incident  ")).slowmodeSeconds).toBe(30);
    await client.unbanMember(server.id, bob.id, "Appeal accepted");
    expect(calls).toEqual([
      {
        method: "GET",
        path: `/api/v1/servers/${server.id}/audit-logs`,
        query: "?limit=50&action=member.banned&cursor=audit%2Bcursor",
        body: undefined,
      },
      {
        method: "GET",
        path: `/api/v1/servers/${server.id}/bans`,
        query: "?limit=50&search=bob+%26&cursor=ban%2Bcursor",
        body: undefined,
      },
      {
        method: "PATCH",
        path: `/api/v1/channels/${channel.id}`,
        query: "",
        body: { slowmode_seconds: 30, reason: "  Incident  " },
      },
      {
        method: "POST",
        path: `/api/v1/servers/${server.id}/bans/${bob.id}/unban`,
        query: "",
        body: { reason: "Appeal accepted" },
      },
    ]);
  });

  it("sends only target identifiers and optional reasons, then reloads authoritative state", async () => {
    const calls: Array<{ method: string; path: string; body: unknown }> = [];
    const memberId = "00000000-0000-4000-8000-000000000061";
    const deleted = {
      id: "00000000-0000-4000-8000-000000000075",
      author_id: bob.id,
      direct_conversation_id: null,
      channel_id: channel.id,
      content: null,
      reply_to_id: null,
      created_at: "2026-07-13T10:00:00Z",
      edited_at: null,
      deleted_at: "2026-07-13T10:05:00Z",
      idempotency_key: "k",
      client_nonce: null,
      reactions: [],
      attachments: [],
    };
    const member = {
      id: memberId,
      server_id: server.id,
      user: bob,
      nickname: null,
      joined_at: "2026-07-13T10:00:00Z",
      state: "active",
      role_ids: [],
      timeout_until: "2099-01-01T00:00:00Z",
    };
    const client = api((url, method, init) => {
      const common = authenticationRoutes(url, method);
      if (common) return common;
      calls.push({
        method,
        path: url.pathname,
        body: typeof init.body === "string" ? JSON.parse(init.body) : undefined,
      });
      if (url.pathname === "/api/v1/servers") return json({ items: [server] });
      if (url.pathname.endsWith("/channels")) return json({ items: [] });
      if (url.pathname.endsWith("/members")) return json({ items: [member] });
      if (url.pathname.endsWith("/capabilities"))
        return json({
          create_invites: true,
          manage_channels: false,
          manage_invites: false,
          manage_messages: true,
          manage_messages_channel_ids: [],
          kick_members: true,
          ban_members: true,
          moderate_members: true,
          timeout_until: "2099-01-01T00:10:00Z",
          server_time: "2099-01-01T00:00:00Z",
        });
      if (url.pathname.endsWith("/timeout")) return json(member);
      if (url.pathname === `/api/v1/messages/${deleted.id}` && method === "GET")
        return json(deleted);
      return json(null, 204);
    });
    await login(client);
    const before = Date.now();
    const [loaded] = await client.listServers();
    expect(loaded).toMatchObject({
      ownerId: user.id,
      memberships: [{ memberId, userId: bob.id, timeoutUntil: "2099-01-01T00:00:00Z" }],
    });
    // The member timeout ends at the server's current time, so a refresh is due immediately
    // regardless of the local clock; the caller's own timeout would be ten minutes later.
    expect(loaded!.timeoutRefreshAt).toBeGreaterThanOrEqual(before);
    expect(loaded!.timeoutRefreshAt).toBeLessThanOrEqual(Date.now());
    calls.length = 0;
    await client.kickMember(server.id, memberId, "Spam");
    await client.banMember(server.id, memberId);
    await client.timeoutMember(server.id, memberId, 600, "Cool down");
    await client.removeMemberTimeout(server.id, memberId);
    const moderated = await client.moderatorDeleteMessage(deleted.id, "Doxxing");
    await client.deleteMessage(deleted.id);
    const base = `/api/v1/servers/${server.id}/members/${memberId}`;
    expect(calls).toEqual([
      { method: "POST", path: `${base}/kick`, body: { reason: "Spam" } },
      { method: "POST", path: `${base}/ban`, body: {} },
      {
        method: "PUT",
        path: `${base}/timeout`,
        body: { duration_seconds: 600, reason: "Cool down" },
      },
      { method: "DELETE", path: `${base}/timeout`, body: undefined },
      {
        method: "POST",
        path: `/api/v1/messages/${deleted.id}/moderator-delete`,
        body: { reason: "Doxxing" },
      },
      { method: "GET", path: `/api/v1/messages/${deleted.id}`, body: undefined },
      { method: "DELETE", path: `/api/v1/messages/${deleted.id}`, body: undefined },
      { method: "GET", path: `/api/v1/messages/${deleted.id}`, body: undefined },
    ]);
    expect(moderated).toMatchObject({ id: deleted.id, content: "", deletedAt: deleted.deleted_at });
    await client.moderatorDeleteMessage(deleted.id);
    expect(calls.at(-2)).toMatchObject({ body: {} });
  });
});
