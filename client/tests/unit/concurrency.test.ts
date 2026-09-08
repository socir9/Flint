import { describe, expect, it } from "vitest";
import { AsyncGate, mapConcurrent } from "../../src/shared/concurrency";

describe("bounded asynchronous execution", () => {
  it("bounds active work and preserves input order while yielding to the event loop", async () => {
    let active = 0,
      peak = 0,
      heartbeats = 0;
    const timer = setInterval(() => heartbeats++, 0);
    try {
      const result = await mapConcurrent(
        Array.from({ length: 160 }, (_, i) => i),
        async (i) => {
          active++;
          peak = Math.max(peak, active);
          await Promise.resolve();
          active--;
          return i * 2;
        },
        4,
      );
      expect(peak).toBeLessThanOrEqual(4);
      expect(result).toEqual(Array.from({ length: 160 }, (_, i) => i * 2));
      expect(heartbeats).toBeGreaterThan(1);
    } finally {
      clearInterval(timer);
    }
  });
  it("rejects queue overflow, removes cancelled queued jobs, and releases failed slots", async () => {
    const gate = new AsyncGate(1, 1);
    let release!: () => void;
    const active = gate.run(
      () =>
        new Promise<void>((resolve) => {
          release = resolve;
        }),
    );
    await Promise.resolve();
    const controller = new AbortController();
    const queued = gate.run(async () => "cancelled task ran", controller.signal);
    const cancelled = expect(queued).rejects.toMatchObject({ name: "AbortError" });
    await expect(gate.run(async () => "overflow")).rejects.toThrow("queued");
    controller.abort();
    await cancelled;
    release();
    await active;
    await expect(
      gate.run(async () => {
        throw new Error("failure");
      }),
    ).rejects.toThrow("failure");
    await expect(gate.run(async () => 42)).resolves.toBe(42);
  });
  it("cancels mapping between items", async () => {
    const controller = new AbortController();
    let calls = 0;
    await expect(
      mapConcurrent(
        [1, 2, 3],
        async (value) => {
          calls++;
          controller.abort();
          return value;
        },
        1,
        controller.signal,
      ),
    ).rejects.toMatchObject({ name: "AbortError" });
    expect(calls).toBe(1);
  });
});

it("rejects invalid limits and already cancelled admission", async () => {
  expect(() => new AsyncGate(0, 1)).toThrow(RangeError);
  expect(() => new AsyncGate(1, -1)).toThrow(RangeError);
  await expect(mapConcurrent([], async () => 0, 17)).rejects.toThrow(RangeError);
  const controller = new AbortController();
  controller.abort();
  await expect(new AsyncGate(1, 1).run(async () => 1, controller.signal)).rejects.toMatchObject({
    name: "AbortError",
  });
});
