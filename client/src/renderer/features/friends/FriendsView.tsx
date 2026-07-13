import {
  Check,
  Clock3,
  MessageCircle,
  Search,
  UserMinus,
  UserRoundPlus,
  Users,
  X,
} from "lucide-react";
import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { NavLink, useNavigate, useParams } from "react-router-dom";

import { Avatar } from "../../components/Avatar";
import { Dialog } from "../../components/Dialog";
import type { FriendRequest, UserProfile } from "../../domain/models";
import { useWorkspace } from "../../state/workspace";

type FriendTab = "all" | "incoming" | "outgoing" | "add";

function PersonRow({
  person,
  actions,
  detail,
}: {
  person: UserProfile;
  actions: ReactNode;
  detail?: ReactNode;
}) {
  return (
    <li className="person-row">
      <Avatar user={person} />
      <span className="person-row__identity">
        <strong>{person.displayName}</strong>
        <small>{detail ?? person.customStatus ?? `@${person.username}`}</small>
      </span>
      <span className="person-row__actions">{actions}</span>
    </li>
  );
}

function RequestActions({ request }: { request: FriendRequest }) {
  const { acceptFriendRequest, cancelFriendRequest, declineFriendRequest } = useWorkspace();
  if (request.direction === "outgoing") {
    return (
      <button
        className="button button--quiet button--compact"
        onClick={() => void cancelFriendRequest(request.id)}
        type="button"
      >
        <X size={16} /> Cancel
      </button>
    );
  }
  return (
    <>
      <button
        className="round-action round-action--accept"
        aria-label={`Accept ${request.user.displayName}'s request`}
        onClick={() => void acceptFriendRequest(request.id)}
        type="button"
      >
        <Check size={18} />
      </button>
      <button
        className="round-action"
        aria-label={`Decline ${request.user.displayName}'s request`}
        onClick={() => void declineFriendRequest(request.id)}
        type="button"
      >
        <X size={18} />
      </button>
    </>
  );
}

function EmptyFriends({ tab }: { tab: FriendTab }) {
  const copy: Record<FriendTab, [string, string]> = {
    all: ["A quiet orbit", "Friends you add will appear here, ready for a direct conversation."],
    incoming: ["Nothing waiting", "New friend requests will land here."],
    outgoing: ["No requests in flight", "People you invite will appear here until they respond."],
    add: ["Search by username", "A thoughtful hello can be the start of a good space."],
  };
  return (
    <div className="empty-state">
      <span className="empty-state__orbit">
        <Users />
      </span>
      <h2>{copy[tab][0]}</h2>
      <p>{copy[tab][1]}</p>
    </div>
  );
}

function AddFriend() {
  const { searchUsers, sendFriendRequest, state } = useWorkspace();
  const [results, setResults] = useState<UserProfile[]>([]);
  const [query, setQuery] = useState("");
  const [notice, setNotice] = useState("");

  useEffect(() => {
    let active = true;
    const handle = window.setTimeout(() => {
      if (query.trim().length < 2) {
        setResults([]);
        return;
      }
      void searchUsers(query).then((people) => {
        if (active) setResults(people);
      });
    }, 250);
    return () => {
      active = false;
      window.clearTimeout(handle);
    };
  }, [query, searchUsers]);

  async function add(person: UserProfile) {
    await sendFriendRequest(person.id);
    setNotice(`Friend request sent to ${person.displayName}.`);
  }

  const unavailable = new Set([
    ...state.snapshot.friends.map((friend) => friend.id),
    ...state.snapshot.requests.map((request) => request.user.id),
    state.session?.user.id,
  ]);

  return (
    <section className="add-friend" aria-labelledby="add-friend-title">
      <h2 id="add-friend-title">Find someone</h2>
      <p>Search by display name or username. Your full identifier is never shown publicly.</p>
      <form className="search-box" onSubmit={(event: FormEvent) => event.preventDefault()}>
        <Search size={18} aria-hidden="true" />
        <label className="sr-only" htmlFor="friend-search">
          Search people
        </label>
        <input
          autoComplete="off"
          id="friend-search"
          onChange={(event) => setQuery(event.currentTarget.value)}
          placeholder="Try Niko, Luma, Jules…"
          value={query}
        />
      </form>
      {notice && (
        <p className="inline-success" role="status">
          {notice}
        </p>
      )}
      {results.length > 0 ? (
        <ul className="people-list">
          {results.map((person) => (
            <PersonRow
              key={person.id}
              person={person}
              actions={
                <button
                  className="button button--quiet button--compact"
                  disabled={unavailable.has(person.id)}
                  onClick={() => void add(person)}
                  type="button"
                >
                  <UserRoundPlus size={16} />
                  {unavailable.has(person.id) ? "Already connected" : "Send request"}
                </button>
              }
            />
          ))}
        </ul>
      ) : query.trim().length >= 2 ? (
        <EmptyFriends tab="add" />
      ) : null}
    </section>
  );
}

