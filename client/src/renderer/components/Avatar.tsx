import { useEffect, useState } from "react";
import type { UserProfile } from "../domain/models";
import { useServices } from "../services/context";

interface AvatarProps {
  user: UserProfile;
  size?: "small" | "medium" | "large";
  showPresence?: boolean;
}

function AvatarImage({ src, initials }: { src: string; initials: string }) {
  const [state, setState] = useState<"loading" | "ready" | "failed">("loading");
  return (
    <>
      {state !== "ready" && initials}
      {state !== "failed" && (
        <img
          alt=""
          src={src}
          style={state === "loading" ? { opacity: 0, position: "absolute" } : undefined}
          onLoad={() => setState("ready")}
          onError={() => setState("failed")}
        />
      )}
    </>
  );
}

function StoredAvatar({ id, initials }: { id: string; initials: string }) {
  const { uploads } = useServices();
  const [source, setSource] = useState<string | null>(null);
  useEffect(() => {
    let disposed = false;
    let url: string | null = null;
    void uploads
      .download(id)
      .then((bytes) => {
        if (disposed) return;
        url = URL.createObjectURL(new Blob([bytes.slice().buffer]));
        setSource(url);
      })
      .catch(() => {
        /* Initials remain visible when authorized media is unavailable. */
      });
    return () => {
      disposed = true;
      if (url) URL.revokeObjectURL(url);
    };
  }, [id, uploads]);
  return source ? <AvatarImage key={source} src={source} initials={initials} /> : initials;
}

export function Avatar({ user, size = "medium", showPresence = true }: AvatarProps) {
  return (
    <span className={`profile-avatar profile-avatar--${size}`} aria-hidden="true">
      {user.avatarStorageId ? (
        <StoredAvatar
          key={user.avatarStorageId}
          id={user.avatarStorageId}
          initials={user.initials}
        />
      ) : user.avatarUrl ? (
        <AvatarImage key={user.avatarUrl} src={user.avatarUrl} initials={user.initials} />
      ) : (
        user.initials
      )}
      {showPresence && <span className={`presence-dot presence-dot--${user.status}`} />}
    </span>
  );
}
