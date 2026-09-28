import { describe, expect, it, vi } from "vitest";

import type { OrbitChatPlatformApi } from "../../src/shared/ipc";
import { ApiClient } from "../../src/renderer/services/api/ApiClient";
import { localDayRange, timeZoneLabel } from "../../src/renderer/features/search/search-dates";

const author = {
  id: "00000000-0000-4000-8000-000000000002",
  username: "bob",
  display_name: "Bob",
  avatar_storage_id: null,
  created_at: "2026-07-13T10:00:00Z",
};
const platform = {
  getAppInfo: async () => ({
    name: "OrbitChat",
    version: "0.1.0",
    platform: "win32",
    testMode: true,
  }),
} as unknown as OrbitChatPlatformApi;

function client(handler: (url: URL, init?: RequestInit) => Response) {
  const fetchImplementation = vi.fn(async (input: URL | RequestInfo, init?: RequestInit) =>
    handler(
      input instanceof URL ? input : new URL(typeof input === "string" ? input : input.url),
      init,
    ),
  ) as unknown as typeof fetch;
  return new ApiClient({ baseUrl: "http://api.test/api/v1/", platform, fetchImplementation });
}

describe("message search API mapping", () => {
  it("sends only the chosen filters and maps channel and conversation results", async () => {
    const urls: URL[] = [];
    const api = client((url) => {
      urls.push(url);
      return new Response(
        JSON.stringify({
          items: [
            {
              message_id: "m1",
              channel_id: "c1",
              direct_conversation_id: null,
              server_id: "s1",
              server_name: "Orbit Base",
              scope_name: "general",
              author_id: author.id,
              author,
              created_at: "2026-03-29T10:00:00Z",
              edited_at: null,
              excerpt: "needle",
              attachment_count: 2,
              attachment_summaries: [
                { filename: "report.pdf", kind: "file" },
                { filename: "photo.png", kind: "image" },
              ],
            },
            {
              message_id: "m2",
              channel_id: null,
              direct_conversation_id: "d1",
              server_id: null,
              server_name: null,
              scope_name: "Bob",
              author_id: "gone",
              author: null,
              created_at: "2026-03-28T10:00:00Z",
              edited_at: null,
              excerpt: "Attachment",
              attachment_count: 0,
            },
          ],
          next_cursor: "next",
        }),
        { status: 200, headers: { "Content-Type": "application/json" } },
      );
    });
    const page = await api.searchMessages({
      query: "  needle ",
      authorId: author.id,
      scope: { kind: "channel", id: "c1" },
      hasAttachments: true,
      after: "2026-03-01T00:00:00.000Z",
      before: "2026-04-01T00:00:00.000Z",
      cursor: "prev",
    });
    const params = Object.fromEntries(urls[0]!.searchParams);
    expect(urls[0]!.pathname).toBe("/api/v1/messages/search");
    expect(params).toEqual({
      limit: "25",
      q: "needle",
      author_id: author.id,
      channel_id: "c1",
      has_attachments: "true",
      after: "2026-03-01T00:00:00.000Z",
      before: "2026-04-01T00:00:00.000Z",
      cursor: "prev",
    });
    expect(page.nextCursor).toBe("next");
    expect(page.items[0]).toMatchObject({
      messageId: "m1",
      scope: { kind: "channel", id: "c1" },
      serverId: "s1",
      serverName: "Orbit Base",
      author: { username: "bob", displayName: "Bob" },
      attachmentCount: 2,
      attachmentSummaries: [
        { filename: "report.pdf", kind: "file" },
        { filename: "photo.png", kind: "image" },
      ],
    });
    expect(page.items[1]).toMatchObject({
      scope: { kind: "conversation", id: "d1" },
      author: null,
      authorId: "gone",
    });
    expect(api.realtimeTargetKind("c1")).toBe("channel");

    await api.searchMessages({ scope: { kind: "conversation", id: "d1" } });
    expect(Object.fromEntries(urls[1]!.searchParams)).toEqual({
      limit: "25",
      conversation_id: "d1",
    });
  });

  it("uses safe defaults when optional result metadata is absent", async () => {
    let requestUrl: URL | undefined;
    const api = client((url) => {
      requestUrl = url;
      return new Response(
        JSON.stringify({
          items: [
            {
              message_id: "orphan",
              channel_id: null,
              direct_conversation_id: null,
              server_id: null,
              server_name: null,
              scope_name: "Unavailable conversation",
              author_id: null,
              author: null,
              created_at: "2026-03-28T10:00:00Z",
              edited_at: null,
              excerpt: "Attachment",
              attachment_summaries: [],
            },
          ],
          next_cursor: null,
        }),
        { status: 200, headers: { "Content-Type": "application/json" } },
      );
    });

    const page = await api.searchMessages({});

    expect(Object.fromEntries(requestUrl!.searchParams)).toEqual({ limit: "25" });
    expect(page).toEqual({
      items: [
        {
          messageId: "orphan",
          scope: { kind: "conversation", id: "" },
          scopeName: "Unavailable conversation",
          authorId: null,
          author: null,
          createdAt: "2026-03-28T10:00:00Z",
          excerpt: "Attachment",
          attachmentCount: 0,
        },
      ],
    });
  });
});

