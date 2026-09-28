import { useState, type FormEvent } from "react";

import { Dialog } from "../../components/Dialog";

export type ModerationKind = "kick" | "ban" | "unban" | "timeout" | "untimeout" | "delete-message";

export interface ModerationInput {
  reason?: string;
  durationSeconds?: number;
}

export const TIMEOUT_DURATIONS = [
  [60, "1 minute"],
  [300, "5 minutes"],
  [600, "10 minutes"],
  [3600, "1 hour"],
  [86_400, "1 day"],
  [604_800, "1 week"],
] as const;

const COPY: Record<
  ModerationKind,
  { title: string; description: string; confirm: string; busy: string; reason: boolean }
> = {
  kick: {
    title: "Kick",
    description: "They lose access to this server now and can only return with a new invitation.",
    confirm: "Kick member",
    busy: "Kicking…",
    reason: true,
  },
  ban: {
    title: "Ban",
    description: "They lose access now and cannot rejoin through any invitation while banned.",
    confirm: "Ban member",
    busy: "Banning…",
    reason: true,
  },
  unban: {
    title: "Unban",
    description:
      "They may rejoin with a valid invitation. Membership is not restored automatically.",
    confirm: "Unban member",
    busy: "Unbanning…",
    reason: true,
  },
  timeout: {
    title: "Time out",
    description: "They can still read, but cannot send, react or join voice until it ends.",
    confirm: "Time out member",
    busy: "Applying timeout…",
    reason: true,
  },
  untimeout: {
    title: "Remove timeout for",
    description: "Their normal permissions return immediately.",
    confirm: "Remove timeout",
    busy: "Removing timeout…",
    reason: true,
  },
  "delete-message": {
    title: "Delete message from",
    description: "The message is removed for everyone. Attachments follow the retention policy.",
    confirm: "Delete message",
    busy: "Deleting…",
    reason: true,
  },
};

export function ModerationDialog({
  kind,
  targetName,
  onClose,
  onConfirm,
}: {
  kind: ModerationKind;
  targetName: string;
  onClose: () => void;
  onConfirm: (input: ModerationInput) => Promise<void>;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const copy = COPY[kind];

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy) return;
    const data = new FormData(event.currentTarget);
    const reasonValue = data.get("reason");
    const reason = typeof reasonValue === "string" ? reasonValue.trim() : "";
    setBusy(true);
    setError("");
    try {
      await onConfirm({
        ...(reason ? { reason } : {}),
        ...(kind === "timeout" ? { durationSeconds: Number(data.get("duration")) } : {}),
      });
      onClose();
    } catch (reasonError) {
      setError(
        reasonError instanceof Error && reasonError.message
          ? reasonError.message
          : "The moderation action failed. Try again.",
      );
      setBusy(false);
    }
  }

  return (
    <Dialog
      title={`${copy.title} ${targetName}`}
      description={copy.description}
      onClose={() => {
        if (!busy) onClose();
      }}
    >
      <form className="dialog-form" onSubmit={(event) => void submit(event)}>
        {kind === "timeout" && (
          <label className="form-field">
            Duration
            <select defaultValue="600" disabled={busy} name="duration">
              {TIMEOUT_DURATIONS.map(([seconds, label]) => (
                <option key={seconds} value={seconds}>
                  {label}
                </option>
              ))}
            </select>
          </label>
        )}
        {copy.reason && (
          <label className="form-field">
            Reason (optional)
            <textarea disabled={busy} maxLength={512} name="reason" rows={3} />
            <small>Recorded for moderators. It is not shown to the member.</small>
          </label>
        )}
        {error && <p role="alert">{error}</p>}
        {busy && (
          <p className="sr-only" role="status">
            {copy.busy}
          </p>
        )}
        <div className="dialog-actions">
          <button className="button button--quiet" disabled={busy} onClick={onClose} type="button">
            Cancel
          </button>
          <button className="button button--danger" disabled={busy} type="submit">
            {busy ? copy.busy : copy.confirm}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
