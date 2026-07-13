import { realtimeEnvelopeSchema, type RealtimeEnvelopeContract } from "../../generated/contract";
import type { RealtimeConnectionState } from "../../domain/models";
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

const browserScheduler: RealtimeScheduler = {
  setTimeout: (callback, delayMs) => window.setTimeout(callback, delayMs),
  clearTimeout: (handle) => window.clearTimeout(handle as number),
};

export interface RealtimeClientOptions {
  url: string;
  token: () => Promise<string>;
  socketFactory?: (url: string) => SocketLike;
  scheduler?: RealtimeScheduler;
  random?: () => number;
  reconnectPolicy?: ReconnectPolicy;
  heartbeatMs?: number;
  initialSequence?: number;
  onResyncRequired?: (expected: number, received: number) => void;
}

export class RealtimeClient {
  private readonly sequencer: EventSequencer;
  private readonly scheduler: RealtimeScheduler;
  private readonly reconnectPolicy: ReconnectPolicy;
  private readonly socketFactory: (url: string) => SocketLike;
  private readonly random: () => number;
  private readonly heartbeatMs: number;
  private socket: SocketLike | null = null;
  private reconnectTimer: unknown;
  private heartbeatTimer: unknown;
  private stopped = true;
  private attempt = 0;
  private generation = 0;
  private state: RealtimeConnectionState = "idle";
  private readonly listeners = new Set<(event: RealtimeEvent) => void>();
  private readonly stateListeners = new Set<(state: RealtimeConnectionState) => void>();

  public constructor(private readonly options: RealtimeClientOptions) {
    this.sequencer = new EventSequencer(options.initialSequence ?? 0);
    this.scheduler = options.scheduler ?? browserScheduler;
    this.reconnectPolicy = options.reconnectPolicy ?? defaultReconnectPolicy;
    this.socketFactory = options.socketFactory ?? ((url) => new WebSocket(url));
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
    await this.open(this.generation, false);
  }

  public disconnect(): Promise<void> {
    this.stopped = true;
    this.generation += 1;
    this.cancelTimers();
    this.detachSocket(1000, "client shutdown");
    this.setState("idle");
    return Promise.resolve();
  }

  public sendTyping(scopeId: string, typing: boolean): Promise<void> {
    if (this.socket?.readyState === 1) {
      this.socket.send(JSON.stringify({ type: "typing", scope_id: scopeId, typing }));
    }
    return Promise.resolve();
  }

  private async open(generation: number, reconnecting: boolean): Promise<void> {
    if (this.stopped || generation !== this.generation) return;
    this.setState(reconnecting ? "reconnecting" : "connecting");
    let token: string;
    try {
      token = await this.options.token();
    } catch {
      this.scheduleReconnect(generation);
      return;
    }
    if (this.stopped || generation !== this.generation) return;
    const socket = this.socketFactory(this.options.url);
    this.socket = socket;

    const onOpen = () => {
      if (socket !== this.socket || this.stopped) return;
      this.attempt = 0;
      this.setState("connected");
      socket.send(JSON.stringify({ type: "auth", token, cursor: this.sequencer.cursor }));
      this.scheduleHeartbeat(socket);
    };
    const onMessage = (event: MessageEvent<unknown>) => this.handleMessage(socket, event.data);
    const onClose = () => {
      this.removeSocketListeners(socket, onOpen, onMessage, onClose, onError);
      if (socket === this.socket) this.socket = null;
      this.cancelHeartbeat();
      if (!this.stopped) this.scheduleReconnect(generation);
    };
    const onError = () => {
      if (socket === this.socket && socket.readyState < 2) socket.close(1011, "transport error");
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
    const parsed = realtimeEnvelopeSchema.safeParse(parsedRaw);
    if (!parsed.success) return;
    const result = this.sequencer.process(parsed.data);
    if (result.kind === "gap") {
      this.options.onResyncRequired?.(result.expected, result.received);
      socket.send(JSON.stringify({ type: "resume", last_sequence: this.sequencer.cursor }));
      return;
    }
    if (result.kind !== "applied") return;
    this.dispatch(parsed.data);
    socket.send(JSON.stringify({ type: "ack", sequence: result.sequence }));
  }

  private dispatch(envelope: RealtimeEnvelopeContract): void {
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
        socket.send(JSON.stringify({ type: "ping", cursor: this.sequencer.cursor }));
        this.scheduleHeartbeat(socket);
      }
    }, this.heartbeatMs);
  }

  private scheduleReconnect(generation: number): void {
    if (this.stopped || generation !== this.generation) return;
    if (!canReconnect(this.attempt, this.reconnectPolicy)) {
      this.setState("failed");
      return;
    }
    const delay = reconnectDelay(this.attempt, this.reconnectPolicy, this.random);
    this.attempt += 1;
    this.setState("reconnecting");
    this.reconnectTimer = this.scheduler.setTimeout(() => void this.open(generation, true), delay);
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
