function abortError(signal?: AbortSignal): Error {
  const reason: unknown = signal?.reason;
  return reason instanceof Error ? reason : new DOMException("Operation cancelled", "AbortError");
}

/** Bounded asynchronous work; callers pass the signal through to their I/O. */
export class AsyncGate {
  private active = 0;
  private readonly queue: Array<() => void> = [];
  public constructor(
    private readonly concurrency: number,
    private readonly capacity: number,
  ) {
    if (
      !Number.isInteger(concurrency) ||
      concurrency < 1 ||
      !Number.isInteger(capacity) ||
      capacity < 0
    )
      throw new RangeError("Invalid concurrency limits");
  }
  public run<T>(task: () => Promise<T>, signal?: AbortSignal): Promise<T> {
    if (signal?.aborted) return Promise.reject(abortError(signal));
    if (this.active >= this.concurrency && this.queue.length >= this.capacity)
      return Promise.reject(new Error("Too much work is queued. Please try again shortly."));
    return new Promise<T>((resolve, reject) => {
      const abort = () => {
        const index = this.queue.indexOf(start);
        if (index >= 0) this.queue.splice(index, 1);
        reject(abortError(signal));
      };
      const start = () => {
        signal?.removeEventListener("abort", abort);
        if (signal?.aborted) {
          reject(abortError(signal));
          this.queue.shift()?.();
          return;
        }
        this.active++;
        void Promise.resolve()
          .then(task)
          .then(resolve, reject)
          .finally(() => {
            this.active--;
            this.queue.shift()?.();
          });
      };
      if (this.active < this.concurrency) start();
      else {
        this.queue.push(start);
        signal?.addEventListener("abort", abort, { once: true });
      }
    });
  }
}

/** Fixed worker count and a macrotask yield every eight items keep rendering schedulable. */
export async function mapConcurrent<T, R>(
  items: readonly T[],
  map: (item: T, index: number) => Promise<R>,
  concurrency = 4,
  signal?: AbortSignal,
): Promise<R[]> {
  if (!Number.isInteger(concurrency) || concurrency < 1 || concurrency > 16)
    throw new RangeError("Concurrency must be between 1 and 16");
  const results = new Array<R>(items.length);
  let cursor = 0;
  let stopped = false;
  await Promise.all(
    Array.from({ length: Math.min(concurrency, items.length) }, async () => {
      let completed = 0;
      try {
        while (!stopped && cursor < items.length) {
          signal?.throwIfAborted();
          const index = cursor++;
          results[index] = await map(items[index]!, index);
          if (++completed % 8 === 0) await new Promise<void>((resolve) => setTimeout(resolve, 0));
        }
      } catch (error) {
        stopped = true;
        throw error;
      }
    }),
  );
  return results;
}
