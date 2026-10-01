import { ReactionPill } from "./ReactionPill";
import { Overlay } from "../../components/Overlay";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  CornerUpLeft,
  Download,
  FileText,
  MoreHorizontal,
  Pin,
  Pencil,
  Play,
  RotateCcw,
  SmilePlus,
  Trash2,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { Avatar } from "../../components/Avatar";
import { Dialog } from "../../components/Dialog";
import type { Attachment, ChatMessage } from "../../domain/models";
import { useServices } from "../../services/context";
import { useWorkspace } from "../../state/workspace";
import { ModerationDialog } from "../servers/ModerationDialog";
import { canModerateMessage } from "../servers/moderation";
import { acquireImagePreview, supportsImagePreview } from "./image-preview";
import {
  formatBytes,
  formatClock,
  formatDay,
  formatDuration,
  safeFilename,
} from "../../utils/format";

interface MessageTimelineProps {
  messages: ChatMessage[];
  scopeId: string;
  onRevealMessage?: (messageId: string) => void;
  canPinMessages?: boolean;
  unreadCount?: number;
  /** A message to reveal; `key` distinguishes repeated requests for the same message. */
  target?: { messageId: string; key: string };
}

interface PendingReveal {
  key: string;
  frames: Set<number>;
  timer?: number;
}

function cancelPendingReveal(reference: { current: PendingReveal | null }): void {
  const work = reference.current;
  if (!work) return;
  work.frames.forEach((frame) => window.cancelAnimationFrame(frame));
  if (work.timer !== undefined) window.clearTimeout(work.timer);
  reference.current = null;
}

function sameGroup(previous: ChatMessage | undefined, current: ChatMessage): boolean {
  if (
    !previous ||
    previous.author.id !== current.author.id ||
    previous.deletedAt ||
    current.deletedAt
  )
    return false;
  return (
    new Date(current.createdAt).getTime() - new Date(previous.createdAt).getTime() < 5 * 60_000
  );
}

function sameDay(first: string, second: string): boolean {
  const a = new Date(first);
  const b = new Date(second);
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}

function MessageText({ content }: { content: string }) {
  return (
    <p>
      {content.split(/(@[\p{L}\p{N}_.-]{1,64})/gu).map((part, index) =>
        part.startsWith("@") ? (
          <mark className="mention" key={`${index}-${part}`}>
            {part}
          </mark>
        ) : (
          part
        ),
      )}
    </p>
  );
}

// User-provided voice messages do not yet have a caption/transcript contract.
/* eslint-disable jsx-a11y/media-has-caption */
function AudioAttachment({
  attachment,
  onSave,
}: {
  attachment: Attachment;
  onSave: () => Promise<void>;
}) {
  const services = useServices();
  const audio = useRef<HTMLAudioElement>(null);
  const playbackGeneration = useRef(0);
  const objectUrl = useRef<string | null>(null);
  const [source, setSource] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(
    () => () => {
      playbackGeneration.current += 1;
      if (objectUrl.current?.startsWith("blob:")) URL.revokeObjectURL(objectUrl.current);
      objectUrl.current = null;
    },
    [],
  );

  async function load() {
    if (source || loading) return;
    const generation = playbackGeneration.current;
    setLoading(true);
    setError(null);
    try {
      const bytes = await services.uploads.download(attachment.id);
      if (generation !== playbackGeneration.current) return;
      const safeBytes = new Uint8Array(bytes.byteLength);
      safeBytes.set(bytes);
      objectUrl.current = URL.createObjectURL(
        new Blob([safeBytes], { type: attachment.contentType }),
      );
      setSource(objectUrl.current);
    } catch {
      if (generation === playbackGeneration.current) setError("Audio could not be loaded.");
    } finally {
      if (generation === playbackGeneration.current) setLoading(false);
    }
  }

  return (
    <div className="audio-attachment">
      {source ? (
        <audio
          aria-label={`Playback for ${attachment.filename}`}
          controls
          preload="metadata"
          ref={audio}
          src={source}
        />
      ) : (
        <button
          className="audio-attachment__play"
          aria-label={`Load ${attachment.filename} for playback`}
          disabled={loading}
          onClick={() => void load()}
          type="button"
        >
          <Play size={16} />
        </button>
      )}
      <span className="waveform" aria-hidden="true">
        {(attachment.waveform ?? [0.2, 0.5, 0.8, 0.35, 0.7, 0.4, 0.9, 0.3, 0.6, 0.4]).map(
          (level, bar) => (
            <i key={bar} style={{ height: `${Math.round(level * 100)}%` }} />
          ),
        )}
      </span>
      <span>{formatDuration(attachment.durationMs ?? 0)}</span>
      {source && (
        <label className="playback-speed">
          <span className="sr-only">Playback speed</span>
          <select
            aria-label={`Playback speed for ${attachment.filename}`}
            defaultValue="1"
            onChange={(event) => {
              if (audio.current) audio.current.playbackRate = Number(event.currentTarget.value);
            }}
          >
            <option value="0.75">0.75×</option>
            <option value="1">1×</option>
            <option value="1.25">1.25×</option>
            <option value="1.5">1.5×</option>
            <option value="2">2×</option>
          </select>
        </label>
      )}
      {error && <span role="alert">{error}</span>}
      <button
        aria-label={`Save ${attachment.filename}`}
        onClick={() => void onSave()}
        type="button"
      >
        <Download size={16} />
      </button>
    </div>
  );
}
/* eslint-enable jsx-a11y/media-has-caption */

