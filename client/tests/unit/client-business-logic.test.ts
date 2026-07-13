import { describe, expect, it, vi } from "vitest";

import type { ChatMessage, UploadItem } from "../../src/renderer/domain/models";
import { isChatMessage, readTypingEvent } from "../../src/renderer/domain/guards";
import {
  createOptimisticMessage,
  failOptimisticMessage,
  reconcileOptimisticMessage,
  replaceCanonicalMessage,
  retryOptimisticMessage,
} from "../../src/renderer/features/messages/optimistic";
import {
  TypingThrottle,
  type TypingScheduler,
} from "../../src/renderer/features/messages/typing-throttle";
import {
  uploadQueueReducer,
  validateUpload,
} from "../../src/renderer/features/uploads/upload-queue";
import {
  preferredRecordingMimeType,
  recordingReducer,
  type RecordingState,
} from "../../src/renderer/features/voice-messages/recording-machine";
import type { RealtimeEnvelopeContract } from "../../src/renderer/generated/contract";
import {
  canReconnect,
  reconnectDelay,
  type ReconnectPolicy,
} from "../../src/renderer/services/realtime/reconnect";
import { EventSequencer } from "../../src/renderer/services/realtime/sequence";
import { currentUser } from "../../src/renderer/services/mock/fixtures";
import {
  formatBytes,
  formatClock,
  formatDay,
  formatDuration,
  safeFilename,
} from "../../src/renderer/utils/format";

function envelope(sequence: number, id = `event-${sequence}`): RealtimeEnvelopeContract {
  return {
    version: 1,
    event_id: id,
    type: "message.created",
    sequence,
    occurred_at: "2026-07-13T12:00:00.000Z",
    data: {},
  };
}

describe("realtime sequence and reconnect logic", () => {
  it("applies contiguous events, suppresses duplicates, and detects gaps", () => {
    const sequencer = new EventSequencer(4, 2);
    expect(sequencer.cursor).toBe(4);
    expect(sequencer.process(envelope(5))).toEqual({ kind: "applied", sequence: 5 });
    expect(sequencer.process(envelope(5))).toEqual({ kind: "duplicate", sequence: 5 });
    expect(sequencer.process(envelope(6, "event-5"))).toEqual({ kind: "duplicate", sequence: 6 });
    expect(sequencer.process(envelope(8))).toEqual({ kind: "gap", expected: 6, received: 8 });
    expect(sequencer.process(envelope(6))).toEqual({ kind: "applied", sequence: 6 });
    expect(sequencer.process(envelope(7))).toEqual({ kind: "applied", sequence: 7 });
    // The oldest event id falls out of the bounded set, while sequence still prevents replay.
    expect(sequencer.process(envelope(5))).toEqual({ kind: "duplicate", sequence: 5 });
    expect(
      sequencer.process({ ...envelope(8), version: 2 } as unknown as RealtimeEnvelopeContract),
    ).toEqual({ kind: "unsupported-version", version: 2 });
    sequencer.reset(20);
    expect(sequencer.cursor).toBe(20);
    expect(sequencer.process(envelope(21, "event-5"))).toEqual({ kind: "applied", sequence: 21 });
  });

  it("rejects invalid sequence configuration", () => {
    expect(() => new EventSequencer(-1)).toThrow("Invalid initial sequence");
    expect(() => new EventSequencer(0, 0)).toThrow("Invalid deduplication limit");
    const sequencer = new EventSequencer();
    expect(() => sequencer.reset(1.2)).toThrow("Invalid reset sequence");
  });

  it("calculates bounded exponential jitter and retry limits", () => {
    const policy: ReconnectPolicy = {
      baseDelayMs: 100,
      maxDelayMs: 500,
      jitterRatio: 0.2,
      maxAttempts: 3,
    };
    expect(reconnectDelay(0, policy, () => 0)).toBe(80);
    expect(reconnectDelay(1, policy, () => 0.5)).toBe(200);
    expect(reconnectDelay(8, policy, () => 1)).toBe(600);
    expect(reconnectDelay(0, policy, () => -4)).toBe(80);
    expect(reconnectDelay(0, policy, () => 9)).toBe(120);
    expect(canReconnect(2, policy)).toBe(true);
    expect(canReconnect(3, policy)).toBe(false);
    expect(() => reconnectDelay(-1, policy)).toThrow("non-negative");
    expect(() => reconnectDelay(0, { ...policy, baseDelayMs: 0 })).toThrow("delay policy");
    expect(() => reconnectDelay(0, { ...policy, maxDelayMs: 50 })).toThrow("delay policy");
    expect(() => reconnectDelay(0, { ...policy, jitterRatio: -0.1 })).toThrow("jitter policy");
    expect(() => reconnectDelay(0, { ...policy, jitterRatio: 1.1 })).toThrow("jitter policy");
  });
});

