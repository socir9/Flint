import { afterEach, describe, expect, it, vi } from "vitest";

import {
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
  vi.restoreAllMocks();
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

  it("fails closed for corrupt storage and reports storage write failures", () => {
    localStorage.setItem("orbitchat.notification-policies.v1", "invalid");
    expect(readNotificationPolicies()).toEqual({});
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("Quota exceeded");
    });
    useNotifications.getState().updatePolicy("alice", { enabled: true });
    expect(useNotifications.getState().storageError).toBe(true);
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