function ImageAttachment({
  attachment,
  onSave,
}: {
  attachment: Attachment;
  onSave: () => Promise<void>;
}) {
  const { uploads } = useServices();
  const { state } = useWorkspace();
  const accountId = state.session?.user.id ?? "";
  const { id, contentType, size } = attachment;
  const [source, setSource] = useState<string | null>(null);
  const [error, setError] = useState(false);
  const [expanded, setExpanded] = useState(false);
  useEffect(() => {
    let active = true;
    let release: (() => void) | undefined;
    try {
      const lease = acquireImagePreview(uploads, accountId, { id, contentType, size });
      release = lease.release;
      void lease.source.then(
        (url) => {
          if (active) setSource(url);
        },
        () => {
          if (active) setError(true);
        },
      );
    } catch {
      queueMicrotask(() => {
        if (active) setError(true);
      });
    }
    return () => {
      active = false;
      release?.();
    };
  }, [accountId, id, contentType, size, uploads]);
  return (
    <figure className="image-attachment">
      {error ? (
        <p role="alert">Image preview is unavailable.</p>
      ) : source ? (
        <button
          className="image-attachment__preview"
          aria-label={`Preview ${attachment.filename}`}
          onClick={() => setExpanded(true)}
          type="button"
        >
          <img
            alt={`Attachment: ${attachment.filename}`}
            src={source}
            onError={() => setError(true)}
          />
        </button>
      ) : (
        <p role="status">Loading image...</p>
      )}
      <figcaption>
        <span>{attachment.filename}</span>
        <button
          aria-label={`Save ${attachment.filename}`}
          onClick={() => void onSave()}
          type="button"
        >
          <Download size={16} />
        </button>
      </figcaption>
      {expanded && source && !error && (
        <Dialog title={attachment.filename} onClose={() => setExpanded(false)}>
          <img
            className="image-preview-expanded"
            alt={`Attachment: ${attachment.filename}`}
            src={source}
          />
        </Dialog>
      )}
    </figure>
  );
}

function AttachmentTile({ message, index }: { message: ChatMessage; index: number }) {
  const services = useServices();
  const { state } = useWorkspace();
  const attachment = message.attachments[index];
  if (!attachment) return null;

  async function save() {
    const bytes = await services.uploads.download(attachment!.id);
    const safeBytes = new Uint8Array(bytes.byteLength);
    safeBytes.set(bytes);
    await services.platform.saveFile({
      suggestedName: safeFilename(attachment!.filename),
      bytes: safeBytes,
    });
  }

  if (attachment.kind === "image" && supportsImagePreview(attachment.contentType))
    return (
      <ImageAttachment
        key={JSON.stringify([
          state.session?.user.id,
          attachment.id,
          attachment.contentType,
          attachment.size,
        ])}
        attachment={attachment}
        onSave={save}
      />
    );
  if (attachment.kind === "voice" || attachment.kind === "audio") {
    return (
      <AudioAttachment
        key={JSON.stringify([
          state.session?.user.id,
          attachment.id,
          attachment.contentType,
          attachment.size,
        ])}
        attachment={attachment}
        onSave={save}
      />
    );
  }
  return (
    <div className="file-attachment">
      <FileText size={24} />
      <span>
        <strong>{attachment.filename}</strong>
        <small>{formatBytes(attachment.size)}</small>
      </span>
      <button aria-label={`Save ${attachment.filename}`} onClick={() => void save()} type="button">
        <Download size={17} />
      </button>
    </div>
  );
}

