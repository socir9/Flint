import { useEffect, useRef, useState } from "react";
import type { CommunityServer, ServerRole } from "../../domain/models";
import { useServices } from "../../services/context";
import { ApiClientError } from "../../services/api/ApiClient";
import { useWorkspace } from "../../state/workspace";
import {
  ROLE_PERMISSION_REGISTRY,
  ROLE_PERMISSION_MASK,
  hasRolePermission,
  setRolePermission,
  unknownRolePermissionBits,
} from "./role-permissions";

const permissionGroups = [
  ...new Set(ROLE_PERMISSION_REGISTRY.map((permission) => permission.group)),
];

interface PermissionDraft {
  roleId: string;
  basePermissions: number;
  permissions: number;
}

function updateError(reason: unknown): string {
  if (reason instanceof ApiClientError) {
    if (reason.code === "role_hierarchy_denied")
      return "Your role hierarchy does not allow this role to be changed.";
    if (reason.code === "permission_escalation_denied")
      return "The server rejected permissions you do not hold.";
    if (reason.code === "managed_role") return "Managed roles cannot be modified.";
    if (reason.code === "invalid_permissions")
      return "The server rejected unsupported permission bits. No changes were saved.";
    if (reason.status === 403) return "The server denied this role change.";
  }
  return "Role changes could not be saved. The server's role permissions remain authoritative.";
}

