import { afterEach, describe, expect, it, vi } from "vitest";

import {
  createNotificationMute,
  defaultNotificationPolicy,
  isDirectMention,
  resolveNotificationMode,
  totalUnread,
  unreadMentions,
  type NotificationMode,
} from "../../src/renderer/domain/notifications";
import { readNotificationPolicies, useNotifications } from "../../src/renderer/state/notifications";
import { createFixtureSnapshot, currentUser } from "../../src/renderer/services/mock/fixtures";

afterEach(() => {
  vi.clearAllTimers();
  vi.restoreAllMocks();
  vi.useRealTimers();
  localStorage.clear();
  useNotifications.setState({ policies: {}, storageError: false });
});

describe("notification preferences", () => {
  const modes: NotificationMode[] = ["all", "mentions", "none"];
  for (const globalMode of modes) {
    for (const serverMode of modes) {
      for (const channelMode of modes) {
        it(`resolves ${globalMode} -> ${serverMode} -> ${channelMode}`, () => {
          const policy = {
            ...defaultNotificationPolicy,
            enabled: true,
            mode: globalMode,
            overrides: { "server:community": serverMode, "channel:room": channelMode },
          };
          expect(
            resolveNotificationMode(policy, { id: "room", serverId: "community", muted: false }),
          ).toBe(channelMode);
          expect(
            resolveNotificationMode(policy, { id: "other", serverId: "community", muted: false }),
          ).toBe(serverMode);
          expect(resolveNotificationMode(policy, { id: "direct", muted: false })).toBe(globalMode);
          expect(
            resolveNotificationMode(policy, { id: "room", serverId: "community", muted: true }),
          ).toBe("none");
          expect(
            resolveNotificationMode(
              { ...policy, enabled: false },
              { id: "room", serverId: "community", muted: false },
            ),
          ).toBe("none");
        });
      }
    }
  }

  it("persists account-specific global, DM, server and channel overrides", () => {
    const store = useNotifications.getState();
    store.updatePolicy("alice", { enabled: true, mode: "mentions" });
    store.setOverride("alice", "dm:direct", "none");
    store.setOverride("alice", "server:community", "mentions");
    store.setOverride("alice", "channel:room", "all");
    store.updatePolicy("bob", { enabled: false });
    expect(readNotificationPolicies()).toEqual(useNotifications.getState().policies);
    expect(
      resolveNotificationMode(readNotificationPolicies().alice!, { id: "direct", muted: false }),
    ).toBe("none");
    store.setOverride("alice", "dm:direct", "inherit");
    expect(
      resolveNotificationMode(readNotificationPolicies().alice!, { id: "direct", muted: false }),
    ).toBe("mentions");
    expect(readNotificationPolicies().bob?.enabled).toBe(false);
    expect(readNotificationPolicies().alice?.preview).toBe(false);
  });

  it("stores mute expiry timestamps without changing notification modes", () => {
    const now = 1_800_000_000_000;
    expect(createNotificationMute("one-hour", now)).toEqual({ until: now + 3_600_000 });
    expect(createNotificationMute("eight-hours", now)).toEqual({ until: now + 28_800_000 });
    expect(createNotificationMute("permanent", now)).toEqual({ until: null });

    const policy = {
      ...defaultNotificationPolicy,
      enabled: true,
      mode: "mentions" as const,
      overrides: { "server:community": "all" as const, "channel:room": "mentions" as const },
      mutes: { "server:community": { until: now + 3_600_000 } },
    };
    expect(
      resolveNotificationMode(policy, { id: "room", serverId: "community", muted: false }, now),
    ).toBe("mentions");
    expect(
      resolveNotificationMode(policy, { id: "other", serverId: "community", muted: false }, now),
    ).toBe("none");
    expect(
      resolveNotificationMode(
        {
          ...policy,
          overrides: { "server:community": "all" },
          mutes: { "server:community": { until: now + 3_600_000 } },
        },
        { id: "other", serverId: "community", muted: false },
        now + 3_600_000,
      ),
    ).toBe("all");
    expect(
      resolveNotificationMode(
        { ...policy, mutes: { "channel:room": { until: null } } },
        { id: "room", serverId: "community", muted: false },
        now,
      ),
    ).toBe("none");
  });

  it("persists permanent mutes across reads and manually unmutes without changing mode", () => {
    const now = 1_800_000_000_000;
    useNotifications.getState().updatePolicy("alice", { enabled: true, mode: "mentions" });
    useNotifications.getState().setMute("alice", "dm:direct", "permanent", now);

    const restored = readNotificationPolicies().alice!;
    expect(restored.mutes["dm:direct"]).toEqual({ until: null });
    expect(resolveNotificationMode(restored, { id: "direct", muted: false }, now)).toBe("none");

    useNotifications.getState().setMute("alice", "dm:direct", null, now);
    const unmuted = readNotificationPolicies().alice!;
    expect(unmuted.mutes["dm:direct"]).toBeUndefined();
    expect(unmuted.mode).toBe("mentions");
    expect(resolveNotificationMode(unmuted, { id: "direct", muted: false }, now)).toBe("mentions");
  });

  it("loads existing v1 preferences with empty mutes and preserves their settings", () => {
    localStorage.setItem(
      "orbitchat.notification-policies.v1",
      JSON.stringify({
        alice: {
          enabled: true,
          preview: true,
          mode: "mentions",
          overrides: { "channel:room": "all" },
        },
      }),
    );
    expect(readNotificationPolicies().alice).toEqual({
      enabled: true,
      preview: true,
      mode: "mentions",
      overrides: { "channel:room": "all" },
      mutes: {},
    });
  });

  it("expires a one-hour mute at the exact boundary and persists the restored policy", async () => {
    vi.useFakeTimers();
    const now = 1_800_000_000_000;
    vi.setSystemTime(now);
    useNotifications.getState().updatePolicy("alice", { enabled: true, mode: "all" });
    useNotifications.getState().setMute("alice", "dm:direct", "one-hour");
    const mutedPolicy = useNotifications.getState().policies.alice!;
    expect(mutedPolicy.mutes["dm:direct"]?.until).toBe(now + 3_600_000);
    expect(resolveNotificationMode(mutedPolicy, { id: "direct", muted: false }, now)).toBe("none");

    await vi.advanceTimersByTimeAsync(3_599_999);
    expect(
      resolveNotificationMode(
        useNotifications.getState().policies.alice!,
        {
          id: "direct",
          muted: false,
        },
        now + 3_599_999,
      ),
    ).toBe("none");
    await vi.advanceTimersByTimeAsync(1);
    expect(useNotifications.getState().policies.alice?.mutes).toEqual({});
    expect(
      resolveNotificationMode(
        useNotifications.getState().policies.alice!,
        {
          id: "direct",
          muted: false,
        },
        now + 3_600_000,
      ),
    ).toBe("all");
    const persisted = JSON.parse(
      localStorage.getItem("orbitchat.notification-policies.v1")!,
    ) as Record<string, { mutes: Record<string, unknown> }>;
    expect(persisted["alice"]?.mutes).toEqual({});
  });

  it("keeps eight-hour and permanent mutes independent across sources and accounts", async () => {
    vi.useFakeTimers();
    const now = 1_800_000_000_000;
    vi.setSystemTime(now);
    const timeoutSpy = vi.spyOn(globalThis, "setTimeout");
    const store = useNotifications.getState();
    store.setMute("alice", "dm:direct", "one-hour");
    store.setMute("alice", "server:community", "eight-hours");
    store.setMute("bob", "channel:room", "permanent");
    const expiryDelays = () =>
      timeoutSpy.mock.calls
        .map(([, delay]) => delay)
        .filter((delay): delay is number => typeof delay === "number" && delay > 0);
    expect(expiryDelays()).toEqual([3_600_000]);

    await vi.advanceTimersByTimeAsync(3_600_000);
    expect(useNotifications.getState().policies.alice?.mutes["dm:direct"]).toBeUndefined();
    expect(useNotifications.getState().policies.alice?.mutes["server:community"]?.until).toBe(
      now + 28_800_000,
    );
    expect(useNotifications.getState().policies.bob?.mutes["channel:room"]).toEqual({
      until: null,
    });
    expect(expiryDelays()).toEqual([3_600_000, 25_200_000]);

    await vi.advanceTimersByTimeAsync(28_800_000 - 3_600_000 - 1);
    expect(
      resolveNotificationMode(
        useNotifications.getState().policies.alice!,
        { id: "other", serverId: "community", muted: false },
        now + 28_800_000 - 1,
      ),
    ).toBe("none");
    await vi.advanceTimersByTimeAsync(1);
    expect(useNotifications.getState().policies.alice?.mutes["server:community"]).toBeUndefined();
    expect(useNotifications.getState().policies.bob?.mutes["channel:room"]).toEqual({
      until: null,
    });
  });

  it("prunes expired temporary mutes on load and preserves permanent mutes", () => {
    const now = 1_800_000_000_000;
    localStorage.setItem(
      "orbitchat.notification-policies.v1",
      JSON.stringify({
        alice: {
          enabled: true,
          preview: false,
          mode: "mentions",
          overrides: { "dm:direct": "all" },
          mutes: {
            "dm:direct": { until: now - 1 },
            "server:community": { until: null },
          },
        },
      }),
    );
    expect(readNotificationPolicies(now).alice).toEqual({
      enabled: true,
      preview: false,
      mode: "mentions",
      overrides: { "dm:direct": "all" },
      mutes: { "server:community": { until: null } },
    });
    const persisted = JSON.parse(
      localStorage.getItem("orbitchat.notification-policies.v1")!,
    ) as Record<string, { mutes: Record<string, unknown> }>;
    expect(persisted["alice"]?.mutes).toEqual({ "server:community": { until: null } });
  });

  it("reports storage write failure when creating a mute", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("Quota exceeded");
    });
    useNotifications.getState().setMute("alice", "dm:direct", "permanent", 1_800_000_000_000);
    expect(useNotifications.getState().storageError).toBe(true);
    expect(useNotifications.getState().policies.alice?.mutes["dm:direct"]).toEqual({ until: null });
  });

  it("fails closed for corrupt storage and reports storage write failures", () => {
    localStorage.setItem("orbitchat.notification-policies.v1", "invalid");
    expect(readNotificationPolicies()).toEqual({});
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("Quota exceeded");
    });
    useNotifications.getState().updatePolicy("alice", { enabled: true });
    expect(useNotifications.getState().storageError).toBe(true);
  });

  it("starts with empty policies and reports a storage read failure", async () => {
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("Storage unavailable");
    });
    vi.resetModules();
    const { useNotifications: freshNotifications } =
      await import("../../src/renderer/state/notifications");

    expect(freshNotifications.getState().policies).toEqual({});
    expect(freshNotifications.getState().storageError).toBe(true);
  });
});

