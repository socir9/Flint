import { z } from "zod";
import { create } from "zustand";

import {
  defaultNotificationPolicy,
  type NotificationMode,
  type NotificationPolicy,
} from "../domain/notifications";

const storageKey = "orbitchat.notification-policies.v1";
const modeSchema = z.enum(["all", "mentions", "none"]);
const policiesSchema = z.record(
  z.string(),
  z.object({
    enabled: z.boolean(),
    preview: z.boolean(),
    mode: modeSchema,
    overrides: z.record(z.string(), modeSchema),
  }),
);

export function readNotificationPolicies(): Record<string, NotificationPolicy> {
  try {
    return policiesSchema.parse(JSON.parse(localStorage.getItem(storageKey) ?? "{}"));
  } catch {
    return {};
  }
}

interface NotificationState {
  policies: Record<string, NotificationPolicy>;
  storageError: boolean;
  updatePolicy: (userId: string, update: Partial<Omit<NotificationPolicy, "overrides">>) => void;
  setOverride: (userId: string, key: string, mode: NotificationMode | "inherit") => void;
}

export const useNotifications = create<NotificationState>((set) => {
  const save = (policies: Record<string, NotificationPolicy>) => {
    try {
      localStorage.setItem(storageKey, JSON.stringify(policies));
      return { policies, storageError: false };
    } catch {
      return { policies, storageError: true };
    }
  };
  return {
    policies: readNotificationPolicies(),
    storageError: false,
    updatePolicy: (userId, update) =>
      set((state) =>
        save({
          ...state.policies,
          [userId]: { ...(state.policies[userId] ?? defaultNotificationPolicy), ...update },
        }),
      ),
    setOverride: (userId, key, mode) =>
      set((state) => {
        const policy = state.policies[userId] ?? defaultNotificationPolicy;
        const overrides = { ...policy.overrides };
        if (mode === "inherit") delete overrides[key];
        else overrides[key] = mode;
        return save({ ...state.policies, [userId]: { ...policy, overrides } });
      }),
  };
});
