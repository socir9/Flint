import type { ChatMessage, WorkspaceSnapshot } from "./models";

export type NotificationMode = "all" | "mentions" | "none";

export interface NotificationMute {
  until: number | null;
}

export type NotificationMuteDuration = "one-hour" | "eight-hours" | "permanent";

export function createNotificationMute(
  duration: NotificationMuteDuration,
  now: number,
): NotificationMute {
  if (duration === "permanent") return { until: null };
  return { until: now + (duration === "one-hour" ? 60 : 480) * 60_000 };
}

export function formatNotificationMuteStatus(
  mute: NotificationMute | undefined,
  now: number,
): string | undefined {
  if (!mute || (mute.until !== null && mute.until <= now)) return undefined;
  if (mute.until === null) return "Muted until manually unmuted";
  const time = new Intl.DateTimeFormat(undefined, {
    hour: "2-digit",
    hourCycle: "h23",
    minute: "2-digit",
  }).format(mute.until);
  return `Muted until ${time}`;
}

export interface NotificationPolicy {
  enabled: boolean;
  preview: boolean;
  mode: NotificationMode;
  overrides: Record<string, NotificationMode>;
  mutes: Record<string, NotificationMute>;
}

export const defaultNotificationPolicy: NotificationPolicy = {
  enabled: false,
  preview: false,
  mode: "all",
  overrides: {},
  mutes: {},
};

export function resolveNotificationMode(
  policy: NotificationPolicy,
  scope: { id: string; serverId?: string | undefined; muted: boolean },
  now = Date.now(),
): NotificationMode {
  if (!policy.enabled || scope.muted) return "none";
  if (!scope.serverId) {
    if (isMuteActive(policy, `dm:${scope.id}`, now)) return "none";
    return policy.overrides[`dm:${scope.id}`] ?? policy.mode;
  }

  const channelKey = `channel:${scope.id}`;
  if (isMuteActive(policy, channelKey, now)) return "none";
  if (Object.hasOwn(policy.overrides, channelKey)) return policy.overrides[channelKey]!;

  const serverKey = `server:${scope.serverId}`;
  if (isMuteActive(policy, serverKey, now)) return "none";
  return policy.overrides[serverKey] ?? policy.mode;
}

function isMuteActive(policy: NotificationPolicy, key: string, now: number): boolean {
  const mute = policy.mutes[key];
  return mute !== undefined && (mute.until === null || mute.until > now);
}

export function isDirectMention(content: string, username: string): boolean {
  if (!username) return false;
  const escaped = username.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return new RegExp(`(^|[^\\p{L}\\p{N}_.@])@${escaped}(?![\\p{L}\\p{N}_.])`, "iu").test(content);
}

export function totalUnread(snapshot: WorkspaceSnapshot): number {
  return Math.min(
    2_147_483_647,
    [...snapshot.conversations, ...snapshot.servers.flatMap((server) => server.channels)].reduce(
      (total, scope) => total + Math.max(0, scope.unreadCount),
      0,
    ),
  );
}

export function unreadMentions(
  messages: ChatMessage[],
  unreadCount: number,
  user: { id: string; username: string },
): ChatMessage[] {
  if (unreadCount <= 0) return [];
  return messages
    .filter(
      (message) =>
        message.author.id !== user.id && !message.deletedAt && message.delivery === "confirmed",
    )
    .sort(
      (first, second) =>
        first.createdAt.localeCompare(second.createdAt) || first.id.localeCompare(second.id),
    )
    .slice(-unreadCount)
    .filter((message) => isDirectMention(message.content, user.username));
}
