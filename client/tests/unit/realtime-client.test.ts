import { describe, expect, it, vi } from "vitest";

import {
  RealtimeClient,
  type RealtimeScheduler,
  type SocketLike,
} from "../../src/renderer/services/realtime/RealtimeClient";

type SocketEventName = "open" | "close" | "error" | "message";

class FakeSocket implements SocketLike {
  public readyState = 0;
  public readonly sent: string[] = [];
  public readonly closes: Array<{ code?: number; reason?: string }> = [];
  private readonly listeners = new Map<SocketEventName, Set<(event: never) => void>>();

  public addEventListener(type: SocketEventName, listener: (event: never) => void): void {
    const listeners = this.listeners.get(type) ?? new Set();
    listeners.add(listener);
    this.listeners.set(type, listeners);
  }

  public removeEventListener(type: SocketEventName, listener: (event: never) => void): void {
    this.listeners.get(type)?.delete(listener);
  }

  public send(data: string): void {
    this.sent.push(data);
  }

  public close(code?: number, reason?: string): void {
    this.closes.push({ ...(code === undefined ? {} : { code }), ...(reason ? { reason } : {}) });
    this.readyState = 3;
  }

  public emit(type: SocketEventName, data?: unknown): void {
    if (type === "open") this.readyState = 1;
    const event = type === "message" ? { data } : {};
    this.listeners.get(type)?.forEach((listener) => listener(event as never));
  }
}

class ManualScheduler implements RealtimeScheduler {
  private id = 0;
  private readonly pending = new Map<number, { callback: () => void; delay: number }>();
  public readonly scheduledDelays: number[] = [];

  public setTimeout(callback: () => void, delayMs: number): unknown {
    this.id += 1;
    this.pending.set(this.id, { callback, delay: delayMs });
    this.scheduledDelays.push(delayMs);
    return this.id;
  }

  public clearTimeout(handle: unknown): void {
    this.pending.delete(handle as number);
  }

  public runNext(): void {
    const entry = this.pending.entries().next().value as
      [number, { callback: () => void; delay: number }] | undefined;
    if (!entry) throw new Error("No scheduled callback");
    this.pending.delete(entry[0]);
    entry[1].callback();
  }

  public get size(): number {
    return this.pending.size;
  }
}

function validEnvelope(sequence: number, eventId = `event-${sequence}`) {
  return JSON.stringify({
    version: 1,
    event_id: eventId,
    type: "message.created",
    sequence,
    occurred_at: "2026-07-13T12:00:00.000Z",
    data: { messageId: `message-${sequence}` },
  });
}

function readyEnvelope() {
  return JSON.stringify({
    version: 1,
    event_id: "connection-ready",
    type: "connection.ready",
    sequence: 0,
    occurred_at: "2026-07-13T12:00:00.000Z",
    data: { current_sequence: 4 },
  });
}

