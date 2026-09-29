import { totalUnread, unreadMentions } from "../domain/notifications";
import { Overlay } from "../components/Overlay";
import {
  Bell,
  CircleUserRound,
  Compass,
  Hash,
  Home,
  LogOut,
  Laptop,
  Mic,
  PanelLeft,
  PhoneIncoming,
  PhoneOff,
  Plus,
  Settings,
  SlidersHorizontal,
  Sparkles,
  UserRoundPlus,
  Users,
  Volume2,
  X,
} from "lucide-react";
import { lazy, Suspense, useRef, useState, type FormEvent } from "react";
import { NavLink, Navigate, Route, Routes, useLocation, useNavigate } from "react-router-dom";

import { ServerManagement } from "../features/servers/ServerManagement";
import { Avatar } from "../components/Avatar";
import { Dialog } from "../components/Dialog";
import type { CommunityServer } from "../domain/models";
import { useServices } from "../services/context";
import { useWorkspace } from "../state/workspace";

const FriendsView = lazy(() =>
  import("../features/friends/FriendsView").then(({ FriendsView: view }) => ({ default: view })),
);
const ConversationView = lazy(() =>
  import("../features/messages/ConversationView").then(({ ConversationView: view }) => ({
    default: view,
  })),
);
const SettingsView = lazy(() =>
  import("../features/settings/SettingsView").then(({ SettingsView: view }) => ({ default: view })),
);

type ServerDialogMode = "choose" | "create" | "join" | null;

function formText(data: FormData, key: string): string {
  const value = data.get(key);
  return typeof value === "string" ? value : "";
}

const settingsLinks = [
  { id: "account", label: "My account", icon: CircleUserRound },
  { id: "appearance", label: "Appearance", icon: Sparkles },
  { id: "accessibility", label: "Accessibility", icon: SlidersHorizontal },
  { id: "audio", label: "Voice & audio", icon: Mic },
  { id: "video", label: "Video", icon: Volume2 },
  { id: "notifications", label: "Notifications", icon: Bell },
  { id: "desktop", label: "Desktop", icon: Laptop },
  { id: "about", label: "About", icon: Compass },
] as const;

function ServerDialog({
  mode,
  onClose,
}: {
  mode: Exclude<ServerDialogMode, null>;
  onClose: () => void;
}) {
  const [screen, setScreen] = useState(mode);
  const { createServer, joinServer } = useWorkspace();
  const navigate = useNavigate();

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    const server =
      screen === "create"
        ? await createServer(formText(data, "serverName"))
        : await joinServer(formText(data, "inviteCode"));
    if (!server) return;
    onClose();
    void navigate(`/app/server/${server.id}/${server.channels[0]?.id ?? ""}`);
  }

  if (screen === "choose") {
    return (
      <Dialog
        title="Add a community"
        description="Start something new or follow an invitation."
        onClose={onClose}
      >
        <div className="choice-grid">
          <button onClick={() => setScreen("create")} type="button">
            <span className="choice-grid__icon">
              <Sparkles />
            </span>
            <span>
              <strong>Create a community</strong>
              <small>Make a place for a group, project, or shared interest.</small>
            </span>
          </button>
          <button onClick={() => setScreen("join")} type="button">
            <span className="choice-grid__icon">
              <Compass />
            </span>
            <span>
              <strong>Join with an invitation</strong>
              <small>Enter the code a community member sent you.</small>
            </span>
          </button>
        </div>
      </Dialog>
    );
  }

  return (
    <Dialog
      title={screen === "create" ? "Create a community" : "Join a community"}
      description={
        screen === "create"
          ? "Give your new corner a welcoming name."
          : "Enter the invitation code shared with you."
      }
      onClose={onClose}
    >
      <form className="dialog-form" onSubmit={(event) => void submit(event)}>
        {screen === "create" ? (
          <label className="form-field">
            Community name
            <input maxLength={64} name="serverName" placeholder="Sunday Workshop" required />
          </label>
        ) : (
          <label className="form-field">
            Invitation code
            <input autoCapitalize="characters" name="inviteCode" required />
          </label>
        )}
        <div className="dialog-actions">
          <button
            className="button button--quiet"
            onClick={() => setScreen("choose")}
            type="button"
          >
            Back
          </button>
          <button className="button button--primary" type="submit">
            {screen === "create" ? "Create community" : "Join community"}
          </button>
        </div>
      </form>
    </Dialog>
  );
}

