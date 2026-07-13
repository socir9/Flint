import type { RealtimeEnvelopeContract } from "../../generated/contract";

export type SequenceResult =
  | { kind: "applied"; sequence: number }
  | { kind: "duplicate"; sequence: number }
  | { kind: "gap"; expected: number; received: number }
  | { kind: "unsupported-version"; version: number };

export class EventSequencer {
  private highestSequence: number;
  private readonly seenIds = new Set<string>();
  private readonly seenOrder: string[] = [];

  public constructor(
    initialSequence = 0,
    private readonly deduplicationLimit = 2_048,
  ) {
    if (!Number.isInteger(initialSequence) || initialSequence < 0)
      throw new Error("Invalid initial sequence");
    if (!Number.isInteger(deduplicationLimit) || deduplicationLimit < 1)
      throw new Error("Invalid deduplication limit");
    this.highestSequence = initialSequence;
  }

  public process(event: RealtimeEnvelopeContract): SequenceResult {
    if (event.version !== 1) return { kind: "unsupported-version", version: Number(event.version) };
    if (this.seenIds.has(event.event_id) || event.sequence <= this.highestSequence) {
      return { kind: "duplicate", sequence: event.sequence };
    }
    const expected = this.highestSequence + 1;
    if (event.sequence !== expected) return { kind: "gap", expected, received: event.sequence };
    this.highestSequence = event.sequence;
    this.remember(event.event_id);
    return { kind: "applied", sequence: event.sequence };
  }

  public get cursor(): number {
    return this.highestSequence;
  }

  public reset(sequence: number): void {
    if (!Number.isInteger(sequence) || sequence < 0) throw new Error("Invalid reset sequence");
    this.highestSequence = sequence;
    this.seenIds.clear();
    this.seenOrder.length = 0;
  }

  private remember(id: string): void {
    this.seenIds.add(id);
    this.seenOrder.push(id);
    if (this.seenOrder.length <= this.deduplicationLimit) return;
    this.seenIds.delete(this.seenOrder.shift()!);
  }
}
