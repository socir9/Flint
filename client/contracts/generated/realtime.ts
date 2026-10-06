/**
 * Generated from contracts/realtime/*.schema.json by scripts/generate-contracts.mjs.
 * Generator version: orbitchat-realtime-types/1.0.0. Do not edit directly.
 */

import type { components } from "./openapi";

export interface RealtimeMessagePayloads {
  "reaction.added": components["schemas"]["MessageResponse"];
  "reaction.removed": components["schemas"]["MessageResponse"];
}

export const REALTIME_VERSION = 1 as const;
export const REALTIME_SUBPROTOCOL = "orbitchat.v1" as const;
export const REALTIME_TOKEN_PROTOCOL_PREFIX = "orbitchat.token." as const;
export const REALTIME_EVENT_TYPES = [
  "connection.ready",
  "connection.error",
  "connection.heartbeat",
  "connection.resync_required",
  "presence.changed",
  "typing.started",
  "typing.stopped",
  "friend.requested",
  "friend.request.accepted",
  "friend.request.rejected",
  "friend.removed",
  "user.blocked",
  "user.profile_updated",
  "conversation.created",
  "conversation.updated",
  "message.created",
  "message.updated",
  "message.deleted",
  "message.pin_updated",
  "reaction.added",
  "reaction.removed",
  "read_state.updated",
  "server.updated",
  "member.joined",
  "member.updated",
  "member.left",
  "channel.created",
  "channel.updated",
  "channel.deleted",
  "role.updated",
  "call.state_changed",
  "voice_channel.membership_changed"
] as const;

export type RealtimeEventType = (typeof REALTIME_EVENT_TYPES)[number];
export type RealtimeOperation = "ack" | "heartbeat" | "presence.update" | "typing.start" | "typing.stop";
export type RealtimePresenceStatus = "online" | "idle" | "dnd" | "invisible" | "offline";

interface CommandBase {
  request_id?: string;
}

export type RealtimeCommand =
  | (CommandBase & { op: "ack"; sequence: number })
  | (CommandBase & { op: "heartbeat" })
  | (CommandBase & { op: "presence.update"; status: RealtimePresenceStatus })
  | (CommandBase & { op: "typing.start" | "typing.stop"; channel_id: string })
  | (CommandBase & { op: "typing.start" | "typing.stop"; conversation_id: string });

export interface RealtimeEnvelope {
  version: typeof REALTIME_VERSION;
  event_id: string;
  type: RealtimeEventType;
  sequence: number;
  occurred_at: string;
  data: Record<string, unknown>;
}

export interface RealtimeError {
  version: typeof REALTIME_VERSION;
  code: string;
  message: string;
  request_id: string;
  details?: Record<string, unknown> | undefined;
}
