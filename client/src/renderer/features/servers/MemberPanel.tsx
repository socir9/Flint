import { Overlay } from "../../components/Overlay";
import { useVirtualizer } from "@tanstack/react-virtual";
import { BellOff, Clock } from "lucide-react";
import { useRef, useState } from "react";
import { useNavigate } from "react-router-dom";

import { Avatar } from "../../components/Avatar";
import type { CommunityServer, UserProfile } from "../../domain/models";
import { useServices } from "../../services/context";
import { useUiStore } from "../../state/ui";
import { useWorkspace } from "../../state/workspace";
import { ModerationDialog, type ModerationInput, type ModerationKind } from "./ModerationDialog";
import { memberModeration } from "./moderation";

const SUCCESS: Record<Exclude<ModerationKind, "delete-message" | "unban">, string> = {
  kick: "was kicked from the server.",
  ban: "was banned from the server.",
  timeout: "was timed out.",
  untimeout: "is no longer timed out.",
};

export function MemberPanel({
  members,
  label,
  server,
}: {
  members: UserProfile[];
  label: string;
  server?: CommunityServer;
}) {
  const [profileId, setProfileId] = useState<string | null>(null);
  const [moderation, setModeration] = useState<{
    kind: Exclude<ModerationKind, "delete-message" | "unban">;
    member: UserProfile;
    memberId: string;
  } | null>(null);
  const profile = members.find((member) => member.id === profileId) ?? null;
  const scroll = useRef<HTMLDivElement>(null);
  const profileTrigger = useRef<HTMLButtonElement | null>(null);
  const navigate = useNavigate();
  const services = useServices();
  const announce = useUiStore((store) => store.announce);
  const { openConversation, refreshServers, state } = useWorkspace();
  const viewerId = state.session?.user.id;
  const timeouts = new Map(
    (server?.memberships ?? [])
      .filter((membership) => membership.timeoutUntil)
      .map((membership) => [membership.userId, membership.timeoutUntil!]),
  );
  const profileModeration = profile ? memberModeration(server, viewerId, profile.id) : null;
  // TanStack Virtual deliberately returns mutable measurement functions.
  // eslint-disable-next-line react-hooks/incompatible-library
  const virtualizer = useVirtualizer({
    count: members.length,
    getScrollElement: () => scroll.current,
    estimateSize: () => 48,
    getItemKey: (index) => members[index]?.id ?? index,
    overscan: 6,
    initialRect: { width: 230, height: 650 },
  });

  function closeProfile() {
    setProfileId(null);
  }

  async function messageProfile() {
    if (!profile) return;
    const conversation = await openConversation(profile.id);
    closeProfile();
    void navigate(`/app/dm/${conversation.id}`);
  }

  function startModeration(kind: Exclude<ModerationKind, "delete-message" | "unban">) {
    if (!profile || !profileModeration) return;
    setModeration({ kind, member: profile, memberId: profileModeration.membership.memberId });
    closeProfile();
  }

  async function confirmModeration(input: ModerationInput) {
    if (!server || !moderation) return;
    const { kind, memberId, member } = moderation;
    if (kind === "kick") await services.servers.kickMember(server.id, memberId, input.reason);
    else if (kind === "ban") await services.servers.banMember(server.id, memberId, input.reason);
    else if (kind === "timeout")
      await services.servers.timeoutMember(
        server.id,
        memberId,
        input.durationSeconds ?? 600,
        input.reason,
      );
    else await services.servers.removeMemberTimeout(server.id, memberId, input.reason);
    announce(`${member.displayName} ${SUCCESS[kind]}`);
    await refreshServers().catch(() => undefined);
  }

  return (
    <aside className="member-panel" aria-label={label}>
      <header>
        <span>Members — {members.length}</span>
      </header>
      <div className="member-panel__scroll" ref={scroll}>
        <ul style={{ height: `${virtualizer.getTotalSize()}px` }}>
          {virtualizer.getVirtualItems().map((row) => {
            const member = members[row.index];
            if (!member) return null;
            return (
              <li
                data-index={row.index}
                key={member.id}
                ref={virtualizer.measureElement}
                style={{ transform: `translateY(${row.start}px)` }}
              >
                <button
                  aria-expanded={profile?.id === member.id}
                  aria-haspopup="dialog"
                  onClick={(event) => {
                    profileTrigger.current = event.currentTarget;
                    setProfileId(member.id);
                  }}
                  type="button"
                >
                  <Avatar size="small" user={member} />
                  <span className="member-panel__identity">
                    <strong>{member.displayName}</strong>
                    <small>{member.customStatus ?? member.status}</small>
                  </span>
                  {member.status === "busy" && <BellOff size={13} aria-label="Do not disturb" />}
                  {timeouts.has(member.id) && (
                    <Clock
                      size={13}
                      aria-label={`Timed out until ${new Date(
                        timeouts.get(member.id)!,
                      ).toLocaleString()}`}
                    />
                  )}
                </button>
              </li>
            );
          })}
        </ul>
      </div>
      {profile && (
        <Overlay
          className="profile-card"
          anchor={profileTrigger}
          label={`${profile.displayName} profile`}
          onClose={closeProfile}
        >
          <button
            className="profile-card__close"
            aria-label="Close profile"
            onClick={closeProfile}
            type="button"
          >
            ×
          </button>
          <div className="profile-card__banner" />
          <Avatar size="large" user={profile} />
          <h2>{profile.displayName}</h2>
          <p>@{profile.username}</p>
          <div>
            <strong>About</strong>
            <p>{profile.bio}</p>
          </div>
          <div>
            <strong>Status</strong>
            <p>{profile.customStatus ?? profile.status}</p>
          </div>
          <button
            className="button button--primary"
            onClick={() => void messageProfile()}
            type="button"
          >
            Message
          </button>
          {profileModeration && (
            <div className="profile-card__moderation" role="group" aria-label="Moderation">
              {profileModeration.timeout &&
                (profileModeration.membership.timeoutUntil ? (
                  <button
                    className="button button--quiet"
                    onClick={() => startModeration("untimeout")}
                    type="button"
                  >
                    Remove timeout
                  </button>
                ) : (
                  <button
                    className="button button--quiet"
                    onClick={() => startModeration("timeout")}
                    type="button"
                  >
                    Time out
                  </button>
                ))}
              {profileModeration.kick && (
                <button
                  className="button button--danger"
                  onClick={() => startModeration("kick")}
                  type="button"
                >
                  Kick
                </button>
              )}
              {profileModeration.ban && (
                <button
                  className="button button--danger"
                  onClick={() => startModeration("ban")}
                  type="button"
                >
                  Ban
                </button>
              )}
            </div>
          )}
        </Overlay>
      )}
      {moderation && (
        <ModerationDialog
          kind={moderation.kind}
          targetName={moderation.member.displayName}
          onClose={() => setModeration(null)}
          onConfirm={confirmModeration}
        />
      )}
    </aside>
  );
}
