import { ROLE_PERMISSION_MASK, ROLE_PERMISSION_REGISTRY } from "../../generated/role-permissions";

export { ROLE_PERMISSION_MASK, ROLE_PERMISSION_REGISTRY };

export function hasRolePermission(mask: number, bit: number): boolean {
  return (mask & bit) === bit;
}

export function setRolePermission(mask: number, bit: number, enabled: boolean): number {
  return enabled ? mask | bit : mask & ~bit;
}

export function unknownRolePermissionBits(mask: number): number {
  return mask & ~ROLE_PERMISSION_MASK;
}