function MessageItem({
  grouped,
  highlighted = false,
  message,
  onRevealMessage,
  canPinMessages,
}: {
  grouped: boolean;
  highlighted?: boolean;
  message: ChatMessage;
  onRevealMessage?: (messageId: string) => void;
  canPinMessages: boolean;
}) {
  const {
    deleteMessage,
    editMessage,
    moderatorDeleteMessage,
    retryMessage,
    setMessagePinned,
    setReply,
    state,
    toggleReaction,
  } = useWorkspace();
  const [menu, setMenu] = useState(false);
  const [editing, setEditing] = useState(false);
  const [moderating, setModerating] = useState(false);
  const [pinError, setPinError] = useState(false);
  const [draft, setDraft] = useState(message.content);
  const menuTrigger = useRef<HTMLButtonElement>(null);
  const replyTo = message.replyTo;
  const own = state.session?.user.id === message.author.id;
  const server = state.snapshot.servers.find((item) =>
    item.channels.some((channel) => channel.id === message.scopeId),
  );
  const moderatable =
    message.delivery === "confirmed" &&
    canModerateMessage(server, state.session?.user.id, message.author.id, message.scopeId);

  async function commitEdit() {
    const content = draft.trim();
    if (!content || content === message.content) {
      setEditing(false);
      setDraft(message.content);
      return;
    }
    await editMessage(message.id, content);
    setEditing(false);
  }

  async function togglePin() {
    try {
      await setMessagePinned(message.scopeId, message.id, !message.isPinned);
      setMenu(false);
      setPinError(false);
    } catch {
      setPinError(true);
    }
  }

  return (
    <article
      className={`message ${grouped ? "message--grouped" : ""} message--${message.delivery}${highlighted ? " message--highlighted" : ""}`}
      data-message-id={message.id}
      tabIndex={-1}
      onContextMenu={(event) => {
        event.preventDefault();
        setMenu(true);
      }}
    >
      {!grouped && <Avatar user={message.author} />}
      {grouped && (
        <time className="message__compact-time" dateTime={message.createdAt}>
          {formatClock(message.createdAt)}
        </time>
      )}
      <div className="message__body">
        {!grouped && (
          <header>
            <strong>{message.author.displayName}</strong>
            <time dateTime={message.createdAt}>{formatClock(message.createdAt)}</time>
            {message.editedAt && <span>(edited)</span>}
          </header>
        )}
        {replyTo && (
          <button
            className="reply-reference"
            type="button"
            disabled={replyTo.unavailable}
            onClick={() => onRevealMessage?.(replyTo.id)}
          >
            <CornerUpLeft size={13} />
            <strong>{replyTo.authorName}</strong>
            <span>{replyTo.excerpt}</span>
          </button>
        )}
        {editing ? (
          <div className="inline-editor">
            <label className="sr-only" htmlFor={`edit-${message.id}`}>
              Edit message
            </label>
            <textarea
              id={`edit-${message.id}`}
              onChange={(event) => setDraft(event.currentTarget.value)}
              onKeyDown={(event) => {
                if (event.key === "Escape") setEditing(false);
                if (event.key === "Enter" && !event.shiftKey) {
                  event.preventDefault();
                  void commitEdit();
                }
              }}
              value={draft}
            />
            <small>Enter to save · Escape to cancel</small>
          </div>
        ) : message.deletedAt ? (
          <p className="message__deleted">This message was removed.</p>
        ) : (
          <MessageText content={message.content} />
        )}
        {message.attachments.length > 0 && (
          <div className="message__attachments">
            {message.attachments.map((_attachment, index) => (
              <AttachmentTile
                index={index}
                key={message.attachments[index]!.id}
                message={message}
              />
            ))}
          </div>
        )}
        {!message.deletedAt && message.reactions.length > 0 && (
          <div className="reaction-row">
            {message.reactions.map((reaction) => (
              <ReactionPill
                key={reaction.emoji}
                messageId={message.id}
                reaction={reaction}
                revision={message.reactionsRevision ?? 0}
              />
            ))}
          </div>
        )}
        {message.delivery === "pending" && (
          <span className="delivery-note" role="status">
            Sending…
          </span>
        )}
        {message.delivery === "failed" && (
          <button
            className="delivery-note delivery-note--failed"
            onClick={() => void retryMessage(message)}
            type="button"
          >
            <RotateCcw size={13} />
            Couldn’t send. Retry
          </button>
        )}
        {pinError && <p role="alert">The pin could not be updated. Try again.</p>}
      </div>
      {!message.deletedAt && (
        <button
          className="message__menu-trigger"
          aria-expanded={menu}
          aria-label={`Actions for message from ${message.author.displayName}`}
          onClick={() => setMenu((open) => !open)}
          ref={menuTrigger}
          type="button"
        >
          <MoreHorizontal size={17} />
        </button>
      )}
      {menu && (
        <Overlay
          label={`Actions for message from ${message.author.displayName}`}
          role="menu"
          layer="menu"
          anchor={menuTrigger}
          onClose={() => setMenu(false)}
          className="message-menu"
          onKeyDown={(event) => {
            if (event.key === "ArrowDown" || event.key === "ArrowUp") {
              event.preventDefault();
              const items = [
                ...event.currentTarget.querySelectorAll<HTMLElement>("[role='menuitem']"),
              ];
              const current = Math.max(0, items.indexOf(document.activeElement as HTMLElement));
              const offset = event.key === "ArrowDown" ? 1 : -1;
              items[(current + offset + items.length) % items.length]?.focus();
            }
          }}
        >
          <button
            onClick={() => {
              setReply(message);
              setMenu(false);
            }}
            role="menuitem"
            type="button"
          >
            <CornerUpLeft size={15} />
            Reply
          </button>
          {canPinMessages && (
            <button onClick={() => void togglePin()} role="menuitem" type="button">
              <Pin size={15} />
              {message.isPinned ? "Unpin message" : "Pin message"}
            </button>
          )}
          <button
            onClick={() => {
              void toggleReaction(message.id, "✨");
              setMenu(false);
            }}
            role="menuitem"
            type="button"
          >
            <SmilePlus size={15} />
            Add sparkle
          </button>
          {["👍", "❤️", "😺", "🎉", "🚀", "👋", "🔥", "😂", "👎", "🌿", "💫"].map((emoji) => (
            <button
              key={emoji}
              role="menuitem"
              type="button"
              onClick={() => {
                void toggleReaction(message.id, emoji);
                setMenu(false);
              }}
            >
              React {emoji}
            </button>
          ))}
          <button
            onClick={() => {
              void navigator.clipboard?.writeText(message.content);
              setMenu(false);
            }}
            role="menuitem"
            type="button"
          >
            <FileText size={15} />
            Copy text
          </button>
          {own && (
            <button
              onClick={() => {
                setEditing(true);
                setMenu(false);
              }}
              role="menuitem"
              type="button"
            >
              <Pencil size={15} />
              Edit
            </button>
          )}
          {own && (
            <button
              className="danger-item"
              onClick={() => {
                void deleteMessage(message.id);
                setMenu(false);
              }}
              role="menuitem"
              type="button"
            >
              <Trash2 size={15} />
              Delete
            </button>
          )}
          {moderatable && (
            <button
              className="danger-item"
              onClick={() => {
                setModerating(true);
                setMenu(false);
              }}
              role="menuitem"
              type="button"
            >
              <Trash2 size={15} />
              Delete as moderator
            </button>
          )}
        </Overlay>
      )}
      {moderating && (
        <ModerationDialog
          kind="delete-message"
          targetName={message.author.displayName}
          onClose={() => setModerating(false)}
          onConfirm={(input) => moderatorDeleteMessage(message.id, input.reason)}
        />
      )}
    </article>
  );
}

