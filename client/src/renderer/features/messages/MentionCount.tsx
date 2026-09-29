import { unreadMentions } from "../../domain/notifications";
import { useWorkspace } from "../../state/workspace";

export function MentionCount({ scopeId, unreadCount }: { scopeId: string; unreadCount: number }) {
  const { state } = useWorkspace();
  const count = state.session
    ? unreadMentions(state.snapshot.messagesByScope[scopeId] ?? [], unreadCount, state.session.user)
        .length
    : 0;
  return count > 0 ? (
    <span className="nav-count mention-count" aria-label={`${count} unread mentions`}>
      @{count}
    </span>
  ) : null;
}
