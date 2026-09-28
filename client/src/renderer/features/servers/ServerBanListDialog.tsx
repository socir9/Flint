import { Search } from "lucide-react";
import { useEffect, useRef, useState, type FormEvent } from "react";

import { Dialog } from "../../components/Dialog";
import { useServices } from "../../services/context";
import type { ServerBanPage } from "../../services/ports";
import { ModerationDialog } from "./ModerationDialog";

type Ban = ServerBanPage["items"][number];

export function ServerBanListDialog({
  serverId,
  onClose,
}: {
  serverId: string;
  onClose: () => void;
}) {
  const { servers } = useServices();
  const [search, setSearch] = useState("");
  const [appliedSearch, setAppliedSearch] = useState("");
  const [items, setItems] = useState<readonly Ban[]>([]);
  const [cursor, setCursor] = useState<string | null>(null);
  const [selected, setSelected] = useState<Ban | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState("");
  const [revision, setRevision] = useState(0);
  const requestEpoch = useRef(0);

  useEffect(() => {
    let active = true;
    const epoch = ++requestEpoch.current;
    void servers
      .listBans(serverId, appliedSearch)
      .then((page) => {
        if (!active || requestEpoch.current !== epoch) return;
        setItems(page.items);
        setCursor(page.next_cursor);
      })
      .catch((reason: unknown) => {
        if (active && requestEpoch.current === epoch)
          setError(reason instanceof Error ? reason.message : "Could not load bans.");
      })
      .finally(() => {
        if (active && requestEpoch.current === epoch) setLoading(false);
      });
    return () => {
      active = false;
      requestEpoch.current += 1;
    };
  }, [appliedSearch, revision, serverId, servers]);

  async function loadMore() {
    if (!cursor || loadingMore) return;
    const epoch = requestEpoch.current;
    setLoadingMore(true);
    setError("");
    try {
      const page = await servers.listBans(serverId, appliedSearch, cursor);
      if (requestEpoch.current !== epoch) return;
      setItems((current) => [
        ...current,
        ...page.items.filter((item) => !current.some((existing) => existing.id === item.id)),
      ]);
      setCursor(page.next_cursor);
    } catch (reason) {
      if (requestEpoch.current === epoch)
        setError(reason instanceof Error ? reason.message : "Could not load more bans.");
    } finally {
      if (requestEpoch.current === epoch) setLoadingMore(false);
    }
  }

  function applySearch(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    requestEpoch.current += 1;
    setLoading(true);
    setLoadingMore(false);
    setError("");
    setItems([]);
    setCursor(null);
    if (search.trim() === appliedSearch) setRevision((value) => value + 1);
    else setAppliedSearch(search.trim());
  }

  return (
    <>
      <Dialog title="Server bans" onClose={onClose}>
        <form className="moderation-search" onSubmit={applySearch} role="search">
          <label className="form-field">
            Search bans
            <input
              maxLength={64}
              onChange={(event) => setSearch(event.target.value)}
              type="search"
              value={search}
            />
          </label>
          <button className="button button--quiet" disabled={loading} type="submit">
            <Search size={16} /> Search
          </button>
        </form>
        {loading ? (
          <p role="status">Loading bans…</p>
        ) : items.length === 0 && !error ? (
          <p>No active bans found.</p>
        ) : (
          <ul className="moderation-records">
            {items.map((ban) => (
              <li key={ban.id}>
                <div className="moderation-records__details">
                  <strong>{ban.user.display_name}</strong>
                  <small>@{ban.user.username}</small>
                  <small>
                    <time dateTime={ban.created_at}>
                      {new Date(ban.created_at).toLocaleString()}
                    </time>
                    {ban.moderator ? ` · ${ban.moderator.display_name}` : ""}
                  </small>
                  {ban.reason && <p>{ban.reason}</p>}
                </div>
                <button
                  aria-label={`Unban ${ban.user.display_name}`}
                  className="button button--quiet"
                  onClick={() => setSelected(ban)}
                  type="button"
                >
                  Unban
                </button>
              </li>
            ))}
          </ul>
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
              Retry bans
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
            {loadingMore ? "Loading…" : "Load more bans"}
          </button>
        )}
      </Dialog>
      {selected && (
        <ModerationDialog
          kind="unban"
          targetName={selected.user.display_name}
          onClose={() => setSelected(null)}
          onConfirm={async ({ reason }) => {
            await servers.unbanMember(serverId, selected.user.id, reason);
            requestEpoch.current += 1;
            setLoading(true);
            setLoadingMore(false);
            setItems([]);
            setCursor(null);
            setRevision((value) => value + 1);
          }}
        />
      )}
    </>
  );
}