function PrimaryRail({ onAdd }: { onAdd: () => void }) {
  const { state } = useWorkspace();
  const unread = totalUnread(state.snapshot);
  return (
    <nav className="primary-rail" aria-label="Primary navigation">
      <NavLink className="rail-logo" to="/app/friends" aria-label="OrbitChat home">
        <span className="brand-mark" aria-hidden="true" />
      </NavLink>
      <div className="rail-divider" />
      <NavLink
        className={({ isActive }) => `rail-item rail-item--badge ${isActive ? "is-active" : ""}`}
        to="/app/friends"
        aria-label="Home and direct messages"
      >
        <Home size={21} />
        {unread > 0 && (
          <span className="app-unread-count" aria-label={`${unread} unread messages`}>
            {unread > 99 ? "99+" : unread}
          </span>
        )}
      </NavLink>
      <div className="rail-scroll" aria-label="Communities">
        {state.snapshot.servers.map((server) => (
          <NavLink
            aria-label={server.name}
            className={({ isActive }) =>
              `rail-server rail-server--${server.accent} ${isActive ? "is-active" : ""}`
            }
            key={server.id}
            to={`/app/server/${server.id}/${server.channels[0]?.id ?? ""}`}
          >
            {server.initials}
            {server.channels.some((channel) => channel.unreadCount > 0) && (
              <span className="rail-unread" />
            )}
          </NavLink>
        ))}
        <button
          className="rail-item rail-add"
          aria-label="Add a community"
          onClick={onAdd}
          type="button"
        >
          <Plus size={21} />
        </button>
      </div>
      <NavLink
        className={({ isActive }) => `rail-item ${isActive ? "is-active" : ""}`}
        to="/app/settings/account"
        aria-label="Settings"
      >
        <Settings size={20} />
      </NavLink>
    </nav>
  );
}