export function FriendsView() {
  const { tab: routeTab } = useParams();
  const tab: FriendTab =
    routeTab === "incoming" || routeTab === "outgoing" || routeTab === "add" ? routeTab : "all";
  const { openConversation, removeFriend, state } = useWorkspace();
  const [removeTarget, setRemoveTarget] = useState<UserProfile | null>(null);
  const navigate = useNavigate();
  const incoming = state.snapshot.requests.filter((request) => request.direction === "incoming");
  const outgoing = state.snapshot.requests.filter((request) => request.direction === "outgoing");

  async function message(person: UserProfile) {
    const conversation = await openConversation(person.id);
    void navigate(`/app/dm/${conversation.id}`);
  }

  const list = tab === "incoming" ? incoming : tab === "outgoing" ? outgoing : [];

  return (
    <main className="content-view" id="main-content">
      <header className="context-header">
        <div className="context-header__title">
          <Users size={20} />
          <strong>Friends</strong>
        </div>
        <nav className="tab-nav" aria-label="Friend lists">
          <NavLink end to="/app/friends">
            All
          </NavLink>
          <NavLink to="/app/friends/incoming">
            Incoming {incoming.length > 0 && <span>{incoming.length}</span>}
          </NavLink>
          <NavLink to="/app/friends/outgoing">Outgoing</NavLink>
          <NavLink className="tab-nav__accent" to="/app/friends/add">
            Add friend
          </NavLink>
        </nav>
      </header>
      <div className="friends-content">
        {tab === "add" ? (
          <AddFriend />
        ) : (
          <section aria-labelledby="friend-list-title">
            <div className="list-heading">
              <h1 id="friend-list-title">
                {tab === "all"
                  ? "All friends"
                  : tab === "incoming"
                    ? "Incoming requests"
                    : "Outgoing requests"}{" "}
                — {tab === "all" ? state.snapshot.friends.length : list.length}
              </h1>
            </div>
            {tab === "all" && state.snapshot.friends.length > 0 ? (
              <ul className="people-list">
                {state.snapshot.friends.map((friend) => (
                  <PersonRow
                    key={friend.id}
                    person={friend}
                    actions={
                      <>
                        <button
                          className="round-action"
                          aria-label={`Message ${friend.displayName}`}
                          onClick={() => void message(friend)}
                          type="button"
                        >
                          <MessageCircle size={18} />
                        </button>
                        <button
                          className="round-action"
                          aria-label={`Remove ${friend.displayName} from friends`}
                          onClick={() => setRemoveTarget(friend)}
                          type="button"
                        >
                          <UserMinus size={18} />
                        </button>
                      </>
                    }
                  />
                ))}
              </ul>
            ) : tab !== "all" && list.length > 0 ? (
              <ul className="people-list">
                {list.map((request) => (
                  <PersonRow
                    key={request.id}
                    person={request.user}
                    detail={
                      <>
                        <Clock3 size={12} /> Pending
                      </>
                    }
                    actions={<RequestActions request={request} />}
                  />
                ))}
              </ul>
            ) : (
              <EmptyFriends tab={tab} />
            )}
          </section>
        )}
      </div>
      {removeTarget && (
        <Dialog
          description="Your existing conversation is preserved. You can send a new request later."
          onClose={() => setRemoveTarget(null)}
          title={`Remove ${removeTarget.displayName}?`}
        >
          <div className="dialog-actions">
            <button
              className="button button--quiet"
              onClick={() => setRemoveTarget(null)}
              type="button"
            >
              Keep friend
            </button>
            <button
              className="button button--danger"
              onClick={() => {
                void removeFriend(removeTarget.id).then(() => setRemoveTarget(null));
              }}
              type="button"
            >
              Remove friend
            </button>
          </div>
        </Dialog>
      )}
    </main>
  );
}
