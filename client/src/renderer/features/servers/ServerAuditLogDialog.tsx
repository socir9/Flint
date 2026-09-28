import { useEffect, useRef, useState } from "react";

import { Dialog } from "../../components/Dialog";
import type { UserProfile } from "../../domain/models";
import { useServices } from "../../services/context";
import type { ServerAuditFilters, ServerAuditPage } from "../../services/ports";

const actions = [
  ["", "All activity"],
  ["member.kicked", "Kicks"],
  ["member.banned", "Bans"],
  ["member.unbanned", "Unbans"],
  ["member.timed_out", "Timeouts"],
  ["member.timeout_removed", "Timeout removals"],
  ["message.moderator_deleted", "Message removals"],
  ["channel.created", "New channels"],
  ["channel.updated", "Channel changes"],
  ["channel.deleted", "Deleted channels"],
  ["role.created", "New roles"],
  ["role.updated", "Role changes"],
  ["role.deleted", "Deleted roles"],
  ["role.assigned", "Role assignments"],
  ["role.unassigned", "Role removals"],
  ["invite.created", "New invitations"],
  ["invite.revoked", "Revoked invitations"],
  ["server.updated", "Server changes"],
] as const;

type Entry = ServerAuditPage["items"][number];

function AuditDetails({ metadata }: { metadata: Entry["metadata_safe"] }) {
  const reason = typeof metadata.reason === "string" ? metadata.reason : null;
  const slowmode = metadata.slowmode_seconds;
  const previous = metadata.previous_slowmode_seconds;
  const duration = metadata.duration_seconds;
  return (
    <>
      {reason && <p>{reason}</p>}
      {typeof slowmode === "number" && (
        <small>
          Slowmode {typeof previous === "number" ? `${previous} → ` : ""}
          {slowmode} seconds
        </small>
      )}
      {typeof duration === "string" && <small>Timeout: {duration} seconds</small>}
    </>
  );
}

export function ServerAuditLogDialog({
  serverId,
  members,
  onClose,
}: {
  serverId: string;
  members: UserProfile[];
  onClose: () => void;
}) {
  const { servers } = useServices();
  const [action, setAction] = useState("");
  const [actorId, setActorId] = useState("");
  const [items, setItems] = useState<readonly Entry[]>([]);
  const [cursor, setCursor] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState("");
  const [revision, setRevision] = useState(0);
  const requestEpoch = useRef(0);
  useEffect(() => {
    let active = true;
    const epoch = ++requestEpoch.current;
    const filters: ServerAuditFilters = {
      ...(action ? { action } : {}),
      ...(actorId ? { actorId } : {}),
    };
    void servers
      .listAuditLogs(serverId, filters)
      .then((page) => {
        if (!active || requestEpoch.current !== epoch) return;
        setItems(page.items);
        setCursor(page.next_cursor);
      })
      .catch((reason: unknown) => {
        if (active && requestEpoch.current === epoch)
          setError(reason instanceof Error ? reason.message : "Could not load activity.");
      })
      .finally(() => {
        if (active && requestEpoch.current === epoch) setLoading(false);
      });
    return () => {
      active = false;
      requestEpoch.current += 1;
    };
  }, [action, actorId, revision, serverId, servers]);

  async function loadMore() {
    if (!cursor || loadingMore) return;
    const epoch = requestEpoch.current;
    setLoadingMore(true);
    setError("");
    try {
      const filters: ServerAuditFilters = {
        ...(action ? { action } : {}),
        ...(actorId ? { actorId } : {}),
      };
      const page = await servers.listAuditLogs(serverId, filters, cursor);
      if (requestEpoch.current !== epoch) return;
      setItems((current) => [
        ...current,
        ...page.items.filter((item) => !current.some((existing) => existing.id === item.id)),
      ]);
      setCursor(page.next_cursor);
    } catch (reason) {
      if (requestEpoch.current === epoch)
        setError(reason instanceof Error ? reason.message : "Could not load more activity.");
    } finally {
      if (requestEpoch.current === epoch) setLoadingMore(false);
    }
  }

  return (
    <Dialog title="Server audit log" onClose={onClose}>
      <div className="moderation-filters">
        <label className="form-field">
          Action
          <select
            onChange={(event) => {
              requestEpoch.current += 1;
              setLoading(true);
              setLoadingMore(false);
              setError("");
              setItems([]);
              setCursor(null);
              setAction(event.target.value);
            }}
            value={action}
          >
            {actions.map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label className="form-field">
          Actor
          <select
            onChange={(event) => {
              requestEpoch.current += 1;
              setLoading(true);
              setLoadingMore(false);
              setError("");
              setItems([]);
              setCursor(null);
              setActorId(event.target.value);
            }}
            value={actorId}
          >
            <option value="">Everyone</option>
            {members.map((member) => (
              <option key={member.id} value={member.id}>
                {member.displayName}
              </option>
            ))}
          </select>
        </label>
      </div>
      {loading ? (
        <p role="status">Loading activity…</p>
      ) : items.length === 0 && !error ? (
        <p>No activity found.</p>
      ) : (
        <ol className="moderation-records">
          {items.map((entry) => (
            <li key={entry.id}>
              <div className="moderation-records__details">
                <strong>{entry.action.replaceAll(".", " ").replaceAll("_", " ")}</strong>
                <small>
                  {entry.actor_username ? `@${entry.actor_username}` : "Unavailable actor"} ·{" "}
                  <time dateTime={entry.occurred_at}>
                    {new Date(entry.occurred_at).toLocaleString()}
                  </time>
                </small>
                {entry.target_id && (
                  <small>
                    {entry.target_type?.replaceAll("_", " ") ?? "Target"}: {entry.target_id}
                  </small>
                )}
                <AuditDetails metadata={entry.metadata_safe} />
              </div>
            </li>
          ))}
        </ol>
      )}
      {error && (
        <div className="moderation-records__error">
          <p role="alert">{error}</p>
          <button
            className="button button--quiet"
            onClick={() => {
              requestEpoch.current += 1;
              setLoading(true);
              setError("");
              setRevision((value) => value + 1);
            }}
            type="button"
          >
            Retry activity
          </button>
        </div>
      )}
      {cursor && !loading && (
        <button
          className="button button--quiet moderation-records__more"
          disabled={loadingMore}
          onClick={() => void loadMore()}
          type="button"
        >
          {loadingMore ? "Loading…" : "Load more activity"}
        </button>
      )}
    </Dialog>
  );
}
