export interface ReconnectPolicy {
  baseDelayMs: number;
  maxDelayMs: number;
  jitterRatio: number;
  maxAttempts: number;
}

export const defaultReconnectPolicy: ReconnectPolicy = {
  baseDelayMs: 500,
  maxDelayMs: 30_000,
  jitterRatio: 0.2,
  maxAttempts: Number.POSITIVE_INFINITY,
};

export function reconnectDelay(
  attempt: number,
  policy: ReconnectPolicy = defaultReconnectPolicy,
  random: () => number = Math.random,
): number {
  if (!Number.isInteger(attempt) || attempt < 0)
    throw new Error("Reconnect attempt must be a non-negative integer");
  if (policy.baseDelayMs <= 0 || policy.maxDelayMs < policy.baseDelayMs)
    throw new Error("Invalid reconnect delay policy");
  if (policy.jitterRatio < 0 || policy.jitterRatio > 1)
    throw new Error("Invalid reconnect jitter policy");
  const exponential = Math.min(policy.maxDelayMs, policy.baseDelayMs * 2 ** attempt);
  const normalizedRandom = Math.min(1, Math.max(0, random()));
  const jitter = exponential * policy.jitterRatio * (normalizedRandom * 2 - 1);
  return Math.min(policy.maxDelayMs, Math.max(0, Math.round(exponential + jitter)));
}

export function canReconnect(
  attempt: number,
  policy: ReconnectPolicy = defaultReconnectPolicy,
): boolean {
  return attempt < policy.maxAttempts;
}
