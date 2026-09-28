import type { CommunityServer, ServerMembership } from "../../domain/models";

export interface MemberModeration {
  membership: ServerMembership;
  kick: boolean;
  ban: boolean;
  timeout: boolean;
}

/** Visibility hints only: the backend re-checks permissions, owner and role hierarchy. */
export function memberModeration(
  server: CommunityServer | undefined,
  viewerId: string | undefined,
  targetUserId: string,
): MemberModeration | null {
  const capabilities = server?.capabilities;
  const membership = server?.memberships?.find((item) => item.userId === targetUserId);
  if (!capabilities || !membership || !viewerId) return null;
  if (targetUserId === viewerId || targetUserId === server.ownerId) return null;
  const result = {
    membership,
    kick: capabilities.kick_members,
    ban: capabilities.ban_members,
    timeout: capabilities.moderate_members,
  };
  return result.kick || result.ban || result.timeout ? result : null;
}

export function canModerateMessage(
  server: CommunityServer | undefined,
  viewerId: string | undefined,
  authorId: string,
  channelId: string,
): boolean {
  return Boolean(
    server?.capabilities?.manage_messages_channel_ids.includes(channelId) &&
    viewerId &&
    authorId !== viewerId &&
    authorId !== server.ownerId,
  );
}
