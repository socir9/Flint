/**
 * Generated from contracts/permissions.json by scripts/generate-contracts.mjs.
 * Do not edit directly.
 */

export const ROLE_PERMISSION_REGISTRY = [
  {
    key: "VIEW_CHANNEL",
    bit: 1,
    label: "View channels",
    description: "View channels where the server and channel visibility rules allow access.",
    group: "General",
    dangerous: false,
  },
  {
    key: "CREATE_INVITES",
    bit: 64,
    label: "Create invites",
    description: "Create invitations to join this server.",
    group: "General",
    dangerous: false,
  },
  {
    key: "SEND_MESSAGES",
    bit: 2,
    label: "Send messages and attachments",
    description:
      "Send messages and their attachments; the backend authorizes both with this permission.",
    group: "Messages",
    dangerous: false,
  },
  {
    key: "MANAGE_MESSAGES",
    bit: 4,
    label: "Manage messages",
    description: "Moderate messages where channel permissions allow it.",
    group: "Messages",
    dangerous: true,
  },
  {
    key: "MANAGE_CHANNELS",
    bit: 8,
    label: "Manage channels",
    description: "Create, rename, delete, categorize, and reorder channels.",
    group: "Channels",
    dangerous: true,
  },
  {
    key: "CONNECT",
    bit: 128,
    label: "Connect to voice",
    description: "Join voice channels when channel policy permits it.",
    group: "Voice & Video",
    dangerous: false,
  },
  {
    key: "SPEAK",
    bit: 256,
    label: "Speak and publish voice or camera",
    description: "Publish microphone audio or camera video in an authorized voice channel.",
    group: "Voice & Video",
    dangerous: false,
  },
  {
    key: "STREAM",
    bit: 512,
    label: "Share screen or stream",
    description: "Publish screen-share video or screen-share audio when channel policy permits it.",
    group: "Voice & Video",
    dangerous: false,
  },
  {
    key: "KICK_MEMBERS",
    bit: 1024,
    label: "Kick members",
    description: "Remove members from the server, subject to role hierarchy.",
    group: "Member Moderation",
    dangerous: true,
  },
  {
    key: "BAN_MEMBERS",
    bit: 2048,
    label: "Ban members",
    description: "Ban members from the server, subject to role hierarchy.",
    group: "Member Moderation",
    dangerous: true,
  },
  {
    key: "MODERATE_MEMBERS",
    bit: 4096,
    label: "Moderate or timeout members",
    description: "Apply or remove member timeouts, subject to role hierarchy.",
    group: "Member Moderation",
    dangerous: true,
  },
  {
    key: "VIEW_AUDIT_LOG",
    bit: 8192,
    label: "View audit log",
    description: "Read the server audit log.",
    group: "Management",
    dangerous: false,
  },
  {
    key: "MANAGE_ROLES",
    bit: 32,
    label: "Manage roles",
    description: "Create, edit, assign, and remove roles below the actor's role hierarchy.",
    group: "Management",
    dangerous: true,
  },
  {
    key: "MANAGE_SERVER",
    bit: 16,
    label: "Manage server",
    description: "Change server settings and manage invitations.",
    group: "Management",
    dangerous: true,
  },
  {
    key: "ADMINISTRATOR",
    bit: 1073741824,
    label: "Administrator",
    description:
      "Grants all capabilities and bypasses ordinary permission checks according to server policy.",
    group: "Advanced",
    dangerous: true,
  },
] as const;
export type RolePermissionDefinition = (typeof ROLE_PERMISSION_REGISTRY)[number];
export type RolePermissionKey = RolePermissionDefinition["key"];
export type RolePermissionGroup = RolePermissionDefinition["group"];
export const ROLE_PERMISSION_MASK = 1073758207;
