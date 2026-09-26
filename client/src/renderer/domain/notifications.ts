import type { ChatMessage, WorkspaceSnapshot } from "./models";

export type NotificationMode = "all" | "mentions" | "none";

export interface NotificationPolicy {
  enabled: boolean;
  preview: boolean;
  mode: NotificationMode;
  overrides: Record<string, NotificationMode>;
}

export const defaultNotificationPolicy: NotificationPolicy = {
  enabled: false,
  preview: false,
  mode: "all",
  overrides: {},
};

export function resolveNotificationMode(
  policy: NotificationPolicy,
  scope: { id: string; serverId?: string | undefined; muted: boolean },
): NotificationMode {
  if (!policy.enabled || scope.muted) return "none";
  if (!scope.serverId) return policy.overrides[`dm:${scope.id}`] ?? policy.mode;
  return (
    policy.overrides[`channel:${scope.id}`] ??
    policy.overrides[`server:${scope.serverId}`] ??
    policy.mode
  );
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
