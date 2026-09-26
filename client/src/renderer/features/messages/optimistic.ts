import type { Attachment, ChatMessage, UserProfile } from "../../domain/models";

export interface OptimisticMessageInput {
  scopeId: string;
  content: string;
  clientNonce: string;
  author: UserProfile;
  createdAt: string;
  attachments?: Attachment[];
}

export function createOptimisticMessage(input: OptimisticMessageInput): ChatMessage {
  return {
    id: `pending-${input.clientNonce}`,
    clientNonce: input.clientNonce,
    scopeId: input.scopeId,
    author: input.author,
    content: input.content,
    createdAt: input.createdAt,
    reactions: [],
    attachments: input.attachments ?? [],
    delivery: "pending",
  };
}

export function mergeMessageSnapshot(current: ChatMessage, incoming: ChatMessage): ChatMessage {
  if (current.deletedAt && !incoming.deletedAt) return current;
  if ((current.reactionsRevision ?? 0) > (incoming.reactionsRevision ?? 0))
    return {
      ...incoming,
      reactions: current.reactions,
      reactionsRevision: current.reactionsRevision ?? 0,
    };
  return incoming;
}

export function reconcileOptimisticMessage(
  messages: readonly ChatMessage[],
  confirmed: ChatMessage,
): ChatMessage[] {
  const canonicalIndex = messages.findIndex((message) => message.id === confirmed.id);
  if (canonicalIndex >= 0)
    return messages.map((message, index) =>
      index === canonicalIndex ? mergeMessageSnapshot(message, confirmed) : message,
    );
  const optimisticIndex = confirmed.clientNonce
    ? messages.findIndex((message) => message.clientNonce === confirmed.clientNonce)
    : -1;
  if (optimisticIndex >= 0)
    return messages.map((message, index) => (index === optimisticIndex ? confirmed : message));
  return [...messages, confirmed];
}

export function failOptimisticMessage(
  messages: readonly ChatMessage[],
  clientNonce: string,
): ChatMessage[] {
  return messages.map((message) =>
    message.clientNonce === clientNonce ? { ...message, delivery: "failed" as const } : message,
  );
}

export function retryOptimisticMessage(
  messages: readonly ChatMessage[],
  clientNonce: string,
): ChatMessage[] {
  return messages.map((message) =>
    message.clientNonce === clientNonce ? { ...message, delivery: "pending" as const } : message,
  );
}

export function replaceCanonicalMessage(
  messages: readonly ChatMessage[],
  updated: ChatMessage,
): ChatMessage[] {
  return messages.map((message) =>
    message.id === updated.id ? mergeMessageSnapshot(message, updated) : message,
  );
}
