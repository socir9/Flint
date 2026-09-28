import { Bookmark, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { useServices } from "../../services/context";
import { useWorkspace } from "../../state/workspace";
import type { PinnedMessageResult, SearchScope } from "../../services/ports";
import { formatClock, formatDay } from "../../utils/format";

interface PinnedMessagesPanelProps {
  scope: SearchScope;
  onClose: () => void;
  onRevealMessage: (messageId: string) => void;
}

type Status = "loading" | "ready" | "error";

export function PinnedMessagesPanel({ scope, onClose, onRevealMessage }: PinnedMessagesPanelProps) {
  const services = useServices();
  const { state } = useWorkspace();
  const connection = state.connection;
  const scopeId = scope.id;
  const scopeKind = scope.kind;
  const [items, setItems] = useState<PinnedMessageResult[]>([]);
  const [nextCursor, setNextCursor] = useState<string | undefined>();
  const [status, setStatus] = useState<Status>("loading");
  const [refreshVersion, setRefreshVersion] = useState(0);
  const requestEpoch = useRef(0);

  useEffect(() => {
    const epoch = ++requestEpoch.current;
    let active = true;
    const load = async () => {
      setStatus("loading");
      try {
        const page = await services.messages.listPinnedMessages({ id: scopeId, kind: scopeKind });
        if (!active || requestEpoch.current !== epoch) return;
        setItems(page.items);
        setNextCursor(page.nextCursor);
        setStatus("ready");
      } catch {
        if (active && requestEpoch.current === epoch) setStatus("error");
      }
    };
    const unsubscribe = services.realtime.subscribe((event) => {
      if (event.type === "message.pin_updated" && event.data.scope_id === scopeId)
        setRefreshVersion((version) => version + 1);
    });
    void load();
    return () => {
      active = false;
      if (requestEpoch.current === epoch) requestEpoch.current += 1;
      unsubscribe();
    };
  }, [connection, refreshVersion, scopeId, scopeKind, services]);

  async function loadMore() {
    if (!nextCursor) return;
    const epoch = requestEpoch.current;
    setStatus("loading");
    try {
      const page = await services.messages.listPinnedMessages(scope, nextCursor);
      if (requestEpoch.current !== epoch) return;
      setItems((current) => {
        const existing = new Set(current.map((item) => item.messageId));
        return [...current, ...page.items.filter((item) => !existing.has(item.messageId))];
      });
      setNextCursor(page.nextCursor);
      setStatus("ready");
    } catch {
      if (requestEpoch.current === epoch) setStatus("error");
    }
  }

  return (
    <section className="pinned-messages" aria-label="Pinned messages">
      <header className="pinned-messages__header">
        <h2>
          <Bookmark size={17} aria-hidden="true" />
          Pinned messages
        </h2>
        <button
          aria-label="Close pinned messages"
          className="icon-button"
          onClick={onClose}
          type="button"
        >
          <X size={17} />
        </button>
      </header>
      {status === "loading" && items.length === 0 && (
        <p className="pinned-messages__status" role="status">
          Loading pinned messages…
        </p>
      )}
      {status === "error" && (
        <p className="pinned-messages__error" role="alert">
          Pinned messages could not be loaded.
          <button
            className="button button--quiet button--compact"
            onClick={() => setRefreshVersion((version) => version + 1)}
            type="button"
          >
            Retry
          </button>
        </p>
      )}
      {status === "ready" && items.length === 0 && (
        <p className="pinned-messages__status">No pinned messages.</p>
      )}
      {items.length > 0 && (
        <ol className="pinned-messages__list">
          {items.map((item) => (
            <li key={item.messageId}>
              <button
                aria-label={`Open pinned message from ${item.author?.displayName ?? "Unavailable user"}`}
                onClick={() => {
                  onRevealMessage(item.messageId);
                  onClose();
                }}
                type="button"
              >
                <span className="pinned-messages__meta">
                  <strong>
                    {item.scope.kind === "channel"
                      ? `${item.serverName ? `${item.serverName} · ` : ""}#${item.scopeName}`
                      : item.scopeName}
                  </strong>
                  <span>{item.author?.displayName ?? "Unavailable user"}</span>
                  <time dateTime={item.createdAt}>
                    {formatDay(item.createdAt)} {formatClock(item.createdAt)}
                  </time>
                </span>
                <span className="pinned-messages__content">
                  {item.deletedAt ? "This message was deleted." : item.content}
                </span>
                <small>
                  Pinned {formatDay(item.pinnedAt)} {formatClock(item.pinnedAt)}
                </small>
              </button>
            </li>
          ))}
        </ol>
      )}
      {nextCursor && status !== "error" && (
        <button
          className="button button--quiet button--compact"
          disabled={status === "loading"}
          onClick={() => void loadMore()}
          type="button"
        >
          Load more pinned messages
        </button>
      )}
    </section>
  );
}