export function MessageTimeline({
  messages,
  scopeId,
  onRevealMessage,
  canPinMessages = false,
  target,
  unreadCount = 0,
}: MessageTimelineProps) {
  const { loadEarlier } = useWorkspace();
  const scrollRef = useRef<HTMLDivElement>(null);
  const [atLatest, setAtLatest] = useState(true);
  const [highlightId, setHighlightId] = useState<string | null>(null);
  const handledTarget = useRef<string | null>(null);
  const pending = useRef<PendingReveal | null>(null);
  const currentTargetKey = useRef(target?.key ?? "");
  currentTargetKey.current = target?.key ?? "";
  const unreadIndex = unreadCount > 0 ? Math.max(0, messages.length - unreadCount) : -1;
  const latestMessageId = messages.at(-1)?.id;
  // TanStack Virtual intentionally exposes mutable measurement functions.
  // eslint-disable-next-line react-hooks/incompatible-library
  const virtualizer = useVirtualizer({
    count: messages.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: (index) => (messages[index]?.attachments.length ? 260 : 76),
    getItemKey: (index) => messages[index]?.id ?? index,
    overscan: 8,
    initialRect: { width: 800, height: 700 },
  });

  useEffect(() => {
    const handle = window.requestAnimationFrame(() =>
      virtualizer.scrollToIndex(Math.max(0, virtualizer.options.count - 1), { align: "end" }),
    );
    return () => window.cancelAnimationFrame(handle);
  }, [scopeId, virtualizer]);

  useEffect(() => {
    if (atLatest && latestMessageId)
      virtualizer.scrollToIndex(messages.length - 1, { align: "end" });
  }, [atLatest, latestMessageId, messages.length, virtualizer]);

  const targetKey = target?.key;
  const targetMessageId = target?.messageId;
  const targetIndex = targetMessageId
    ? messages.findIndex((item) => item.id === targetMessageId)
    : -1;
  useEffect(() => {
    if (!targetKey || !targetMessageId || targetIndex < 0) {
      cancelPendingReveal(pending);
      setHighlightId(null);
      return;
    }
    if (handledTarget.current === targetKey) return;
    cancelPendingReveal(pending);
    handledTarget.current = targetKey;
    setHighlightId(null);
    const work: PendingReveal = { key: targetKey, frames: new Set<number>() };
    pending.current = work;
    const active = () => pending.current === work && currentTargetKey.current === work.key;
    const scheduleFrame = (callback: () => void) => {
      let frame = 0;
      frame = window.requestAnimationFrame(() => {
        work.frames.delete(frame);
        if (active()) callback();
      });
      work.frames.add(frame);
    };
    scheduleFrame(() => {
      setAtLatest(false);
      setHighlightId(targetMessageId);
      virtualizer.scrollToIndex(targetIndex, { align: "center" });
      let attemptsRemaining = 8;
      const focusTarget = () => {
        const element = scrollRef.current?.querySelector<HTMLElement>(
          `[data-message-id="${CSS.escape(targetMessageId)}"]`,
        );
        if (element) {
          element.focus({ preventScroll: true });
        } else if (attemptsRemaining > 0) {
          attemptsRemaining -= 1;
          scheduleFrame(focusTarget);
        }
      };
      scheduleFrame(focusTarget);
      work.timer = window.setTimeout(() => {
        if (active()) setHighlightId(null);
      }, 2500);
    });
  }, [scopeId, targetKey, targetMessageId, targetIndex, virtualizer]);

  useEffect(() => {
    return () => cancelPendingReveal(pending);
  }, []);

  async function loadHistory() {
    const element = scrollRef.current;
    if (!element) return;
    const previousHeight = element.scrollHeight;
    const previousTop = element.scrollTop;
    await loadEarlier(scopeId);
    window.requestAnimationFrame(() => {
      element.scrollTop = previousTop + (element.scrollHeight - previousHeight);
    });
  }

  function checkScroll() {
    const element = scrollRef.current;
    if (!element) return;
    setAtLatest(element.scrollHeight - element.scrollTop - element.clientHeight < 120);
  }

  return (
    <section className="timeline-wrap" aria-label="Message history">
      {/* The scroll container is keyboard-focusable so Page Up/Down works without a pointer. */}
      {/* eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex */}
      <div className="timeline-scroll" onScroll={checkScroll} ref={scrollRef} tabIndex={0}>
        <button className="load-earlier" onClick={() => void loadHistory()} type="button">
          Load earlier messages
        </button>
        <div className="virtual-timeline" style={{ height: `${virtualizer.getTotalSize()}px` }}>
          {virtualizer.getVirtualItems().map((virtualRow) => {
            const message = messages[virtualRow.index];
            if (!message) return null;
            const previous = messages[virtualRow.index - 1];
            const dayChanged = !previous || !sameDay(previous.createdAt, message.createdAt);
            return (
              <div
                key={message.id}
                ref={virtualizer.measureElement}
                data-index={virtualRow.index}
                className="virtual-row"
                style={{ transform: `translateY(${virtualRow.start}px)` }}
              >
                {dayChanged && (
                  <div className="date-separator">
                    <span>{formatDay(message.createdAt)}</span>
                  </div>
                )}
                {virtualRow.index === unreadIndex && (
                  <div className="unread-separator">
                    <span>New since your last visit</span>
                  </div>
                )}
                <MessageItem
                  grouped={sameGroup(previous, message)}
                  highlighted={highlightId === message.id}
                  message={message}
                  canPinMessages={canPinMessages}
                  {...(onRevealMessage ? { onRevealMessage } : {})}
                />
              </div>
            );
          })}
        </div>
      </div>
      {!atLatest && (
        <button
          className="jump-latest"
          onClick={() => virtualizer.scrollToIndex(messages.length - 1, { align: "end" })}
          type="button"
        >
          Jump to latest
        </button>
      )}
    </section>
  );
}
