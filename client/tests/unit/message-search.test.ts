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

function client(handler: (url: URL) => Response) {
  const fetchImplementation = vi.fn(async (input: URL | RequestInfo) =>
    handler(input instanceof URL ? input : new URL(typeof input === "string" ? input : input.url)),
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
