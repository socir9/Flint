import type { UserProfile } from "../domain/models";

interface AvatarProps {
  user: UserProfile;
  size?: "small" | "medium" | "large";
  showPresence?: boolean;
}

export function Avatar({ user, size = "medium", showPresence = true }: AvatarProps) {
  return (
    <span className={`profile-avatar profile-avatar--${size}`} aria-hidden="true">
      {user.avatarUrl ? <img alt="" src={user.avatarUrl} /> : user.initials}
      {showPresence && <span className={`presence-dot presence-dot--${user.status}`} />}
    </span>
  );
}