describe("typed realtime client", () => {
  it("authenticates, heartbeats, validates, sequences, acknowledges, and resynchronizes", async () => {
    const sockets: FakeSocket[] = [];
    const scheduler = new ManualScheduler();
    const resync = vi.fn();
    const handshakes: Array<{ url: string; protocols: string[] }> = [];
    const client = new RealtimeClient({
      url: "wss://chat.example/realtime",
      token: async () => "scoped-access-token",
      socketFactory: (url, protocols) => {
        const socket = new FakeSocket();
        sockets.push(socket);
        handshakes.push({ url, protocols });
        return socket;
      },
      scheduler,
      heartbeatMs: 1_000,
      initialSequence: 4,
      onResyncRequired: resync,
      requestId: () => "request-1",
    });
    const states: string[] = [];
    const events: string[] = [];
    const unsubscribeState = client.subscribeState((state) => states.push(state));
    const unsubscribeEvent = client.subscribe((event) => events.push(event.id));
    expect(client.getState()).toBe("idle");
    expect(client.connectionState).toBe("idle");
    expect(client.cursor).toBe(4);

    await client.connect();
    expect(client.getState()).toBe("connecting");
    await client.connect();
    expect(sockets).toHaveLength(1);
    const socket = sockets[0]!;
    expect(handshakes).toEqual([
      {
        url: "wss://chat.example/realtime?after=4",
        protocols: ["orbitchat.v1", "orbitchat.token.scoped-access-token"],
      },
    ]);
    socket.emit("open");
    expect(client.getState()).toBe("connecting");
    expect(socket.sent).toEqual([]);
    expect(scheduler.size).toBe(1);
    scheduler.runNext();
    expect(JSON.parse(socket.sent[0]!)).toEqual({ op: "heartbeat", request_id: "request-1" });

    socket.emit("message", readyEnvelope());
    expect(client.getState()).toBe("connected");

    socket.emit("message", "not-json");
    socket.emit("message", JSON.stringify({ invalid: true }));
    socket.emit("message", validEnvelope(5));
    expect(events).toEqual(["connection-ready", "event-5"]);
    expect(client.cursor).toBe(5);
    expect(JSON.parse(socket.sent.at(-1)!)).toEqual({
      op: "ack",
      sequence: 5,
      request_id: "request-1",
    });
    socket.emit("message", validEnvelope(5));
    expect(events).toHaveLength(2);
    await client.sendTyping("dm-niko", true);
    expect(JSON.parse(socket.sent.at(-1)!)).toEqual({
      op: "typing.start",
      conversation_id: "dm-niko",
      request_id: "request-1",
    });
    socket.emit("message", validEnvelope(8));
    expect(resync).toHaveBeenCalledWith(6, 8);
    expect(socket.closes).toContainEqual({ code: 4001, reason: "sequence gap" });
    unsubscribeEvent();
    unsubscribeState();
    await client.disconnect();
    expect(client.getState()).toBe("idle");
    expect(states).toEqual(["idle", "connecting", "connected"]);
  });

  it("reconnects with bounded jitter after close and ignores detached sockets", async () => {
    const sockets: FakeSocket[] = [];
    const scheduler = new ManualScheduler();
    const client = new RealtimeClient({
      url: "wss://chat.example/realtime",
      token: async () => "token",
      socketFactory: () => {
        const socket = new FakeSocket();
        sockets.push(socket);
        return socket;
      },
      scheduler,
      random: () => 0.5,
      reconnectPolicy: { baseDelayMs: 100, maxDelayMs: 500, jitterRatio: 0, maxAttempts: 2 },
    });
    await client.connect();
    sockets[0]!.emit("open");
    sockets[0]!.emit("message", readyEnvelope());
    // Remove the heartbeat so the next scheduled callback is the reconnect.
    sockets[0]!.emit("close");
    expect(client.getState()).toBe("reconnecting");
    expect(scheduler.scheduledDelays).toContain(100);
    scheduler.runNext();
    await Promise.resolve();
    expect(sockets).toHaveLength(2);
    sockets[1]!.emit("open");
    expect(client.getState()).toBe("reconnecting");
    sockets[1]!.emit("message", readyEnvelope());
    expect(client.getState()).toBe("connected");
    sockets[0]!.emit("message", validEnvelope(1));
    expect(client.cursor).toBe(0);
    await client.disconnect();
    expect(scheduler.size).toBe(0);
  });

  it("handles token failures, retry exhaustion, transport errors, and disconnected typing", async () => {
    const scheduler = new ManualScheduler();
    const client = new RealtimeClient({
      url: "wss://chat.example/realtime",
      token: async () => {
        throw new Error("token unavailable");
      },
      socketFactory: () => new FakeSocket(),
      scheduler,
      reconnectPolicy: { baseDelayMs: 50, maxDelayMs: 100, jitterRatio: 0, maxAttempts: 1 },
    });
    await client.sendTyping("scope", true);
    await client.connect();
    expect(client.getState()).toBe("reconnecting");
    scheduler.runNext();
    await Promise.resolve();
    await Promise.resolve();
    expect(client.getState()).toBe("failed");
    await client.disconnect();

    const socket = new FakeSocket();
    const errorClient = new RealtimeClient({
      url: "wss://chat.example/realtime",
      token: async () => "token",
      socketFactory: () => socket,
      scheduler: new ManualScheduler(),
    });
    await errorClient.connect();
    socket.emit("error");
    expect(socket.closes).toContainEqual({ code: 1011, reason: "transport error" });
    socket.readyState = 3;
    socket.emit("error");
    await errorClient.disconnect();
  });

  it("cancels a connection whose token resolves after shutdown", async () => {
    let resolveToken: ((value: string) => void) | undefined;
    const token = new Promise<string>((resolve) => {
      resolveToken = resolve;
    });
    const factory = vi.fn(() => new FakeSocket());
    const client = new RealtimeClient({
      url: "wss://chat.example/realtime",
      token: () => token,
      socketFactory: factory,
      scheduler: new ManualScheduler(),
    });
    const connecting = client.connect();
    await client.disconnect();
    resolveToken?.("late-token");
    await connecting;
    expect(factory).not.toHaveBeenCalled();
  });
});
