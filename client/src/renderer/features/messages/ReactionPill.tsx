import { useEffect, useRef, useState } from "react";
import { Avatar } from "../../components/Avatar";
import { Overlay } from "../../components/Overlay";
import type { Reaction } from "../../domain/models";
import { useServices } from "../../services/context";
import type { ReactionUsersPage } from "../../services/ports";
import { useWorkspace } from "../../state/workspace";

export function ReactionPill({
  messageId,
  reaction,
  revision = 0,
}: {
  messageId: string;
  reaction: Reaction;
  revision?: number;
}) {
  const { toggleReaction } = useWorkspace();
  const services = useServices();
  const trigger = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const [pending, setPending] = useState(false);
  const [cursor, setCursor] = useState<string>();
  const queryKey = JSON.stringify([messageId, reaction.emoji, cursor, reaction.count, revision]);
  const [loaded, setLoaded] = useState<{
    key: string;
    page?: ReactionUsersPage;
    error?: boolean;
  }>();
  const page = loaded?.key === queryKey ? loaded.page : undefined;
  const error = loaded?.key === queryKey && loaded.error;
  useEffect(() => {
    if (!open) return;
    let active = true;
    void services.messages.listReactionUsers(messageId, reaction.emoji, cursor).then(
      (result) => {
        if (active) setLoaded({ key: queryKey, page: result });
      },
      () => {
        if (active) setLoaded({ key: queryKey, error: true });
      },
    );
    return () => {
      active = false;
    };
  }, [open, cursor, messageId, reaction.emoji, queryKey, services.messages]);
  return (
    <span className="reaction-controls">
      <button
        type="button"
        aria-pressed={reaction.reactedByMe}
        disabled={pending}
        aria-label={`${reaction.emoji}, ${reaction.count} reaction${reaction.count === 1 ? "" : "s"}`}
        className={reaction.reactedByMe ? "is-mine" : ""}
        onClick={() => {
          setPending(true);
          void toggleReaction(messageId, reaction.emoji).finally(() => setPending(false));
        }}
      >
        <span aria-hidden="true">{reaction.emoji}</span> {reaction.count}
      </button>
      <button
        type="button"
        ref={trigger}
        aria-label={`Who reacted with ${reaction.emoji}`}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => {
          setCursor(undefined);
          setOpen((value) => !value);
        }}
      >
        …
      </button>
      {open && (
        <Overlay
          label={`People who reacted with ${reaction.emoji}`}
          role="dialog"
          layer="popover"
          anchor={trigger}
          onClose={() => setOpen(false)}
          className="reaction-users"
        >
          <h3>
            {reaction.emoji} · {reaction.count} reactions
          </h3>
          <button type="button" onClick={() => setOpen(false)}>
            Close
          </button>
          {error ? (
            <p role="alert">Reactions are unavailable. Close and try again.</p>
          ) : !page ? (
            <p role="status">Loading people…</p>
          ) : (
            <ul>
              {page.items.map(({ userId, user }) => (
                <li key={userId}>
                  {user && <Avatar user={user} />}
                  <span>{user?.displayName || "Unavailable user"}</span>
                </li>
              ))}
            </ul>
          )}
          {page?.items.length === 0 && <p>No reactions on this page.</p>}
          {cursor && (
            <button type="button" onClick={() => setCursor(undefined)}>
              First page
            </button>
          )}
          {page?.nextCursor && (
            <button type="button" onClick={() => setCursor(page.nextCursor)}>
              Next page
            </button>
          )}
        </Overlay>
      )}
    </span>
  );
}
