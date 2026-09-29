import { z } from "zod";
import { create } from "zustand";

import {
  createNotificationMute,
  defaultNotificationPolicy,
  type NotificationMode,
  type NotificationMuteDuration,
  type NotificationPolicy,
} from "../domain/notifications";

const storageKey = "orbitchat.notification-policies.v1";
const modeSchema = z.enum(["all", "mentions", "none"]);
const muteSchema = z.object({ until: z.number().int().nonnegative().nullable() });
const policiesSchema = z.record(
  z.string(),
  z.object({
    enabled: z.boolean(),
    preview: z.boolean(),
    mode: modeSchema,
    overrides: z.record(z.string(), modeSchema),
    mutes: z.record(z.string(), muteSchema).default({}),
  }),
);

function pruneExpiredMutes(
  policies: Record<string, NotificationPolicy>,
  now: number,
): { policies: Record<string, NotificationPolicy>; changed: boolean } {
  let changed = false;
  const next: Record<string, NotificationPolicy> = {};
  for (const [userId, policy] of Object.entries(policies)) {
    const mutes = Object.fromEntries(
      Object.entries(policy.mutes).filter(([, mute]) => {
        const active = mute.until === null || mute.until > now;
        if (!active) changed = true;
        return active;
      }),
    );
    next[userId] =
      Object.keys(mutes).length === Object.keys(policy.mutes).length
        ? policy
        : { ...policy, mutes };
  }
  return { policies: changed ? next : policies, changed };
}

function loadNotificationState(now = Date.now()): {
  policies: Record<string, NotificationPolicy>;
  storageError: boolean;
} {
  let serialized: string | null;
  try {
    serialized = localStorage.getItem(storageKey);
  } catch {
    return { policies: {}, storageError: true };
  }
  if (serialized === null) return { policies: {}, storageError: false };

  let stored: unknown;
  try {
    stored = JSON.parse(serialized);
  } catch {
    return { policies: {}, storageError: false };
  }
  const parsed = policiesSchema.safeParse(stored);
  if (!parsed.success) return { policies: {}, storageError: false };

  const pruned = pruneExpiredMutes(parsed.data, now);
  if (!pruned.changed) return { policies: parsed.data, storageError: false };
  try {
    localStorage.setItem(storageKey, JSON.stringify(pruned.policies));
    return { policies: pruned.policies, storageError: false };
  } catch {
    return { policies: pruned.policies, storageError: true };
  }
}

export function readNotificationPolicies(now = Date.now()): Record<string, NotificationPolicy> {
  return loadNotificationState(now).policies;
}

interface NotificationState {
  policies: Record<string, NotificationPolicy>;
  storageError: boolean;
  updatePolicy: (
    userId: string,
    update: Partial<Omit<NotificationPolicy, "overrides" | "mutes">>,
  ) => void;
  setOverride: (userId: string, key: string, mode: NotificationMode | "inherit") => void;
  setMute: (
    userId: string,
    key: string,
    duration: NotificationMuteDuration | null,
    now?: number,
  ) => void;
}

export const useNotifications = create<NotificationState>((set) => {
  let expiryTimer: ReturnType<typeof setTimeout> | undefined;
  let scheduledExpiry: number | undefined;
  let timerGeneration = 0;
  const save = (policies: Record<string, NotificationPolicy>) => {
    try {
      localStorage.setItem(storageKey, JSON.stringify(policies));
      return { policies, storageError: false };
    } catch {
      return { policies, storageError: true };
    }
  };
  const scheduleNextExpiry = (policies: Record<string, NotificationPolicy>) => {
    const now = Date.now();
    let nextExpiry = Number.POSITIVE_INFINITY;
    for (const policy of Object.values(policies)) {
      for (const mute of Object.values(policy.mutes)) {
        if (mute.until !== null && mute.until > now && mute.until < nextExpiry)
          nextExpiry = mute.until;
      }
    }
    if (nextExpiry === scheduledExpiry && expiryTimer !== undefined) return;
    if (expiryTimer !== undefined) clearTimeout(expiryTimer);
    expiryTimer = undefined;
    scheduledExpiry = Number.isFinite(nextExpiry) ? nextExpiry : undefined;
    const generation = ++timerGeneration;
    if (scheduledExpiry === undefined) return;

    expiryTimer = setTimeout(
      () => {
        if (generation !== timerGeneration) return;
        expiryTimer = undefined;
        scheduledExpiry = undefined;
        set((state) => {
          const pruned = pruneExpiredMutes(state.policies, Date.now());
          const next = pruned.changed ? save(pruned.policies) : state;
          scheduleNextExpiry(next.policies);
          return next;
        });
      },
      Math.max(0, nextExpiry - now),
    );
  };
  const initial = loadNotificationState();
  scheduleNextExpiry(initial.policies);
  return {
    ...initial,
    updatePolicy: (userId, update) =>
      set((state) => {
        const next = save({
          ...state.policies,
          [userId]: { ...(state.policies[userId] ?? defaultNotificationPolicy), ...update },
        });
        scheduleNextExpiry(next.policies);
        return next;
      }),
    setOverride: (userId, key, mode) =>
      set((state) => {
        const policy = state.policies[userId] ?? defaultNotificationPolicy;
        const overrides = { ...policy.overrides };
        if (mode === "inherit") delete overrides[key];
        else overrides[key] = mode;
        const next = save({ ...state.policies, [userId]: { ...policy, overrides } });
        scheduleNextExpiry(next.policies);
        return next;
      }),
    setMute: (userId, key, duration, now = Date.now()) =>
      set((state) => {
        const policy = state.policies[userId] ?? defaultNotificationPolicy;
        const mutes = { ...policy.mutes };
        if (duration === null) delete mutes[key];
        else mutes[key] = createNotificationMute(duration, now);
        const next = save({ ...state.policies, [userId]: { ...policy, mutes } });
        scheduleNextExpiry(next.policies);
        return next;
      }),
  };
});