describe("direct mentions", () => {
  it.each(["@orbit hello", "Hello @orbit!", "(@ORBIT)", "hello\n@orbit"])(
    "recognizes an exact username in %s",
    (content) => expect(isDirectMention(content, "orbit")).toBe(true),
  );

  it.each(["@orbital", "@orbit2", "@orbit_team", "@orbit.team", "user@orbit", "@@orbit", "Orbit"])(
    "rejects false positives in %s",
    (content) => expect(isDirectMention(content, "orbit")).toBe(false),
  );

  it("does not match an empty username or interpret regex syntax", () => {
    expect(isDirectMention("@", "")).toBe(false);
    expect(isDirectMention("@anything", ".*")).toBe(false);
  });
});

describe("unread and mention state", () => {
  it("counts each conversation and channel once and supports cleared state", () => {
    const snapshot = createFixtureSnapshot();
    const expected =
      snapshot.conversations.reduce((count, scope) => count + scope.unreadCount, 0) +
      snapshot.servers
        .flatMap((server) => server.channels)
        .reduce((count, scope) => count + scope.unreadCount, 0);
    expect(totalUnread(snapshot)).toBe(expected);
    snapshot.conversations.forEach((scope) => {
      scope.unreadCount = 0;
    });
    snapshot.servers.forEach((server) =>
      server.channels.forEach((scope) => {
        scope.unreadCount = 0;
      }),
    );
    expect(totalUnread(snapshot)).toBe(0);
  });
  it("keeps mentions distinct, excludes own/deleted/read messages and restores from history", () => {
    const original = createFixtureSnapshot().messagesByScope["dm-niko"]![0]!;
    const messages = [
      { ...original, id: "1", content: `@${currentUser.username}` },
      { ...original, id: "2", content: `@${currentUser.username}`, author: currentUser },
      { ...original, id: "3", content: `@${currentUser.username}`, deletedAt: original.createdAt },
      { ...original, id: "4", content: `@${currentUser.username}2` },
      { ...original, id: "5", content: `@${currentUser.username}` },
    ];
    expect(unreadMentions(messages, 2, currentUser).map((message) => message.id)).toEqual(["5"]);
    expect(
      unreadMentions(structuredClone(messages), 2, currentUser).map((message) => message.id),
    ).toEqual(["5"]);
    expect(unreadMentions(messages, 0, currentUser)).toEqual([]);
  });
});
