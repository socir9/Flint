import { Overlay } from "../../components/Overlay";
import { useVirtualizer } from "@tanstack/react-virtual";
import { BellOff } from "lucide-react";
import { useRef, useState } from "react";
import { useNavigate } from "react-router-dom";

import { Avatar } from "../../components/Avatar";
import type { UserProfile } from "../../domain/models";
import { useWorkspace } from "../../state/workspace";

export function MemberPanel({ members, label }: { members: UserProfile[]; label: string }) {
  const [profileId, setProfileId] = useState<string | null>(null);
  const profile = members.find((member) => member.id === profileId) ?? null;
  const scroll = useRef<HTMLDivElement>(null);
  const profileTrigger = useRef<HTMLButtonElement | null>(null);
  const navigate = useNavigate();
  const { openConversation } = useWorkspace();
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
        </Overlay>
      )}
    </aside>
  );
}
