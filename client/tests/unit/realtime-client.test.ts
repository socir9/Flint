import { describe, expect, it, vi } from "vitest";

import {
  RealtimeClient,
  type RealtimeConnectivity,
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
    // Match browser WebSocket.close validation so server-only codes cannot slip through.
    if (code !== undefined && code !== 1000 && (code < 3000 || code > 4999))
      throw new DOMException("Invalid client close code", "InvalidAccessError");
    this.closes.push({ ...(code === undefined ? {} : { code }), ...(reason ? { reason } : {}) });
    this.readyState = 3;
  }

  public emit(type: SocketEventName, data?: unknown): void {
    if (type === "open") this.readyState = 1;
    const event = type === "message" ? { data } : {};
    this.listeners.get(type)?.forEach((listener) => listener(event as never));
  }
}

describe("socket construction recovery", () => {
  it("retries factory exceptions through the single bounded reconnect loop", async () => {
    const scheduler = new ManualScheduler();
    const socket = new FakeSocket();
    let attempts = 0;
    const client = new RealtimeClient({
      url: "ws://api.test/realtime",
      token: async () => "token",
      scheduler,
      connectivity: new FakeConnectivity(),
      socketFactory: () => {
        if (++attempts < 3) throw new Error("network unavailable");
        return socket;
      },
    });
    await client.connect();
    expect(client.getState()).toBe("reconnecting");
    scheduler.runNext();
    await Promise.resolve();
    expect(scheduler.size).toBe(1);
    scheduler.runNext();
    await Promise.resolve();
    expect(attempts).toBe(3);
    await client.disconnect();
    expect(scheduler.size).toBe(0);
  });
});

class FakeConnectivity implements RealtimeConnectivity {
  private readonly listeners = new Set<(online: boolean) => void>();

  public constructor(private online = true) {}

  public isOnline(): boolean {
    return this.online;
  }

