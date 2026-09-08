import type { ChatMessage, UserProfile } from "./models";

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function isUserProfile(value: unknown): value is UserProfile {
  return (
    isRecord(value) &&
    typeof value.id === "string" &&
    typeof value.username === "string" &&
    typeof value.displayName === "string" &&
    typeof value.initials === "string" &&
    typeof value.bio === "string" &&
    ["online", "idle", "busy", "offline"].includes(String(value.status))
  );
}

export function isChatMessage(value: unknown): value is ChatMessage {
  return (
    isRecord(value) &&
    typeof value.id === "string" &&
    typeof value.scopeId === "string" &&
    isUserProfile(value.author) &&
    typeof value.content === "string" &&
    typeof value.createdAt === "string" &&
    Array.isArray(value.reactions) &&
    Array.isArray(value.attachments) &&
    ["pending", "confirmed", "failed"].includes(String(value.delivery))
  );
}

export function readTypingEvent(
  value: Record<string, unknown>,
): { scopeId: string; userId: string } | null {
  const scopeId = value.scopeId;
  const userId = value.userId;
  return typeof scopeId === "string" && typeof userId === "string" ? { scopeId, userId } : null;
}
