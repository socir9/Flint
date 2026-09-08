import { useEffect, useRef, useState, type FormEvent } from "react";
import { Dialog } from "../../components/Dialog";
import type { CommunityServer } from "../../domain/models";
import { useServices } from "../../services/context";
import type { Invitation } from "../../services/ports";
import { useWorkspace } from "../../state/workspace";

export function ServerManagement({ server }: { server: CommunityServer }) {
  const services = useServices();
  const { refreshServers, state } = useWorkspace();
  const [mode, setMode] = useState<"invites" | "channel" | null>(null);
  const [invites, setInvites] = useState<Invitation[]>([]);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const pending = useRef(false);
  const permissions = server.capabilities;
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
        await services.channels.createChannel(server.id, {
          name,
          type: data.get("type") === "voice" ? "voice" : "text",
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
      {mode && (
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
    </>
  );
}