  public subscribe(listener: (online: boolean) => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  public setOnline(online: boolean): void {
    this.online = online;
    this.listeners.forEach((listener) => listener(online));
  }

  public get listenerCount(): number {
    return this.listeners.size;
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

function resyncEnvelope(currentSequence: number) {
  return JSON.stringify({
    version: 1,
    event_id: "connection-resync",
    type: "connection.resync_required",
    sequence: 0,
    occurred_at: "2026-07-13T12:00:00.000Z",
    data: { current_sequence: currentSequence, reason: "cursor_out_of_range" },
  });
}

describe("typed realtime client", () => {
  it("resets the replay cursor between explicit sessions without dropping the new account event", async () => {
    const sockets: FakeSocket[] = [];
    const urls: string[] = [];
    const client = new RealtimeClient({
      url: "wss://chat.example/realtime",
      token: async () => "session-token",
      scheduler: new ManualScheduler(),
      connectivity: new FakeConnectivity(),
      socketFactory: (url) => {
        urls.push(url);
        const socket = new FakeSocket();
        sockets.push(socket);
        return socket;
      },
    });
    const events = vi.fn();
    client.subscribe(events);
    await client.connect();
    sockets[0]!.emit("open");
    sockets[0]!.emit("message", validEnvelope(1, "first-account-event"));
    await client.disconnect();
    expect(client.cursor).toBe(0);
    await client.connect();
    expect(new URL(urls[1]!).searchParams.get("after")).toBe("0");
    sockets[1]!.emit("open");
    sockets[1]!.emit("message", validEnvelope(1, "second-account-event"));
    expect(events).toHaveBeenCalledTimes(2);
    await client.disconnect();
  });
  it("sends supported presence changes only while connected", async () => {
    const socket = new FakeSocket();
    const client = new RealtimeClient({
      url: "wss://chat.example/realtime",
      token: async () => "scoped-access-token",
      socketFactory: () => socket,
      scheduler: new ManualScheduler(),
      connectivity: new FakeConnectivity(),
      requestId: () => "presence-request",
    });

    await client.connect();
    await expect(client.setPresence("online")).resolves.toBe(false);
    socket.emit("open");
    socket.emit("message", readyEnvelope());

    await expect(client.setPresence("dnd")).resolves.toBe(true);
    expect(JSON.parse(socket.sent.at(-1)!)).toEqual({
      op: "presence.update",
      status: "dnd",
      request_id: "presence-request",
    });
    await client.disconnect();
  });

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
      targetKind: (scopeId) => (scopeId.startsWith("channel-") ? "channel" : "conversation"),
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
    socket.emit("message", JSON.parse(validEnvelope(5, "event-object")));
    expect(events).toHaveLength(2);
    await client.sendTyping("dm-niko", true);
    expect(JSON.parse(socket.sent.at(-1)!)).toEqual({
      op: "typing.start",
      conversation_id: "dm-niko",
      request_id: "request-1",
    });
    await client.sendTyping("channel-lobby", false);
    expect(JSON.parse(socket.sent.at(-1)!)).toEqual({
      op: "typing.stop",
      channel_id: "channel-lobby",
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

  it("pauses while offline and reconnects once when connectivity returns", async () => {
    const sockets: FakeSocket[] = [];
    const scheduler = new ManualScheduler();
    const connectivity = new FakeConnectivity();
    const client = new RealtimeClient({
      url: "wss://chat.example/realtime",
      token: async () => "token",
      socketFactory: () => {
        const socket = new FakeSocket();
        sockets.push(socket);
        return socket;
      },
      scheduler,
      connectivity,
    });

    await client.connect();
    sockets[0]!.emit("open");
    sockets[0]!.emit("message", readyEnvelope());
    expect(connectivity.listenerCount).toBe(1);

    connectivity.setOnline(false);
    expect(client.getState()).toBe("offline");
    expect(scheduler.size).toBe(0);
    expect(sockets[0]!.closes).toContainEqual({ code: 1000, reason: "network offline" });
    sockets[0]!.emit("close");
    expect(scheduler.size).toBe(0);

    connectivity.setOnline(true);
    connectivity.setOnline(true);
    await Promise.resolve();
    await Promise.resolve();
    expect(client.getState()).toBe("reconnecting");
    expect(sockets).toHaveLength(2);
    sockets[1]!.emit("open");
    sockets[1]!.emit("message", readyEnvelope());
    expect(client.getState()).toBe("connected");
    await client.sendTyping("dm-niko", true);
    expect((JSON.parse(sockets[1]!.sent.at(-1)!) as { request_id: unknown }).request_id).toEqual(
      expect.any(String),
    );

    await client.disconnect();
    expect(connectivity.listenerCount).toBe(0);
    connectivity.setOnline(false);
    expect(client.getState()).toBe("idle");
  });

  it("bounds failures before authenticated readiness and resets only after ready", async () => {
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
      reconnectPolicy: { baseDelayMs: 10, maxDelayMs: 20, jitterRatio: 0, maxAttempts: 2 },
    });

    await client.connect();
    sockets[0]!.emit("open");
    sockets[0]!.emit("close");
    scheduler.runNext();
    await Promise.resolve();
    sockets[1]!.emit("open");
    sockets[1]!.emit("close");
    scheduler.runNext();
    await Promise.resolve();
    sockets[2]!.emit("open");
    sockets[2]!.emit("close");
    expect(client.getState()).toBe("failed");
    expect(scheduler.scheduledDelays.filter((delay) => delay <= 20)).toEqual([10, 20]);

    await client.connect();
    expect(sockets).toHaveLength(4);
    sockets[3]!.emit("open");
    sockets[3]!.emit("message", readyEnvelope());
    sockets[3]!.emit("close");
    expect(client.getState()).toBe("reconnecting");
    expect(scheduler.scheduledDelays.at(-1)).toBe(10);
    await client.disconnect();
  });

  it("advances the reconnect cursor after a server-directed resync", async () => {
    const sockets: FakeSocket[] = [];
    const handshakes: string[] = [];
    const scheduler = new ManualScheduler();
    const resync = vi.fn();
    const client = new RealtimeClient({
      url: "wss://chat.example/realtime",
      token: async () => "token",
      socketFactory: (url) => {
        const socket = new FakeSocket();
        sockets.push(socket);
        handshakes.push(url);
        return socket;
      },
      scheduler,
      initialSequence: 4,
      onResyncRequired: resync,
      random: () => 0.5,
    });

    await client.connect();
    sockets[0]!.emit("open");
    sockets[0]!.emit("message", resyncEnvelope(12));
    expect(resync).toHaveBeenCalledWith(5, 12);
    expect(client.cursor).toBe(12);
    expect(sockets[0]!.closes).toContainEqual({ code: 4001, reason: "server resync required" });
    sockets[0]!.emit("close");
    scheduler.runNext();
    await Promise.resolve();
    expect(handshakes).toEqual([
      "wss://chat.example/realtime?after=4",
      "wss://chat.example/realtime?after=12",
    ]);
    await client.disconnect();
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
    expect(socket.closes).toContainEqual({ code: 4002, reason: "transport error" });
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
