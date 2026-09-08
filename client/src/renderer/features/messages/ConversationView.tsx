import { Hash, Phone, Search, Users, X } from "lucide-react";
import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { useParams } from "react-router-dom";

import { Avatar } from "../../components/Avatar";
import type { Channel } from "../../domain/models";
import { useWorkspace } from "../../state/workspace";
import { MemberPanel } from "../servers/MemberPanel";
import { MessageComposer } from "./MessageComposer";
import { MessageTimeline } from "./MessageTimeline";

const CallView = lazy(() =>
  import("../calls/CallView").then(({ CallView: view }) => ({ default: view })),
);

export function ConversationView({ kind }: { kind: "dm" | "server" }) {
  const { scopeId = "", serverId } = useParams();
  const { endDirectCall, markRead, startDirectCall, state } = useWorkspace();
  const [membersOpen, setMembersOpen] = useState(kind === "server");
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const searchInput = useRef<HTMLInputElement>(null);
  const conversation = state.snapshot.conversations.find((item) => item.id === scopeId);
  const server = state.snapshot.servers.find((item) => item.id === serverId);
  const channel = server?.channels.find((item) => item.id === scopeId);

  const title = conversation?.participant.displayName ?? channel?.name ?? "Conversation";
  const subtitle = conversation?.participant.customStatus ?? channel?.topic;
  const messages = state.snapshot.messagesByScope[scopeId] ?? [];
  const unreadCount = conversation?.unreadCount ?? channel?.unreadCount ?? 0;
  const unreadMarker = state.unreadMarkers[scopeId] ?? unreadCount;
  const lastMessageId = messages.at(-1)?.id;
  useEffect(() => {
    if (channel?.kind !== "voice" && unreadCount > 0 && lastMessageId)
      void markRead(scopeId, lastMessageId);
  }, [channel?.kind, lastMessageId, markRead, scopeId, unreadCount]);
  useEffect(() => {
    if (searchOpen) searchInput.current?.focus();
  }, [searchOpen]);
  const permissions = channel?.permissions ?? {
    viewChannel: true,
    sendMessages: true,
    attachFiles: true,
    manageMessages: false,
    connectVoice: true,
    shareVideo: true,
    shareScreen: true,
  };
  const directCallChannel: Channel | null = conversation
    ? {
        id: conversation.id,
        serverId: "direct",
        name: conversation.participant.displayName,
        kind: "voice",
        topic: `Private call with ${conversation.participant.displayName}`,
        unreadCount: 0,
        muted: false,
        permissions,
      }
    : null;
  const members =
    server?.members ?? (conversation ? [state.session!.user, conversation.participant] : []);
  const searchResults = searchQuery.trim()
    ? messages.filter((message) =>
        message.content.toLocaleLowerCase().includes(searchQuery.trim().toLocaleLowerCase()),
      )
    : [];

  if (kind === "server" && !channel)
    return (
      <main className="conversation-view" id="main-content">
        <div className="empty-state">
          <h2>{server?.name ?? "Server unavailable"}</h2>
          <p>
            {server?.capabilities?.manage_channels
              ? "Create your first channel using Create channel in the sidebar."
              : "No channels are available. Select another channel or contact a server manager."}
          </p>
        </div>
      </main>
    );

  if (channel?.kind === "voice")
    return (
      <Suspense
        fallback={
          <main className="route-fallback" id="main-content">
            <span className="loading-orbit" aria-hidden="true" />
            <p role="status">Preparing media controls…</p>
          </main>
        }
      >
        <CallView channel={channel} />
      </Suspense>
    );

  if (directCallChannel && state.activeDirectCallId === scopeId)
    return (
      <Suspense
        fallback={
          <main className="route-fallback" id="main-content">
            <span className="loading-orbit" aria-hidden="true" />
            <p role="status">Preparing private call controls…</p>
          </main>
        }
      >
        <CallView
          channel={directCallChannel}
          resourceType="direct_call"
          onLeave={() => endDirectCall(scopeId)}
        />
      </Suspense>
    );

  return (
    <main className="conversation-view" id="main-content">
      <header className="context-header conversation-header">
        <div className="context-header__title">
          {conversation ? (
            <Avatar size="small" user={conversation.participant} />
          ) : (
            <Hash size={21} />
          )}
          <span className="context-header__copy">
            <strong>{title}</strong>
            {subtitle && <small>{subtitle}</small>}
          </span>
        </div>
        <div className="context-header__actions">
          {conversation && (
            <button
              className="icon-button"
              aria-label={`Start a call with ${conversation.participant.displayName}`}
              onClick={() => void startDirectCall(conversation.id)}
              type="button"
            >
              <Phone size={18} />
            </button>
          )}
          <button
            aria-expanded={searchOpen}
            className="icon-button"
            aria-label="Search messages"
            onClick={() => setSearchOpen((open) => !open)}
            type="button"
          >
            <Search size={18} />
          </button>
          <button
            className="icon-button"
            aria-label={membersOpen ? "Hide member panel" : "Show member panel"}
            aria-pressed={membersOpen}
            onClick={() => setMembersOpen((open) => !open)}
            type="button"
          >
            <Users size={18} />
          </button>
        </div>
      </header>
      {searchOpen && (
        <section className="message-search" aria-label="Message search">
          <label className="search-box">
            <Search size={17} aria-hidden="true" />
            <span className="sr-only">Search this conversation</span>
            <input
              onChange={(event) => setSearchQuery(event.currentTarget.value)}
              placeholder="Search this conversation"
              type="search"
              value={searchQuery}
              ref={searchInput}
            />
          </label>
          <button
            aria-label="Close message search"
            className="icon-button"
            onClick={() => {
              setSearchOpen(false);
              setSearchQuery("");
            }}
            type="button"
          >
            <X size={17} />
          </button>
          {searchQuery.trim() && (
            <div className="message-search__results">
              {searchResults.length === 0 ? (
                <p>No matching messages.</p>
              ) : (
                searchResults.slice(0, 20).map((message) => (
                  <button
                    key={message.id}
                    onClick={() => {
                      document
                        .querySelector(`[data-message-id="${CSS.escape(message.id)}"]`)
                        ?.scrollIntoView({ block: "center" });
                      setSearchOpen(false);
                    }}
                    type="button"
                  >
                    <strong>{message.author.displayName}</strong>
                    <span>{message.content}</span>
                  </button>
                ))
              )}
            </div>
          )}
        </section>
      )}
      <div className="conversation-layout">
        <div className="conversation-center">
          {messages.length > 0 ? (
            <MessageTimeline
              messages={messages}
              scopeId={scopeId}
              {...(conversation?.unreadCount !== undefined || channel?.unreadCount !== undefined
                ? { unreadCount: unreadMarker }
                : {})}
            />
          ) : (
            <div className="empty-state">
              <span className="empty-state__orbit">
                <Hash />
              </span>
              <h2>This is the beginning</h2>
              <p>Start a thoughtful conversation in {title}.</p>
            </div>
          )}
          <MessageComposer
            canAttach={permissions.attachFiles}
            canSend={permissions.sendMessages}
            label={conversation ? title : `#${title}`}
            scopeId={scopeId}
          />
        </div>
        {membersOpen && (
          <MemberPanel
            label={server ? `${server.name} members` : "Conversation details"}
            members={members}
          />
        )}
      </div>
    </main>
  );
}