function MentionCount({ scopeId, unreadCount }: { scopeId: string; unreadCount: number }) {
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

function HomeSidebar() {
  const { state } = useWorkspace();
  return (
    <>
      <header className="sidebar-title">
        <span>OrbitChat</span>
      </header>
      <nav className="sidebar-nav" aria-label="Home">
        <NavLink to="/app/friends" end>
          <Users size={18} />
          Friends
          {state.snapshot.requests.filter((request) => request.direction === "incoming").length >
            0 && (
            <span className="nav-count">
              {state.snapshot.requests.filter((request) => request.direction === "incoming").length}
            </span>
          )}
        </NavLink>
        <NavLink to="/app/friends/incoming">
          <UserRoundPlus size={18} />
          Requests
        </NavLink>
      </nav>
      <div className="sidebar-section-heading">
        <span>Direct messages</span>
        <NavLink aria-label="Find someone" to="/app/friends/add">
          <Plus size={15} />
        </NavLink>
      </div>
      <nav className="conversation-nav" aria-label="Direct messages">
        {state.snapshot.conversations.map((conversation) => (
          <NavLink key={conversation.id} to={`/app/dm/${conversation.id}`}>
            <Avatar size="small" user={conversation.participant} />
            <span className="conversation-nav__text">
              <strong>{conversation.participant.displayName}</strong>
              <small>
                {conversation.participant.customStatus ?? conversation.participant.status}
              </small>
            </span>
            {conversation.unreadCount > 0 && (
              <span className="nav-count">{conversation.unreadCount}</span>
            )}
            <MentionCount scopeId={conversation.id} unreadCount={conversation.unreadCount} />
          </NavLink>
        ))}
      </nav>
    </>
  );
}

function ServerSidebar({ server }: { server: CommunityServer }) {
  return (
    <>
      <header className="sidebar-title">
        <span>{server.name}</span>
      </header>
      <ServerManagement key={server.id} server={server} />
      <div className="sidebar-section-heading">
        <span>Text channels</span>
      </div>
      <nav className="channel-nav" aria-label={`${server.name} channels`}>
        {server.channels
          .filter((channel) => channel.kind === "text")
          .map((channel) => (
            <NavLink key={channel.id} to={`/app/server/${server.id}/${channel.id}`}>
              <Hash size={18} />
              <span>{channel.name}</span>
              {channel.unreadCount > 0 && <span className="nav-count">{channel.unreadCount}</span>}
              <MentionCount scopeId={channel.id} unreadCount={channel.unreadCount} />
            </NavLink>
          ))}
      </nav>
      <div className="sidebar-section-heading">
        <span>Voice rooms</span>
      </div>
      <nav className="channel-nav" aria-label={`${server.name} voice rooms`}>
        {server.channels
          .filter((channel) => channel.kind === "voice")
          .map((channel) => (
            <NavLink key={channel.id} to={`/app/server/${server.id}/${channel.id}`}>
              <Volume2 size={18} />
              <span>{channel.name}</span>
            </NavLink>
          ))}
      </nav>
    </>
  );
}

function SettingsSidebar() {
  return (
    <>
      <header className="sidebar-title">
        <span>Settings</span>
      </header>
      <nav className="settings-nav" aria-label="Settings sections">
        {settingsLinks.map(({ id, label, icon: Icon }) => (
          <NavLink key={id} to={`/app/settings/${id}`}>
            <Icon size={18} />
            <span>{label}</span>
          </NavLink>
        ))}
      </nav>
    </>
  );
}

function UserDock() {
  const { logout, state } = useWorkspace();
  const [expanded, setExpanded] = useState(false);
  const identity = useRef<HTMLButtonElement>(null);
  const user = state.session?.user;
  function close() {
    setExpanded(false);
  }
  if (!user) return null;
  return (
    <div className="user-dock">
      {expanded && (
        <Overlay className="user-popover" anchor={identity} label="Your profile" onClose={close}>
          <button
            aria-label="Close your profile"
            className="profile-card__close"
            onClick={close}
            type="button"
          >
            <X size={16} />
          </button>
          <Avatar size="large" user={user} />
          <h2>{user.displayName}</h2>
          <p>@{user.username}</p>
          <div className="user-popover__bio">{user.bio}</div>
          <button className="button button--quiet" onClick={() => void logout()}>
            <LogOut size={17} />
            Sign out
          </button>
        </Overlay>
      )}
      <button
        className="user-dock__identity"
        aria-expanded={expanded}
        aria-haspopup="dialog"
        onClick={() => setExpanded((value) => !value)}
        ref={identity}
        type="button"
      >
        <Avatar size="small" user={user} />
        <span className="user-dock__copy">
          <strong>{user.displayName}</strong>
          <small>{user.customStatus ?? "Online"}</small>
        </span>
      </button>
    </div>
  );
}

function ConnectionBanner() {
  const { state } = useWorkspace();
  const services = useServices();
  if (state.connection === "connected" || state.connection === "idle") return null;
  const copy =
    state.connection === "reconnecting"
      ? "Connection interrupted. Rejoining your conversations…"
      : state.connection === "offline"
        ? "You are offline. Messages will wait until you reconnect."
        : state.connection === "failed"
          ? "Could not reconnect. Check your network and try again."
          : "Connecting securely…";
  return (
    <div className={`connection-banner connection-banner--${state.connection}`} role="status">
      <span>{copy}</span>
      {(state.connection === "failed" || state.connection === "offline") && (
        <button onClick={() => void services.realtime.connect()} type="button">
          Reconnect
        </button>
      )}
    </div>
  );
}

function RouteFallback() {
  return (
    <main className="route-fallback" id="main-content">
      <span className="loading-orbit" aria-hidden="true" />
      <p role="status">Preparing this space…</p>
    </main>
  );
}

function IncomingCallDialog() {
  const { acceptIncomingCall, declineIncomingCall, state } = useWorkspace();
  const navigate = useNavigate();
  const [accepting, setAccepting] = useState(false);
  const call = state.incomingCall;
  if (!call) return null;

  async function accept() {
    setAccepting(true);
    try {
      const conversationId = await acceptIncomingCall();
      if (conversationId) await navigate(`/app/dm/${conversationId}`);
    } finally {
      setAccepting(false);
    }
  }

  return (
    <Dialog
      title={`${call.caller.displayName} is calling`}
      description="Private voice call"
      onClose={declineIncomingCall}
    >
      <div className="incoming-call-profile">
        <Avatar size="large" user={call.caller} />
        <div>
          <strong>{call.caller.displayName}</strong>
          <span>@{call.caller.username}</span>
        </div>
      </div>
      <div className="dialog-actions">
        <button
          className="button button--quiet"
          disabled={accepting}
          onClick={declineIncomingCall}
          type="button"
        >
          <PhoneOff size={17} />
          Decline
        </button>
        <button
          className="button button--primary"
          disabled={accepting}
          onClick={() => void accept()}
          type="button"
        >
          <PhoneIncoming size={17} />
          {accepting ? "Connecting…" : "Accept"}
        </button>
      </div>
    </Dialog>
  );
}

export function WorkspaceShell() {
  const [serverDialog, setServerDialog] = useState<ServerDialogMode>(null);
  const [sidebarPath, setSidebarPath] = useState<string | null>(null);
  const location = useLocation();
  const { state } = useWorkspace();
  const serverMatch = /\/app\/server\/([^/]+)/.exec(location.pathname);
  const selectedServer = state.snapshot.servers.find((server) => server.id === serverMatch?.[1]);
  const settings = location.pathname.startsWith("/app/settings");
  const sidebarOpen = sidebarPath === location.pathname;

  return (
    <div className="workspace-shell">
      <PrimaryRail onAdd={() => setServerDialog("choose")} />
      <button
        aria-controls="workspace-secondary-sidebar"
        aria-expanded={sidebarOpen}
        aria-label={sidebarOpen ? "Close navigation panel" : "Open navigation panel"}
        className="compact-sidebar-toggle"
        onClick={() =>
          setSidebarPath((path) => (path === location.pathname ? null : location.pathname))
        }
        type="button"
      >
        <PanelLeft size={19} />
      </button>
      {sidebarOpen && (
        <button
          aria-label="Close navigation panel"
          className="compact-sidebar-scrim"
          onClick={() => setSidebarPath(null)}
          type="button"
        />
      )}
      <aside
        className={`secondary-sidebar ${sidebarOpen ? "is-open" : ""}`}
        id="workspace-secondary-sidebar"
      >
        <div className="secondary-sidebar__content">
          {settings ? (
            <SettingsSidebar />
          ) : selectedServer ? (
            <ServerSidebar server={selectedServer} />
          ) : (
            <HomeSidebar />
          )}
        </div>
        <UserDock />
      </aside>
      <div className="workspace-main">
        <ConnectionBanner />
        <Suspense fallback={<RouteFallback />}>
          <Routes>
            <Route path="friends/:tab?" element={<FriendsView />} />
            <Route path="dm/:scopeId" element={<ConversationView kind="dm" />} />
            <Route path="server/:serverId/:scopeId?" element={<ConversationView kind="server" />} />
            <Route path="settings/:section?" element={<SettingsView />} />
            <Route path="*" element={<Navigate replace to="friends" />} />
          </Routes>
        </Suspense>
      </div>
      {serverDialog && <ServerDialog mode={serverDialog} onClose={() => setServerDialog(null)} />}
      <IncomingCallDialog />
    </div>
  );
}
