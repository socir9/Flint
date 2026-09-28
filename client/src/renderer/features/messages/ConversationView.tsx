import { AtSign, Hash, Phone, Search, Users } from "lucide-react";
import { lazy, Suspense, useEffect, useState } from "react";
import { useParams, useSearchParams } from "react-router-dom";

import { Avatar } from "../../components/Avatar";
import type { Channel } from "../../domain/models";
import { unreadMentions } from "../../domain/notifications";
import { useWorkspace } from "../../state/workspace";
import { MessageSearchPanel } from "../search/MessageSearchPanel";
import { MemberPanel } from "../servers/MemberPanel";
import { MessageComposer } from "./MessageComposer";
import { MessageTimeline } from "./MessageTimeline";

const CallView = lazy(() =>
  import("../calls/CallView").then(({ CallView: view }) => ({ default: view })),
);

export function ConversationView({ kind }: { kind: "dm" | "server" }) {
  const { scopeId = "", serverId } = useParams();
  const [searchParams, setSearchParams] = useSearchParams();
  const { endDirectCall, loadEarlier, markRead, startDirectCall, state } = useWorkspace();
  const [membersOpen, setMembersOpen] = useState(kind === "server");
  const [searchOpen, setSearchOpen] = useState(false);
  const [missingTarget, setMissingTarget] = useState<string | null>(null);
  const [focused, setFocused] = useState(() => document.hasFocus());
  useEffect(() => {
    const update = () => setFocused(document.hasFocus() && document.visibilityState === "visible");
    window.addEventListener("focus", update);
    window.addEventListener("blur", update);
    document.addEventListener("visibilitychange", update);
    return () => {
      window.removeEventListener("focus", update);
      window.removeEventListener("blur", update);
      document.removeEventListener("visibilitychange", update);
    };
  }, []);
  const conversation = state.snapshot.conversations.find((item) => item.id === scopeId);
  const server = state.snapshot.servers.find((item) => item.id === serverId);
  const channel = server?.channels.find((item) => item.id === scopeId);

  const title = conversation?.participant.displayName ?? channel?.name ?? "Conversation";
  const subtitle = conversation?.participant.customStatus ?? channel?.topic;
  const messages = state.snapshot.messagesByScope[scopeId] ?? [];
  const unreadCount = conversation?.unreadCount ?? channel?.unreadCount ?? 0;
  const unreadMarker = state.unreadMarkers[scopeId] ?? unreadCount;
  const firstMention = state.session
    ? unreadMentions(messages, unreadMarker, state.session.user)[0]
    : undefined;
  const lastMessageId = messages.at(-1)?.id;
  useEffect(() => {
    if (focused && channel?.kind !== "voice" && unreadCount > 0 && lastMessageId)
      void markRead(scopeId, lastMessageId);
  }, [channel?.kind, focused, lastMessageId, markRead, scopeId, unreadCount]);
  const targetId = searchParams.get("message");
  const targetKey = targetId ? `${scopeId}:${targetId}:${searchParams.get("at") ?? ""}` : "";
  const targetLoaded = Boolean(targetId && messages.some((message) => message.id === targetId));
  useEffect(() => {
    if (!targetKey || targetLoaded) return;
    let cancelled = false;
    void (async () => {
      // Bounded walk back through history for a search result outside the loaded window.
      for (let page = 0; page < 20 && !cancelled; page += 1) {
        const more = await loadEarlier(scopeId).catch(() => false);
        if (!more) break;
      }
      if (!cancelled) setMissingTarget(targetKey);
    })();
    return () => {
      cancelled = true;
    };
  }, [loadEarlier, scopeId, targetKey, targetLoaded]);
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
  const targetMessage =
    targetKey && !targetLoaded ? (missingTarget === targetKey ? "missing" : "loading") : null;
  const timeoutUntil = server?.capabilities?.timeout_until;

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
          {firstMention && (
            <button
              className="icon-button"
              aria-label="Jump to first unread mention"
              title="Jump to first unread mention"
              type="button"
              onClick={() =>
                setSearchParams({ message: firstMention.id, at: globalThis.crypto.randomUUID() })
              }
            >
              <AtSign size={18} />
            </button>
          )}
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
        <MessageSearchPanel
          currentScope={
            conversation
              ? { kind: "conversation", id: conversation.id }
              : channel
                ? { kind: "channel", id: channel.id }
                : undefined
          }
          onClose={() => setSearchOpen(false)}
        />
      )}
      {targetMessage === "loading" && (
        <p className="target-status" role="status">
          Loading the selected message…
        </p>
      )}
      {targetMessage === "missing" && (
        <p className="target-status" role="alert">
          The selected message is no longer available.
        </p>
      )}
      <div className="conversation-layout">
        <div className="conversation-center">
          {messages.length > 0 ? (
            <MessageTimeline
              messages={messages}
              scopeId={scopeId}
              {...(targetId && targetLoaded
                ? { target: { messageId: targetId, key: targetKey } }
                : {})}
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
            canSend={permissions.sendMessages && !timeoutUntil}
            {...(channel?.slowmodeSeconds === undefined
              ? {}
              : { slowmodeSeconds: channel.slowmodeSeconds })}
            {...(timeoutUntil
              ? {
                  disabledReason: `You are timed out in this server until ${new Date(
                    timeoutUntil,
                  ).toLocaleString()}. You can still read messages.`,
                }
              : {})}
            label={conversation ? title : `#${title}`}
            scopeId={scopeId}
          />
        </div>
        {membersOpen && (
          <MemberPanel
            label={server ? `${server.name} members` : "Conversation details"}
            members={members}
            {...(server ? { server } : {})}
          />
        )}
      </div>
    </main>
  );
}