describe("optimistic message reconciliation", () => {
  const optimistic = createOptimisticMessage({
    scopeId: "dm-1",
    content: "Hello",
    clientNonce: "nonce-1",
    author: currentUser,
    createdAt: "2026-07-13T12:00:00.000Z",
  });
  const confirmed: ChatMessage = {
    ...optimistic,
    id: "message-1",
    delivery: "confirmed",
  };

  it("creates, fails, retries, and reconciles by nonce", () => {
    expect(optimistic).toMatchObject({ id: "pending-nonce-1", delivery: "pending" });
    expect(failOptimisticMessage([optimistic], "nonce-1")[0]?.delivery).toBe("failed");
    const failed = failOptimisticMessage([optimistic], "nonce-1");
    expect(retryOptimisticMessage(failed, "nonce-1")[0]?.delivery).toBe("pending");
    expect(reconcileOptimisticMessage([optimistic], confirmed)).toEqual([confirmed]);
  });

  it("prefers canonical ids, appends unseen events, and replaces exact records", () => {
    const stale = { ...confirmed, content: "stale" };
    expect(reconcileOptimisticMessage([stale], confirmed)).toEqual([confirmed]);
    const withoutNonce = { ...confirmed };
    delete withoutNonce.clientNonce;
    expect(reconcileOptimisticMessage([], withoutNonce)).toEqual([withoutNonce]);
    expect(replaceCanonicalMessage([stale, optimistic], confirmed)).toEqual([
      confirmed,
      optimistic,
    ]);
    expect(failOptimisticMessage([optimistic], "other")).toEqual([optimistic]);
  });
});

describe("portable event guards", () => {
  it("accepts complete messages and rejects malformed realtime data", () => {
    const message: ChatMessage = {
      id: "message",
      scopeId: "scope",
      author: currentUser,
      content: "Hello",
      createdAt: "2026-07-13T12:00:00.000Z",
      reactions: [],
      attachments: [],
      delivery: "confirmed",
    };
    expect(isChatMessage(message)).toBe(true);
    expect(isChatMessage(null)).toBe(false);
    expect(isChatMessage([])).toBe(false);
    expect(isChatMessage({ ...message, author: {} })).toBe(false);
    expect(isChatMessage({ ...message, delivery: "unknown" })).toBe(false);
    expect(readTypingEvent({ scopeId: "scope", userId: "user" })).toEqual({
      scopeId: "scope",
      userId: "user",
    });
    expect(readTypingEvent({ scopeId: 1, userId: "user" })).toBeNull();
  });
});