export function RolePermissionEditor({
  server,
  canManage,
}: {
  server: CommunityServer;
  canManage: boolean;
}) {
  const services = useServices();
  const { state } = useWorkspace();
  const [roles, setRoles] = useState<ServerRole[]>([]);
  const [selectedRoleId, setSelectedRoleId] = useState("");
  const [permissionDraft, setPermissionDraft] = useState<PermissionDraft | null>(null);
  const [loadedServerId, setLoadedServerId] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  const requestVersion = useRef(0);
  const actorId = state.session?.user.id;
  const isOwner = Boolean(actorId && server.ownerId === actorId);
  const actorMembership = server.memberships?.find((member) => member.userId === actorId);
  const actorRoleIds = new Set(actorMembership?.roleIds ?? []);
  const actorRoles = roles.filter(
    (role) => actorRoleIds.has(role.id) || (role.managed && role.position === 0),
  );
  const actorHighestRolePosition = actorRoles.reduce(
    (highest, role) => Math.max(highest, role.position),
    0,
  );
  const actorBasePermissions = actorRoles.reduce((mask, role) => mask | role.permissions, 0);
  const actorPermissions =
    isOwner ||
    hasRolePermission(
      actorBasePermissions,
      ROLE_PERMISSION_REGISTRY.find((permission) => permission.key === "ADMINISTRATOR")!.bit,
    )
      ? ROLE_PERMISSION_MASK
      : actorBasePermissions;
  const selectedRole = roles.find((role) => role.id === selectedRoleId) ?? null;
  const currentDraft =
    permissionDraft !== null &&
    selectedRole !== null &&
    permissionDraft.roleId === selectedRole.id &&
    permissionDraft.basePermissions === selectedRole.permissions
      ? permissionDraft.permissions
      : null;
  const loading = canManage && loadedServerId !== server.id && !error;
  const roleIsEditable = Boolean(
    selectedRole &&
    canManage &&
    !selectedRole.managed &&
    (isOwner || selectedRole.position < actorHighestRolePosition),
  );
  const draft = currentDraft ?? selectedRole?.permissions ?? 0;
  const unknownBits = selectedRole ? unknownRolePermissionBits(selectedRole.permissions) : 0;
  const unsavedMask = (draft & ROLE_PERMISSION_MASK) | unknownBits;
  const canSave = Boolean(
    roleIsEditable &&
    selectedRole &&
    currentDraft !== null &&
    currentDraft !== selectedRole.permissions &&
    (unsavedMask & ~actorPermissions) === 0 &&
    !saving,
  );

  useEffect(() => {
    let active = true;
    async function loadRoles(): Promise<void> {
      const version = ++requestVersion.current;
      try {
        const result = await services.roles.listRoles(server.id);
        if (!active || version !== requestVersion.current) return;
        setRoles(result);
        setLoadedServerId(server.id);
        setSelectedRoleId((current) =>
          result.some((role) => role.id === current) ? current : (result[0]?.id ?? ""),
        );
        setError("");
      } catch {
        if (active && version === requestVersion.current) {
          setLoadedServerId(server.id);
          setError("Could not load server roles. The server may deny role administration.");
        }
      }
    }

    if (!canManage) {
      return () => {
        active = false;
        requestVersion.current += 1;
      };
    }

    void loadRoles();
    const unsubscribe = services.realtime.subscribe((event) => {
      if (event.type === "role.updated" && event.data.server_id === server.id) void loadRoles();
    });
    return () => {
      active = false;
      requestVersion.current += 1;
      unsubscribe();
    };
  }, [canManage, server.id, services.realtime, services.roles]);

  async function save(): Promise<void> {
    if (!selectedRole || !canSave) return;
    setSaving(true);
    setError("");
    setStatus("");
    const version = requestVersion.current;
    try {
      const updated = await services.roles.updateRole(selectedRole.id, {
        permissions: unsavedMask,
      });
      if (version === requestVersion.current) {
        setRoles((current) => current.map((role) => (role.id === updated.id ? updated : role)));
        setPermissionDraft(null);
      }
      setStatus(`Saved permissions for ${updated.name}.`);
    } catch (reason) {
      setError(updateError(reason));
    } finally {
      setSaving(false);
    }
  }

  if (!canManage) {
    return (
      <p role="alert">Your permission to manage roles has changed. Role editing is unavailable.</p>
    );
  }

  return (
    <div className="role-editor">
      {loading && <p role="status">Loading roles…</p>}
      {error && <p role="alert">{error}</p>}
      {!loading && roles.length === 0 && !error && <p>No roles are available.</p>}
      {roles.length > 0 && (
        <>
          <div className="role-editor__layout">
            <nav aria-label="Server roles" className="role-editor__list">
              {roles.map((role) => (
                <button
                  aria-current={selectedRoleId === role.id ? "true" : undefined}
                  className="role-editor__role"
                  key={role.id}
                  type="button"
                  onClick={() => {
                    setSelectedRoleId(role.id);
                    setStatus("");
                  }}
                >
                  <span>{role.name}</span>
                  {role.managed && <small>Managed</small>}
                </button>
              ))}
            </nav>
            {selectedRole && (
              <section
                aria-label={`${selectedRole.name} permissions`}
                className="role-editor__permissions"
              >
                <h4>{selectedRole.name}</h4>
                {selectedRole.managed ? (
                  <p>This managed role is read-only.</p>
                ) : !isOwner && selectedRole.position >= actorHighestRolePosition ? (
                  <p>This role is at or above your highest role and is read-only.</p>
                ) : null}
                {hasRolePermission(
                  draft,
                  ROLE_PERMISSION_REGISTRY.find((permission) => permission.key === "ADMINISTRATOR")!
                    .bit,
                ) && (
                  <p className="role-editor__warning">
                    Administrator grants every capability and bypasses ordinary permission checks
                    according to server policy. Individual permission changes do not limit this
                    authority while Administrator remains enabled.
                  </p>
                )}
                {unknownBits !== 0 && (
                  <p className="role-editor__warning">
                    This role contains permission bits this client does not recognize. They are
                    preserved; this server version rejects unsupported bits when saving.
                  </p>
                )}
                {permissionGroups.map((group) => (
                  <fieldset className="role-editor__group" key={group}>
                    <legend>{group}</legend>
                    {ROLE_PERMISSION_REGISTRY.filter(
                      (permission) => permission.group === group,
                    ).map((permission) => {
                      const checked = hasRolePermission(draft, permission.bit);
                      const canGrant = hasRolePermission(actorPermissions, permission.bit);
                      const disabled = !roleIsEditable || (!checked && !canGrant) || saving;
                      return (
                        <label className="role-editor__permission" key={permission.key}>
                          <input
                            checked={checked}
                            disabled={disabled}
                            type="checkbox"
                            onChange={(event) => {
                              const enabled = event.currentTarget.checked;
                              setPermissionDraft({
                                roleId: selectedRole.id,
                                basePermissions: selectedRole.permissions,
                                permissions: setRolePermission(draft, permission.bit, enabled),
                              });
                              setError("");
                            }}
                          />
                          <span className="role-editor__permission-copy">
                            <span>{permission.label}</span>
                            <small>{permission.description}</small>
                            {permission.dangerous && (
                              <small className="role-editor__warning">
                                High-impact permission. Changes are enforced by server
                                authorization.
                              </small>
                            )}
                          </span>
                        </label>
                      );
                    })}
                  </fieldset>
                ))}
              </section>
            )}
          </div>
          {selectedRole && (
            <div className="role-editor__footer">
              <button
                className="button button--primary"
                disabled={!canSave}
                type="button"
                onClick={() => void save()}
              >
                {saving ? "Saving…" : "Save permissions"}
              </button>
              {status && <p role="status">{status}</p>}
            </div>
          )}
        </>
      )}
    </div>
  );
}
