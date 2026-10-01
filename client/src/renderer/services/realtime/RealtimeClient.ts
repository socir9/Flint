import type { RealtimeConnectionState } from "../../domain/models";
import {
  REALTIME_SUBPROTOCOL,
  REALTIME_TOKEN_PROTOCOL_PREFIX,
  type RealtimeCommand,
  type RealtimeEnvelope,
  type RealtimePresenceStatus,
} from "../../generated/realtime";
import { realtimeEnvelopeSchema, realtimeErrorSchema } from "../../generated/realtime-runtime";
import type { RealtimeEvent } from "../ports";
import {
  canReconnect,
  defaultReconnectPolicy,
  reconnectDelay,
  type ReconnectPolicy,
} from "./reconnect";
import { EventSequencer } from "./sequence";

interface SocketEventMap {
  open: Event;
  close: CloseEvent;
  error: Event;
  message: MessageEvent<unknown>;
}

export interface SocketLike {
  readonly readyState: number;
  addEventListener<K extends keyof SocketEventMap>(
    type: K,
    listener: (event: SocketEventMap[K]) => void,
  ): void;
  removeEventListener<K extends keyof SocketEventMap>(
    type: K,
    listener: (event: SocketEventMap[K]) => void,
  ): void;
  send(data: string): void;
  close(code?: number, reason?: string): void;
}

export interface RealtimeScheduler {
  setTimeout(callback: () => void, delayMs: number): unknown;
  clearTimeout(handle: unknown): void;
}

export interface RealtimeConnectivity {
  isOnline(): boolean;
  subscribe(listener: (online: boolean) => void): () => void;
}

const browserScheduler: RealtimeScheduler = {
  setTimeout: (callback, delayMs) => window.setTimeout(callback, delayMs),
  clearTimeout: (handle) => window.clearTimeout(handle as number),
};

const browserConnectivity: RealtimeConnectivity = {
  isOnline: () => navigator.onLine,
  subscribe: (listener) => {
    const onOnline = () => listener(true);
    const onOffline = () => listener(false);
    window.addEventListener("online", onOnline);
    window.addEventListener("offline", onOffline);
    return () => {
      window.removeEventListener("online", onOnline);
      window.removeEventListener("offline", onOffline);
    };
  },
};

export interface RealtimeClientOptions {
  url: string;
  token: () => Promise<string>;
  socketFactory?: (url: string, protocols: string[]) => SocketLike;
  scheduler?: RealtimeScheduler;
  connectivity?: RealtimeConnectivity;
  random?: () => number;
  reconnectPolicy?: ReconnectPolicy;
  heartbeatMs?: number;
  initialSequence?: number;
  onResyncRequired?: (expected: number, received: number) => void;
  targetKind?: (scopeId: string) => "channel" | "conversation";
  normalizeEvent?: (event: RealtimeEnvelope) => RealtimeEnvelope;
  requestId?: () => string;
}

export class RealtimeClient {
  private readonly sequencer: EventSequencer;
  private readonly scheduler: RealtimeScheduler;
  private readonly connectivity: RealtimeConnectivity;
  private readonly reconnectPolicy: ReconnectPolicy;
  private readonly socketFactory: (url: string, protocols: string[]) => SocketLike;
  private readonly random: () => number;
  private readonly heartbeatMs: number;
  private socket: SocketLike | null = null;
  private reconnectTimer: unknown;
  private heartbeatTimer: unknown;
  private unsubscribeConnectivity: (() => void) | undefined;
  private stopped = true;
  private online = true;
  private attempt = 0;
  private generation = 0;
  private state: RealtimeConnectionState = "idle";
  private readonly listeners = new Set<(event: RealtimeEvent) => void>();
  private readonly stateListeners = new Set<(state: RealtimeConnectionState) => void>();

  public constructor(private readonly options: RealtimeClientOptions) {
    this.sequencer = new EventSequencer(options.initialSequence ?? 0);
    this.scheduler = options.scheduler ?? browserScheduler;
    this.connectivity = options.connectivity ?? browserConnectivity;
    this.reconnectPolicy = options.reconnectPolicy ?? defaultReconnectPolicy;
    this.socketFactory =
      options.socketFactory ?? ((url, protocols) => new WebSocket(url, protocols));
    this.random = options.random ?? Math.random;
    this.heartbeatMs = options.heartbeatMs ?? 20_000;
  }

