export interface TypingScheduler {
  now(): number;
  setTimeout(callback: () => void, delayMs: number): unknown;
  clearTimeout(handle: unknown): void;
}

export class TypingThrottle {
  private lastSentAt = Number.NEGATIVE_INFINITY;
  private stopTimer: unknown;

  public constructor(
    private readonly send: (typing: boolean) => void,
    private readonly scheduler: TypingScheduler,
    private readonly throttleMs = 3_000,
    private readonly stopAfterMs = 5_000,
  ) {}

  public input(): void {
    const now = this.scheduler.now();
    if (now - this.lastSentAt >= this.throttleMs) {
      this.lastSentAt = now;
      this.send(true);
    }
    if (this.stopTimer !== undefined) this.scheduler.clearTimeout(this.stopTimer);
    this.stopTimer = this.scheduler.setTimeout(() => {
      this.stopTimer = undefined;
      this.send(false);
    }, this.stopAfterMs);
  }

  public stop(): void {
    if (this.stopTimer !== undefined) this.scheduler.clearTimeout(this.stopTimer);
    this.stopTimer = undefined;
    this.send(false);
  }
}
