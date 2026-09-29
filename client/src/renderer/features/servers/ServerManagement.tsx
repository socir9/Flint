import { useEffect, useRef, useState, type FormEvent } from "react";
import { Gavel, ScrollText, Timer } from "lucide-react";
import { Dialog } from "../../components/Dialog";
import type { CommunityServer } from "../../domain/models";
import { useServices } from "../../services/context";
import type { Invitation } from "../../services/ports";
import { useWorkspace } from "../../state/workspace";
import { ServerAuditLogDialog } from "./ServerAuditLogDialog";
import { ServerBanListDialog } from "./ServerBanListDialog";
import { RolePermissionEditor } from "./RolePermissionEditor";

export function ServerManagement({ server }: { server: CommunityServer }) {
  const services = useServices();
  const { refreshServers, state } = useWorkspace();
  const [mode, setMode] = useState<
    "invites" | "channel" | "categories" | "roles" | "bans" | "audit" | "slowmode" | null
  >(null);
  const [invites, setInvites] = useState<Invitation[]>([]);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [slowmodeChannelId, setSlowmodeChannelId] = useState("");
  const [slowmodeValue, setSlowmodeValue] = useState("0");
  const pending = useRef(false);
  const permissions = server.capabilities;
  const categories = server.channels.filter((channel) => channel.kind === "category");

  useEffect(() => {
    if (mode !== "invites" || !permissions?.manage_invites) return;
    let active = true;
    void services.servers
      .listInvitations(server.id)
      .then((items) => {
        if (active) setInvites(items);
      })
      .catch(() => {
        if (active) setError("Could not load invitations. Try again.");
      });
    return () => {
      active = false;
    };
  }, [mode, permissions?.manage_invites, server.id, services.servers]);

  async function run(operation: () => Promise<void>) {
    if (pending.current) return;
    pending.current = true;
    setBusy(true);
    setError("");
    setMessage("");
    try {
      await operation();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "The action failed. Try again.");
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const data = new FormData(form);
    void run(async () => {
      if (mode === "channel") {
        const nameValue = data.get("name");
        const name = typeof nameValue === "string" ? nameValue.trim() : "";
        if (!name) throw new Error("Enter a channel name.");
        const categoryId = data.get("categoryId");
        await services.channels.createChannel(server.id, {
          name,
          kind: data.get("type") === "voice" ? "voice" : "text",
          ...(typeof categoryId === "string" && categoryId ? { categoryId } : {}),
        });
        await refreshServers();
        setMessage("Channel created.");
        form.reset();
      } else {
        const expires = data.get("expiry");
        const invite = await services.servers.createInvitation(server.id, {
          expires_in_seconds: expires === "never" ? null : Number(expires),
        });
        setInvites((items) => [invite, ...items.filter((item) => item.id !== invite.id)]);
        setMessage("Invitation created. Share the code below.");
      }
    });
  }

  function createCategory(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const data = new FormData(form);
    const value = data.get("categoryName");
    const name = typeof value === "string" ? value.trim() : "";
    if (!name) {
      setError("Enter a category name.");
      return;
    }
    void run(async () => {
      await services.channels.createChannel(server.id, { name, kind: "category" });
      await refreshServers();
      setMessage("Category created.");
      form.reset();
    });
  }

  function renameCategory(categoryId: string, name: string) {
    name = name.trim();
    if (!name) {
      setError("Enter a category name.");
      return;
    }
    void run(async () => {
      await services.channels.updateChannel(categoryId, { name });
      await refreshServers();
      setMessage("Category renamed.");
    });
  }

  function deleteCategory(categoryId: string) {
    void run(async () => {
      await services.channels.deleteChannel(categoryId);
      await refreshServers();
      setMessage("Category deleted. Its channels are now uncategorized.");
    });
  }

  function saveSlowmode(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    const channelId = data.get("channel");
    const reason = data.get("reason");
    const seconds = Number(data.get("seconds"));
    if (typeof channelId !== "string") return;
    if (!Number.isInteger(seconds) || seconds < 0 || seconds > 21600) {
      setError("Enter a whole number of seconds between 0 and 21600.");
      return;
    }
    void run(async () => {
      await services.channels.updateSlowmode(
        channelId,
        seconds,
        typeof reason === "string" && reason.trim() ? reason.trim() : undefined,
      );
      await refreshServers();
      setMessage("Slowmode updated.");
    });
  }
  const textChannels = server.channels.filter((channel) => channel.kind === "text");
  return (
    <>
      {permissions?.create_invites && (
        <button
          className="button button--quiet"
          type="button"
          onClick={() => {
            setMode("invites");
            setMessage("");
            setError("");
          }}
        >
          Invitations
        </button>
      )}
      {permissions?.manage_channels && (
        <button
          className="button button--quiet"
          type="button"
          onClick={() => {
            setMode("channel");
            setMessage("");
            setError("");
          }}
        >
          Create channel
        </button>
      )}
      {permissions?.manage_roles && (
        <button
          className="button button--quiet"
          type="button"
          onClick={() => {
            setMode("roles");
            setMessage("");
            setError("");
          }}
        >
          Roles &amp; permissions
        </button>
      )}
      {permissions?.manage_channels && (
        <button
          className="button button--quiet"
          type="button"
          onClick={() => {
            setMode("categories");
            setMessage("");
            setError("");
          }}
        >
          Manage categories
        </button>
      )}
      {permissions?.ban_members && (
        <button className="button button--quiet" onClick={() => setMode("bans")} type="button">
          <Gavel size={16} /> Server bans
        </button>
      )}
      {permissions?.view_audit_log && (
        <button className="button button--quiet" onClick={() => setMode("audit")} type="button">
          <ScrollText size={16} /> Server audit log
        </button>
      )}
      {permissions?.manage_channels && textChannels.length > 0 && (
        <button
          className="button button--quiet"
          onClick={() => {
            setMode("slowmode");
            setMessage("");
            setError("");
            setSlowmodeChannelId(textChannels[0]?.id ?? "");
            setSlowmodeValue(String(textChannels[0]?.slowmodeSeconds ?? 0));
          }}
          type="button"
        >
          <Timer size={16} /> Channel slowmode
        </button>
      )}
      {mode === "bans" && (
        <ServerBanListDialog key={server.id} serverId={server.id} onClose={() => setMode(null)} />
      )}
      {mode === "audit" && (
        <ServerAuditLogDialog
          key={server.id}
          serverId={server.id}
          members={server.members}
          onClose={() => setMode(null)}
        />
      )}
      {mode === "slowmode" && (
        <Dialog title="Channel slowmode" onClose={() => setMode(null)}>
          <form className="dialog-form" onSubmit={saveSlowmode}>
            <label className="form-field">
              Text channel
              <select
                name="channel"
                required
                value={slowmodeChannelId}
                onChange={(event) => {
                  const channel = textChannels.find((item) => item.id === event.target.value);
                  setSlowmodeChannelId(event.target.value);
                  setSlowmodeValue(String(channel?.slowmodeSeconds ?? 0));
                }}
              >
                {textChannels.map((channel) => (
                  <option key={channel.id} value={channel.id}>
                    {channel.name} · {channel.slowmodeSeconds ?? 0} seconds
                  </option>
                ))}
              </select>
            </label>
            <label className="form-field">
              Wait between messages
              <input
                name="seconds"
                type="number"
                min={0}
                max={21600}
                step={1}
                required
                disabled={busy}
                value={slowmodeValue}
                onChange={(event) => setSlowmodeValue(event.target.value)}
              />
            </label>
            <label className="form-field">
              Reason (optional)
              <textarea disabled={busy} maxLength={512} name="reason" rows={2} />
            </label>
            <button className="button button--primary" disabled={busy} type="submit">
              Save slowmode
            </button>
          </form>
          {error && <p role="alert">{error}</p>}
          {message && <p role="status">{message}</p>}
        </Dialog>
      )}
      {(mode === "channel" || mode === "invites") && (
        <Dialog
          title={mode === "channel" ? "Create channel" : "Server invitations"}
          onClose={() => setMode(null)}
        >
          <form className="dialog-form" onSubmit={submit}>
            {mode === "channel" ? (
              <>
                <label className="form-field">
                  Channel name
                  <input name="name" maxLength={100} required />
                </label>
                <label className="form-field">
                  Channel type
                  <select name="type">
                    <option value="text">Text</option>
                    <option value="voice">Voice</option>
                  </select>
                </label>
                <label className="form-field">
                  Category
                  <select defaultValue="" name="categoryId">
                    <option value="">Uncategorized</option>
                    {categories.map((category) => (
                      <option key={category.id} value={category.id}>
                        {category.name}
                      </option>
                    ))}
                  </select>
                </label>
              </>
            ) : (
              <label className="form-field">
                Invitation expiry
                <select name="expiry" defaultValue="86400">
                  <option value="3600">One hour</option>
                  <option value="86400">One day</option>
                  <option value="604800">Seven days</option>
                  <option value="never">Never</option>
                </select>
              </label>
            )}
            <button className="button button--primary" disabled={busy} type="submit">
              {mode === "channel" ? "Create" : "Create invitation"}
            </button>
          </form>
          {mode === "invites" && (
            <ul>
              {invites.map((invite) => (
                <li key={invite.id}>
                  <label>
                    Invitation code
                    <input readOnly value={invite.code} />
                  </label>
                  <p>
                    {invite.expires_at
                      ? `Expires ${new Date(invite.expires_at).toLocaleString()}`
                      : "Does not expire"}
                  </p>
                  <button
                    disabled={busy}
                    type="button"
                    onClick={() =>
                      void run(async () => {
                        if (!navigator.clipboard?.writeText)
                          throw new Error("Select and copy the invitation code above.");
                        await navigator.clipboard.writeText(invite.code);
                        setMessage("Invitation copied.");
                      })
                    }
                  >
                    Copy invitation
                  </button>
                  {(permissions?.manage_invites ||
                    invite.creator_id === state.session?.user.id) && (
                    <button
                      disabled={busy}
                      type="button"
                      onClick={() =>
                        void run(async () => {
                          await services.servers.revokeInvitation(invite.id);
                          setInvites((items) => items.filter((item) => item.id !== invite.id));
                          setMessage("Invitation revoked.");
                        })
                      }
                    >
                      Revoke invitation
                    </button>
                  )}
                </li>
              ))}
            </ul>
          )}
          {error && <p role="alert">{error}</p>}
          {message && <p role="status">{message}</p>}
        </Dialog>
      )}
      {mode === "categories" && (
        <Dialog title="Channel categories" onClose={() => setMode(null)}>
          <form className="dialog-form" onSubmit={createCategory}>
            <label className="form-field">
              New category name
              <input maxLength={100} name="categoryName" required />
            </label>
            <button className="button button--primary" disabled={busy} type="submit">
              Create category
            </button>
          </form>
          <p>Deleting a category keeps its channels and moves them to Uncategorized.</p>
          {categories.length > 0 ? (
            <ul className="category-management">
              {categories.map((category) => {
                return (
                  <li className="category-management__item" key={category.id}>
                    <form
                      className="category-management__form"
                      onSubmit={(event) => {
                        event.preventDefault();
                        const value = new FormData(event.currentTarget).get("name");
                        if (typeof value === "string") renameCategory(category.id, value);
                      }}
                    >
                      <label className="form-field">
                        Category name
                        <input
                          aria-label={`Name for ${category.name}`}
                          defaultValue={category.name}
                          maxLength={100}
                          name="name"
                        />
                      </label>
                      <div className="category-management__actions">
                        <button className="button button--quiet" disabled={busy} type="submit">
                          Save category
                        </button>
                        <button
                          className="button button--quiet"
                          disabled={busy}
                          type="button"
                          onClick={() => deleteCategory(category.id)}
                        >
                          Delete category
                        </button>
                      </div>
                    </form>
                  </li>
                );
              })}
            </ul>
          ) : (
            <p>No categories.</p>
          )}
          {error && <p role="alert">{error}</p>}
          {message && <p role="status">{message}</p>}
        </Dialog>
      )}
      {mode === "roles" && (
        <Dialog title="Roles & permissions" onClose={() => setMode(null)}>
          <RolePermissionEditor
            key={`role-editor-${server.id}`}
            server={server}
            canManage={permissions?.manage_roles ?? false}
          />
        </Dialog>
      )}
    </>
  );
}
