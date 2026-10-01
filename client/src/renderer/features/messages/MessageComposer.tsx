import { FileUp, Mic, Paperclip, Send, Smile, Trash2, X } from "lucide-react";
import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type ClipboardEvent,
  type DragEvent,
  type KeyboardEvent,
} from "react";

import type { Attachment } from "../../domain/models";
import { useServices } from "../../services/context";
import type { UploadRequest } from "../../services/ports";
import { useWorkspace } from "../../state/workspace";
import { formatBytes } from "../../utils/format";
import { VoiceRecorder } from "../voice-messages/VoiceRecorder";
import { messageDraftStore, MESSAGE_DRAFT_MAX_LENGTH } from "./draft-store";
import { TypingThrottle } from "./typing-throttle";

const browserTypingScheduler = {
  now: () => Date.now(),
  setTimeout: (callback: () => void, delay: number) => window.setTimeout(callback, delay),
  clearTimeout: (handle: unknown) => window.clearTimeout(handle as number),
};

interface MessageComposerProps {
  scopeId: string;
  label: string;
  canSend: boolean;
  canAttach: boolean;
  slowmodeSeconds?: number;
  disabledReason?: string;
}

export function MessageComposer({
  scopeId,
  label,
  canSend,
  canAttach,
  slowmodeSeconds,
  disabledReason,
}: MessageComposerProps) {
  const services = useServices();
  const { cancelUpload, queueUpload, retryUpload, sendMessage, setReply, state } = useWorkspace();
  const accountId = state.session?.user.id ?? "";
  const draftKey = JSON.stringify([accountId, scopeId]);
  const activeDraftKey = useRef(draftKey);
  const [text, setText] = useState(() => messageDraftStore.get(accountId, scopeId));
  const [sending, setSending] = useState(false);
  const [sendError, setSendError] = useState(false);
  const [draftStorageError, setDraftStorageError] = useState(() =>
    messageDraftStore.hasPersistenceError(),
  );
  const [attachments, setAttachments] = useState<Attachment[]>([]);
  const [dragging, setDragging] = useState(false);
  const [recording, setRecording] = useState(false);
  const [emojiOpen, setEmojiOpen] = useState(false);
  const [clock, setClock] = useState(() => performance.now());
  const textarea = useRef<HTMLTextAreaElement>(null);
  const wait = state.slowmodeWaits[scopeId];
  const activeWait =
    wait &&
    (wait.intervalSeconds === undefined ||
      slowmodeSeconds === undefined ||
      wait.intervalSeconds === slowmodeSeconds)
      ? wait
      : undefined;
  const remainingSeconds = activeWait
    ? Math.max(0, Math.ceil((activeWait.deadline - Math.max(clock, activeWait.receivedAt)) / 1000))
    : 0;
  const typing = useMemo(
    () =>
      new TypingThrottle(
        (active) => void services.realtime.sendTyping(scopeId, active),
        browserTypingScheduler,
      ),
    [scopeId, services],
  );

  useEffect(() => () => typing.stop(), [typing]);
  useEffect(
    () => () => {
      if (activeDraftKey.current === draftKey) activeDraftKey.current = "";
    },
    [draftKey],
  );
  useEffect(() => {
    if (!activeWait) return;
    const firstTick = window.setTimeout(() => setClock(performance.now()), 0);
    const timer = window.setInterval(() => setClock(performance.now()), 250);
    return () => {
      window.clearTimeout(firstTick);
      window.clearInterval(timer);
    };
  }, [activeWait]);

  async function uploadMetadata(
    files: Array<Omit<UploadRequest, "purpose" | "contentType"> & { type: string }>,
  ) {
    for (const file of files) {
      const attachment = await queueUpload({
        name: file.name,
        size: file.size,
        contentType: file.type || "application/octet-stream",
        purpose: "attachment",
        targetId: scopeId,
        ...(file.source ? { source: file.source } : {}),
      });
      if (attachment) setAttachments((current) => [...current, attachment]);
    }
  }

  async function pickFiles() {
    const files = await services.platform.pickFiles({
      multiple: true,
      purpose: "attachment",
      accept: [],
    });
    await uploadMetadata(
      files.map((file) => ({
        name: file.name,
        size: file.size,
        type: file.type,
        source: { kind: "native-handle" as const, handleId: file.id },
      })),
    );
  }

  async function submit() {
    const content = text.trim();
    if ((!content && attachments.length === 0) || !canSend || sending || remainingSeconds > 0)
      return;
    const submittedDraftKey = draftKey;
    setSending(true);
    setSendError(false);
    typing.stop();
    let result: "sent" | "failed" | "slowmode";
    try {
      result = await sendMessage(
        scopeId,
        content,
        attachments.map((attachment) => attachment.id),
      );
    } catch {
      result = "failed";
    }
    if (activeDraftKey.current !== submittedDraftKey) return;
    setSending(false);
    if (result === "sent") {
      setText("");
      setDraftStorageError(!messageDraftStore.clear(accountId, scopeId));
      setAttachments([]);
    } else if (result === "failed") setSendError(true);
    textarea.current?.focus();
  }

  function clearDraft() {
    setText("");
    setDraftStorageError(!messageDraftStore.clear(accountId, scopeId));
    setSendError(false);
    typing.stop();
    textarea.current?.focus();
  }

  function updateDraft(value: string) {
    const bounded = value.slice(0, MESSAGE_DRAFT_MAX_LENGTH);
    setText(bounded);
    setDraftStorageError(!messageDraftStore.set(accountId, scopeId, bounded));
  }

  function keyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      void submit();
    }
  }

  function drop(event: DragEvent<HTMLDivElement>) {
    event.preventDefault();
    setDragging(false);
    if (!canAttach) return;
    void uploadMetadata(
      [...event.dataTransfer.files].map((file) => ({
        name: file.name,
        size: file.size,
        type: file.type,
        source: { kind: "blob" as const, blob: file },
      })),
    );
  }

  function paste(event: ClipboardEvent<HTMLTextAreaElement>) {
    const files = [...event.clipboardData.files];
    if (files.length > 0 && canAttach) {
      event.preventDefault();
      void uploadMetadata(
        files.map((file) => ({
          name: file.name,
          size: file.size,
          type: file.type,
          source: { kind: "blob" as const, blob: file },
        })),
      );
    }
  }

  const activeUploads = state.uploads.filter(
    (upload) => upload.status === "uploading" || upload.status === "failed",
  );

  if (!canSend)
    return (
      <div className="composer-disabled" role="note">
        {disabledReason ?? "You can read this channel, but your role cannot send messages here."}
      </div>
    );

  return (
    <div
      className={`composer-area ${dragging ? "is-dragging" : ""}`}
      onDragEnter={(event) => {
        event.preventDefault();
        if (canAttach) setDragging(true);
      }}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node)) setDragging(false);
      }}
      onDragOver={(event) => event.preventDefault()}
      onDrop={drop}
    >
      {dragging && (
        <div className="drop-overlay">
          <FileUp size={28} />
          <strong>Drop to add to your message</strong>
          <span>Files stay in the queue until you send.</span>
        </div>
      )}
      {state.replyTo?.scopeId === scopeId && (
        <div className="reply-preview">
          <span>
            Replying to <strong>{state.replyTo.author.displayName}</strong>
            <small>{(state.replyTo.content || "Attachment").slice(0, 160)}</small>
          </span>
          <button aria-label="Cancel reply" onClick={() => setReply(null)} type="button">
            <X size={17} />
          </button>
        </div>
      )}
      {(attachments.length > 0 || activeUploads.length > 0) && (
        <div className="attachment-preview-list" aria-label="Attachment upload queue">
          {attachments.map((attachment) => (
            <div className="attachment-preview" key={attachment.id}>
              <Paperclip size={16} />
              <span>
                <strong>{attachment.filename}</strong>
                <small>{formatBytes(attachment.size)} · Ready</small>
              </span>
              <button
                aria-label={`Remove ${attachment.filename}`}
                onClick={() =>
                  setAttachments((items) => items.filter((item) => item.id !== attachment.id))
                }
                type="button"
              >
                <X size={15} />
              </button>
            </div>
          ))}
          {activeUploads.map((upload) => (
            <div
              className={`attachment-preview attachment-preview--${upload.status}`}
              key={upload.id}
            >
              <Paperclip size={16} />
              <span>
                <strong>{upload.name}</strong>
                <small>
                  {upload.status === "failed"
                    ? upload.error
                    : `Uploading ${Math.round(upload.progress * 100)}%`}
                </small>
                {upload.status === "uploading" && (
                  <progress
                    aria-label={`${upload.name} upload progress`}
                    max={1}
                    value={upload.progress}
                  />
                )}
              </span>
              {upload.status === "failed" && (
                <button
                  aria-label={`Retry ${upload.name}`}
                  className="upload-retry"
                  onClick={() => {
                    void retryUpload(upload.id).then((attachment) => {
                      if (attachment) setAttachments((items) => [...items, attachment]);
                    });
                  }}
                  type="button"
                >
                  Retry
                </button>
              )}
              <button
                aria-label={`${upload.status === "failed" ? "Dismiss" : "Cancel"} ${upload.name}`}
                onClick={() => cancelUpload(upload.id)}
                type="button"
              >
                <X size={15} />
              </button>
            </div>
          ))}
        </div>
      )}
      {recording ? (
        <VoiceRecorder onClose={() => setRecording(false)} scopeId={scopeId} />
      ) : (
        <div className="composer-box">
          <button
            className="composer-action"
            aria-label="Add attachment"
            disabled={!canAttach}
            onClick={() => void pickFiles()}
            type="button"
          >
            <Paperclip size={19} />
          </button>
          <label className="sr-only" htmlFor={`composer-${scopeId}`}>
            Message {label}
          </label>
          <textarea
            maxLength={MESSAGE_DRAFT_MAX_LENGTH}
            id={`composer-${scopeId}`}
            onChange={(event) => {
              updateDraft(event.currentTarget.value);
              typing.input();
            }}
            onKeyDown={keyDown}
            onPaste={paste}
            placeholder={`Message ${label}`}
            ref={textarea}
            rows={1}
            disabled={sending}
            value={text}
          />
          <button
            aria-controls={`emoji-picker-${scopeId}`}
            aria-expanded={emojiOpen}
            className="composer-action"
            aria-label="Add emoji"
            onClick={() => setEmojiOpen((open) => !open)}
            type="button"
          >
            <Smile size={19} />
          </button>
          {emojiOpen && (
            <div
              aria-label="Emoji picker"
              className="emoji-picker"
              id={`emoji-picker-${scopeId}`}
              role="group"
            >
              {["✨", "🌿", "💫", "👍", "❤️", "🎉"].map((emoji) => (
                <button
                  aria-label={`Insert ${emoji}`}
                  key={emoji}
                  onClick={() => {
                    setText((value) => {
                      const updated = `${value}${emoji}`.slice(0, MESSAGE_DRAFT_MAX_LENGTH);
                      setDraftStorageError(!messageDraftStore.set(accountId, scopeId, updated));
                      return updated;
                    });
                    setEmojiOpen(false);
                    textarea.current?.focus();
                  }}
                  type="button"
                >
                  {emoji}
                </button>
              ))}
            </div>
          )}
          <button
            className="composer-action"
            aria-label="Record voice message"
            onClick={() => setRecording(true)}
            type="button"
          >
            <Mic size={19} />
          </button>
          {text.length > 0 && (
            <button
              className="composer-action"
              aria-label="Clear draft"
              onClick={clearDraft}
              title="Clear draft"
              type="button"
            >
              <Trash2 size={18} />
            </button>
          )}
          <button
            className="composer-send"
            aria-label="Send message"
            disabled={sending || remainingSeconds > 0 || (!text.trim() && attachments.length === 0)}
            onClick={() => void submit()}
            type="button"
          >
            <Send size={18} />
          </button>
        </div>
      )}
      {(state.typingUsers[scopeId]?.length ?? 0) > 0 && (
        <div className="typing-indicator" role="status">
          <span aria-hidden="true">
            <i />
            <i />
            <i />
          </span>
          Someone is typing…
        </div>
      )}
      {sendError && (
        <p role="alert">Message could not be sent. Your draft and reply are preserved.</p>
      )}
      {draftStorageError && (
        <p role="status">
          Device draft storage failed. Drafts may not survive a restart, and an older saved draft
          could reappear.
        </p>
      )}
      {remainingSeconds > 0 && (
        <p className="composer-slowmode" role="status" aria-label="Slowmode">
          Slowmode: wait {remainingSeconds} {remainingSeconds === 1 ? "second" : "seconds"} before
          sending again.
        </p>
      )}
      <small className="composer-hint">Enter to send · Shift+Enter for a new line</small>
    </div>
  );
}