describe("upload and recording state machines", () => {
  const item: UploadItem = {
    id: "upload-1",
    name: "note.txt",
    contentType: "text/plain",
    size: 10,
    progress: 0,
    status: "queued",
  };

  it("handles every upload transition with monotonic bounded progress", () => {
    let state = uploadQueueReducer([], { type: "enqueue", item });
    state = uploadQueueReducer(state, { type: "start", id: item.id });
    state = uploadQueueReducer(state, { type: "progress", id: item.id, progress: 0.6 });
    state = uploadQueueReducer(state, { type: "progress", id: item.id, progress: 0.2 });
    expect(state[0]).toMatchObject({ status: "uploading", progress: 0.6 });
    state = uploadQueueReducer(state, { type: "progress", id: item.id, progress: 5 });
    expect(state[0]?.progress).toBe(1);
    state = uploadQueueReducer(state, { type: "fail", id: item.id, error: "network" });
    expect(state[0]).toMatchObject({ status: "failed", error: "network" });
    state = uploadQueueReducer(state, { type: "retry", id: item.id });
    expect(state[0]).toEqual(item);
    state = uploadQueueReducer(state, {
      type: "complete",
      id: item.id,
      attachment: {
        id: "attachment-1",
        filename: item.name,
        contentType: item.contentType,
        size: item.size,
        kind: "file",
      },
    });
    expect(state[0]).toMatchObject({ status: "completed", progress: 1 });
    state = uploadQueueReducer(state, { type: "cancel", id: item.id });
    expect(state[0]?.status).toBe("cancelled");
    expect(uploadQueueReducer(state, { type: "remove", id: item.id })).toEqual([]);
    expect(uploadQueueReducer([item], { type: "start", id: "other" })).toEqual([item]);
  });

  it("validates size, type, and name before upload", () => {
    expect(validateUpload(item)).toBeNull();
    expect(validateUpload({ ...item, size: 0 })).toBe("This file is empty.");
    expect(validateUpload({ ...item, size: 26 * 1024 * 1024 })).toContain("25 MB");
    expect(validateUpload({ ...item, contentType: "application/x-msdownload" })).toContain(
      "not supported",
    );
    expect(validateUpload({ ...item, name: " " })).toContain("needs a name");
    expect(validateUpload({ ...item, contentType: "image/png" })).toBeNull();
  });

  it("moves recording through permission, level, preview, upload, retry, and reset", () => {
    let state: RecordingState = { status: "idle" };
    state = recordingReducer(state, { type: "request" });
    state = recordingReducer(state, { type: "permission-granted", maximumMs: 1_000 });
    state = recordingReducer(state, { type: "tick", elapsedMs: 2_000, level: 2 });
    expect(state).toMatchObject({ status: "recording", elapsedMs: 1_000, level: 1 });
    state = recordingReducer(state, { type: "tick", elapsedMs: 500, level: -1 });
    expect(state).toMatchObject({ elapsedMs: 1_000, level: 0 });
    state = recordingReducer(state, { type: "stop", objectUrl: "blob:test", format: "audio/webm" });
    expect(state).toMatchObject({ status: "preview", durationMs: 1_000 });
    state = recordingReducer(state, { type: "send" });
    state = recordingReducer(state, { type: "upload-failed", message: "offline" });
    expect(state).toMatchObject({ status: "failed", retryable: true });
    state = recordingReducer(state, { type: "retry" });
    expect(state.status).toBe("uploading");
    state = recordingReducer(state, { type: "sent" });
    expect(state).toEqual({ status: "idle" });
    expect(recordingReducer({ status: "idle" }, { type: "permission-denied" })).toMatchObject({
      status: "failed",
    });
    expect(
      recordingReducer(
        { status: "requesting-permission" },
        { type: "fail", message: "No supported format", retryable: false },
      ),
    ).toEqual({ status: "failed", message: "No supported format", retryable: false });
    expect(recordingReducer({ status: "idle" }, { type: "tick", elapsedMs: 1, level: 1 })).toEqual({
      status: "idle",
    });
    expect(recordingReducer({ status: "idle" }, { type: "cancel" })).toEqual({ status: "idle" });
  });

  it("selects the first supported recording format", () => {
    expect(preferredRecordingMimeType((type) => type === "audio/ogg;codecs=opus")).toBe(
      "audio/ogg;codecs=opus",
    );
    expect(preferredRecordingMimeType(() => false)).toBeNull();
  });
});

describe("typing throttle and formatting", () => {
  it("throttles start notifications and emits an explicit stop", () => {
    let now = 0;
    let callback: (() => void) | undefined;
    const clear = vi.fn();
    const scheduler: TypingScheduler = {
      now: () => now,
      setTimeout: (next) => {
        callback = next;
        return 42;
      },
      clearTimeout: clear,
    };
    const send = vi.fn();
    const throttle = new TypingThrottle(send, scheduler, 3_000, 5_000);
    throttle.input();
    now = 1_000;
    throttle.input();
    expect(send).toHaveBeenCalledTimes(1);
    expect(clear).toHaveBeenCalledWith(42);
    callback?.();
    expect(send).toHaveBeenLastCalledWith(false);
    now = 4_000;
    throttle.input();
    throttle.stop();
    expect(send.mock.calls).toEqual([[true], [false], [true], [false]]);
  });

  it("formats byte, time, day, and duration values", () => {
    expect(formatBytes(100)).toBe("100 B");
    expect(formatBytes(2_048)).toBe("2 KB");
    expect(formatBytes(1.5 * 1024 * 1024)).toBe("1.5 MB");
    expect(formatDuration(-1)).toBe("0:00");
    expect(formatDuration(65_000)).toBe("1:05");
    expect(formatClock("2026-07-13T12:00:00.000Z")).toBeTruthy();
    expect(formatDay("2026-07-13T12:00:00.000Z").length).toBeGreaterThan(3);
    expect(safeFilename("../unsafe\\report?.txt")).toBe("_unsafe_report_.txt");
    expect(safeFilename("\u0000...  ")).toBe("OrbitChat-download");
  });
});
