import { describe, expect, it } from "vitest";
import {
  ROLE_PERMISSION_MASK,
  ROLE_PERMISSION_REGISTRY,
  hasRolePermission,
  setRolePermission,
  unknownRolePermissionBits,
} from "../../src/renderer/features/servers/role-permissions";

describe("shared role permission registry", () => {
  it("keeps the backend bit contract exact and unique", () => {
    expect(Object.fromEntries(ROLE_PERMISSION_REGISTRY.map(({ key, bit }) => [key, bit]))).toEqual({
      VIEW_CHANNEL: 1,
      SEND_MESSAGES: 2,
      MANAGE_MESSAGES: 4,
      MANAGE_CHANNELS: 8,
      MANAGE_SERVER: 16,
      MANAGE_ROLES: 32,
      CREATE_INVITES: 64,
      CONNECT: 128,
      SPEAK: 256,
      STREAM: 512,
      KICK_MEMBERS: 1024,
      BAN_MEMBERS: 2048,
      MODERATE_MEMBERS: 4096,
      VIEW_AUDIT_LOG: 8192,
      ADMINISTRATOR: 1073741824,
    });
    expect(new Set(ROLE_PERMISSION_REGISTRY.map((permission) => permission.bit)).size).toBe(
      ROLE_PERMISSION_REGISTRY.length,
    );
    expect(ROLE_PERMISSION_MASK).toBe(1073758207);
    const permissionKeys: string[] = ROLE_PERMISSION_REGISTRY.map((permission) => permission.key);
    expect(permissionKeys.includes("ATTACH_FILES")).toBe(false);
  });

  it("toggles a bit without disturbing other or unknown permission bits", () => {
    const view = ROLE_PERMISSION_REGISTRY.find((permission) => permission.key === "VIEW_CHANNEL")!;
    const send = ROLE_PERMISSION_REGISTRY.find((permission) => permission.key === "SEND_MESSAGES")!;
    const unknownBit = 1 << 20;
    const initial = view.bit | unknownBit;
    const enabled = setRolePermission(initial, send.bit, true);
    expect(hasRolePermission(enabled, view.bit)).toBe(true);
    expect(hasRolePermission(enabled, send.bit)).toBe(true);
    expect(unknownRolePermissionBits(enabled)).toBe(unknownBit);
    expect(setRolePermission(enabled, send.bit, false)).toBe(initial);
  });
});