describe("pinned message API mapping", () => {
  it("maps channel and conversation pages and sends pin mutations to the message route", async () => {
    const calls: { path: string; search: string; method: string }[] = [];
    let listCount = 0;
    const api = client((url, init) => {
      calls.push({ path: url.pathname, search: url.search, method: init?.method ?? "GET" });
      if (url.pathname.endsWith("/pins")) {
        const page =
          listCount++ === 0
            ? {
                items: [
                  {
                    message_id: "pinned-channel",
                    scope_kind: "channel",
                    scope_id: "c1",
                    scope_name: "general",
                    server_id: "s1",
                    server_name: "Orbit Base",
                    author_id: author.id,
                    author,
                    created_at: "2026-03-29T10:00:00Z",
                    content: "Pinned context",
                    deleted_at: null,
                    pinned_at: "2026-03-30T10:00:00Z",
                  },
                  {
                    message_id: "deleted-channel-pin",
                    scope_kind: "channel",
                    scope_id: "c1",
                    scope_name: "general",
                    server_id: null,
                    server_name: null,
                    author_id: null,
                    author: null,
                    created_at: "2026-03-28T10:00:00Z",
                    content: null,
                    deleted_at: "2026-03-31T10:00:00Z",
                    pinned_at: "2026-03-30T09:00:00Z",
                  },
                ],
                next_cursor: "next",
              }
            : {
                items: [
                  {
                    message_id: "pinned-conversation",
                    scope_kind: "conversation",
                    scope_id: "d1",
                    scope_name: "Bob",
                    server_id: null,
                    server_name: null,
                    author_id: null,
                    author: null,
                    created_at: "2026-03-27T10:00:00Z",
                    content: "Older context",
                    deleted_at: null,
                    pinned_at: "2026-03-30T08:00:00Z",
                  },
                ],
                next_cursor: null,
              };
        return new Response(JSON.stringify(page), {
          status: 200,
          headers: { "Content-Type": "application/json" },
        });
      }
      return new Response(JSON.stringify({ message_id: "message/one", is_pinned: true }), {
        status: 200,
        headers: { "Content-Type": "application/json" },
      });
    });

    const channelPage = await api.listPinnedMessages({ kind: "channel", id: "c1" });
    const conversationPage = await api.listPinnedMessages(
      { kind: "conversation", id: "d1" },
      "previous",
    );
    await api.pinMessage("message/one");
    await api.unpinMessage("message/one");

    expect(channelPage).toMatchObject({
      nextCursor: "next",
      items: [
        {
          messageId: "pinned-channel",
          scope: { kind: "channel", id: "c1" },
          serverId: "s1",
          serverName: "Orbit Base",
          author: { username: "bob", displayName: "Bob" },
          content: "Pinned context",
          deletedAt: null,
        },
        {
          messageId: "deleted-channel-pin",
          authorId: null,
          author: null,
          content: null,
          deletedAt: "2026-03-31T10:00:00Z",
        },
      ],
    });
    expect(conversationPage).toEqual({
      items: [
        {
          messageId: "pinned-conversation",
          scope: { kind: "conversation", id: "d1" },
          scopeName: "Bob",
          authorId: null,
          author: null,
          createdAt: "2026-03-27T10:00:00Z",
          content: "Older context",
          deletedAt: null,
          pinnedAt: "2026-03-30T08:00:00Z",
        },
      ],
    });
    expect(calls).toEqual([
      { path: "/api/v1/channels/c1/pins", search: "?limit=50", method: "GET" },
      {
        path: "/api/v1/direct-conversations/d1/pins",
        search: "?limit=50&cursor=previous",
        method: "GET",
      },
      { path: "/api/v1/messages/message%2Fone/pin", search: "", method: "PUT" },
      { path: "/api/v1/messages/message%2Fone/pin", search: "", method: "DELETE" },
    ]);
  });
});

describe("search date range", () => {
  it("converts inclusive local days into an explicit UTC half-open range", () => {
    const range = localDayRange("2026-03-28", "2026-03-29");
    expect(range.after).toBe(new Date(2026, 2, 28).toISOString());
    expect(range.before).toBe(new Date(2026, 2, 30).toISOString());
    expect(range.after).toMatch(/Z$/u);
    expect(range.before).toMatch(/Z$/u);
    expect(localDayRange("2026-03-29", "")).toEqual({
      after: new Date(2026, 2, 29).toISOString(),
    });
    expect(localDayRange("", "2026-03-29")).toEqual({
      before: new Date(2026, 2, 30).toISOString(),
    });
    expect(localDayRange("bad", "03/29/2026")).toEqual({});
  });
  it("labels the local zone with its current UTC offset", () => {
    expect(timeZoneLabel(new Date("2026-01-15T12:00:00Z"))).toMatch(/^.+ \(UTC[+−]\d{2}:\d{2}\)$/u);
  });
});