  public get connectionState(): RealtimeConnectionState {
    return this.state;
  }

  public get cursor(): number {
    return this.sequencer.cursor;
  }

  public getState(): RealtimeConnectionState {
    return this.state;
  }

  public subscribe(listener: (event: RealtimeEvent) => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  public subscribeState(listener: (state: RealtimeConnectionState) => void): () => void {
    this.stateListeners.add(listener);
    listener(this.state);
    return () => this.stateListeners.delete(listener);
  }

  public async connect(): Promise<void> {
    if (!this.stopped && ["connecting", "connected", "reconnecting"].includes(this.state)) return;
    this.stopped = false;
    this.attempt = 0;
    this.generation += 1;
    this.startConnectivitySubscription();
    if (!this.online) {
      this.setState("offline");
      return;
    }
    await this.open(this.generation, false);
  }

  public disconnect(): Promise<void> {
    this.stopped = true;
    this.generation += 1;
    this.cancelTimers();
    this.detachSocket(1000, "client shutdown");
    this.unsubscribeConnectivity?.();
    this.unsubscribeConnectivity = undefined;
    this.sequencer.reset(0);
    this.setState("idle");
    return Promise.resolve();
  }

  public async setPresence(status: Exclude<RealtimePresenceStatus, "offline">): Promise<boolean> {
    if (this.socket?.readyState !== 1) return false;
    this.sendCommand({ op: "presence.update", status });
    return true;
  }

  public sendTyping(scopeId: string, typing: boolean): Promise<void> {
    if (this.socket?.readyState === 1) {
      const target = this.options.targetKind?.(scopeId) ?? "conversation";
      this.sendCommand({
        op: typing ? "typing.start" : "typing.stop",
        ...(target === "channel" ? { channel_id: scopeId } : { conversation_id: scopeId }),
      });
    }
    return Promise.resolve();
  }

  private async open(generation: number, reconnecting: boolean): Promise<void> {
    if (this.stopped || !this.online || generation !== this.generation) return;
    this.setState(reconnecting ? "reconnecting" : "connecting");
    let token: string;
    try {
      token = await this.options.token();
    } catch {
      this.scheduleReconnect(generation);
      return;
    }
    if (this.stopped || !this.online || generation !== this.generation) return;
    const url = new URL(this.options.url);
    url.searchParams.set("after", String(this.sequencer.cursor));
    let socket: SocketLike;
    try {
      socket = this.socketFactory(url.toString(), [
        REALTIME_SUBPROTOCOL,
        `${REALTIME_TOKEN_PROTOCOL_PREFIX}${token}`,
      ]);
    } catch {
      this.scheduleReconnect(generation);
      return;
    }
    this.socket = socket;

    const onOpen = () => {
      if (socket !== this.socket || this.stopped) return;
      this.scheduleHeartbeat(socket);
    };
    const onMessage = (event: MessageEvent<unknown>) => this.handleMessage(socket, event.data);
    const onClose = () => {
      this.removeSocketListeners(socket, onOpen, onMessage, onClose, onError);
      if (socket !== this.socket) return;
      this.socket = null;
      this.cancelHeartbeat();
      if (!this.stopped && this.online) this.scheduleReconnect(generation);
    };
    const onError = () => {
      if (socket === this.socket && socket.readyState < 2) socket.close(4002, "transport error");
    };
    socket.addEventListener("open", onOpen);
    socket.addEventListener("message", onMessage);
    socket.addEventListener("close", onClose);
    socket.addEventListener("error", onError);
  }

  private handleMessage(socket: SocketLike, raw: unknown): void {
    if (socket !== this.socket) return;
    let parsedRaw: unknown;
    try {
      parsedRaw = typeof raw === "string" ? JSON.parse(raw) : raw;
    } catch {
      return;
    }
    const parsedError = realtimeErrorSchema.safeParse(parsedRaw);
    if (parsedError.success) return;
    const parsed = realtimeEnvelopeSchema.safeParse(parsedRaw);
    if (!parsed.success) return;
    const event = parsed.data;
    if (event.sequence === 0) {
      if (event.type === "connection.ready") {
        this.attempt = 0;
        this.setState("connected");
      } else if (event.type === "connection.resync_required") {
        const currentSequence = event.data.current_sequence;
        if (Number.isInteger(currentSequence) && Number(currentSequence) >= 0) {
          this.options.onResyncRequired?.(this.sequencer.cursor + 1, Number(currentSequence));
          this.sequencer.reset(Number(currentSequence));
        }
        this.dispatch(event);
        socket.close(4001, "server resync required");
        return;
      }
      this.dispatch(event);
      return;
    }
    const result = this.sequencer.process(event);
    if (result.kind === "gap") {
      this.options.onResyncRequired?.(result.expected, result.received);
      socket.close(4001, "sequence gap");
      return;
    }
    if (result.kind !== "applied") return;
    this.dispatch(event);
    this.sendCommand({ op: "ack", sequence: result.sequence });
  }

  private dispatch(input: RealtimeEnvelope): void {
    const envelope = this.options.normalizeEvent?.(input) ?? input;
    const event: RealtimeEvent = {
      id: envelope.event_id,
      type: envelope.type,
      sequence: envelope.sequence,
      data: envelope.data,
    };
    this.listeners.forEach((listener) => listener(event));
  }

  private scheduleHeartbeat(socket: SocketLike): void {
    this.cancelHeartbeat();
    this.heartbeatTimer = this.scheduler.setTimeout(() => {
      if (socket === this.socket && !this.stopped && socket.readyState === 1) {
        this.sendCommand({ op: "heartbeat" });
        this.scheduleHeartbeat(socket);
      }
    }, this.heartbeatMs);
  }

  private sendCommand(command: RealtimeCommand): void {
    if (this.socket?.readyState !== 1) return;
    this.socket.send(
      JSON.stringify({
        ...command,
        request_id: this.options.requestId?.() ?? crypto.randomUUID(),
      }),
    );
  }

  private scheduleReconnect(generation: number): void {
    if (this.stopped || generation !== this.generation || this.reconnectTimer !== undefined) return;
    if (!this.online) {
      this.setState("offline");
      return;
    }
    if (!canReconnect(this.attempt, this.reconnectPolicy)) {
      this.setState("failed");
      return;
    }
    const delay = reconnectDelay(this.attempt, this.reconnectPolicy, this.random);
    this.attempt += 1;
    this.setState("reconnecting");
    this.reconnectTimer = this.scheduler.setTimeout(() => {
      this.reconnectTimer = undefined;
      void this.open(generation, true);
    }, delay);
  }

  private startConnectivitySubscription(): void {
    this.online = this.connectivity.isOnline();
    if (this.unsubscribeConnectivity) return;
    this.unsubscribeConnectivity = this.connectivity.subscribe((online) => {
      if (this.stopped || online === this.online) return;
      this.online = online;
      this.generation += 1;
      const generation = this.generation;
      this.cancelTimers();
      this.detachSocket(1000, online ? "network restored" : "network offline");
      if (!online) {
        this.setState("offline");
        return;
      }
      this.attempt = 0;
      void this.open(generation, true);
    });
  }

  private detachSocket(code: number, reason: string): void {
    const socket = this.socket;
    this.socket = null;
    if (socket && socket.readyState < 2) socket.close(code, reason);
  }

  private removeSocketListeners(
    socket: SocketLike,
    onOpen: (event: Event) => void,
    onMessage: (event: MessageEvent<unknown>) => void,
    onClose: (event: CloseEvent) => void,
    onError: (event: Event) => void,
  ): void {
    socket.removeEventListener("open", onOpen);
    socket.removeEventListener("message", onMessage);
    socket.removeEventListener("close", onClose);
    socket.removeEventListener("error", onError);
  }

  private setState(state: RealtimeConnectionState): void {
    if (this.state === state) return;
    this.state = state;
    this.stateListeners.forEach((listener) => listener(state));
  }

  private cancelHeartbeat(): void {
    if (this.heartbeatTimer !== undefined) this.scheduler.clearTimeout(this.heartbeatTimer);
    this.heartbeatTimer = undefined;
  }

  private cancelTimers(): void {
    if (this.reconnectTimer !== undefined) this.scheduler.clearTimeout(this.reconnectTimer);
    this.reconnectTimer = undefined;
    this.cancelHeartbeat();
  }
}
