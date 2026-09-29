import { z } from "zod";
import type { MicrophoneProcessingPreferences } from "../../domain/models";
import { validDeviceId } from "./device-selection";

const storageKey = "orbitchat.microphone-processing.v1";
export const defaultPushToTalkShortcut = {
  code: "KeyV",
  control: false,
  shift: false,
  alt: false,
  meta: false,
} as const;
export const pushToTalkShortcutSchema = z
  .object({
    code: z.string().regex(/^(Key[A-Z]|Digit[0-9]|Space|F([1-9]|1[0-2]))$/),
    control: z.boolean(),
    shift: z.boolean(),
    alt: z.boolean(),
    meta: z.boolean(),
  })
  .strict();

const schema = z
  .object({
    noiseSuppression: z.boolean(),
    echoCancellation: z.boolean(),
    sensitivityMode: z.enum(["automatic", "manual"]),
    threshold: z.number().finite().min(0.01).max(0.5),
    pushToTalkEnabled: z.boolean().default(false),
    pushToTalkShortcut: pushToTalkShortcutSchema.default(defaultPushToTalkShortcut),
  })
  .strict();

export const defaultMicrophoneProcessing: MicrophoneProcessingPreferences = {
  noiseSuppression: true,
  echoCancellation: true,
  sensitivityMode: "automatic",
  threshold: 0.1,
  pushToTalkEnabled: false,
  pushToTalkShortcut: { ...defaultPushToTalkShortcut },
};

export type MicrophoneProcessingSupport = {
  noiseSuppression: boolean;
  echoCancellation: boolean;
};

export function microphoneSupport(track: MediaStreamTrack): MicrophoneProcessingSupport {
  const supported = navigator.mediaDevices?.getSupportedConstraints?.();
  const capabilities = track.getCapabilities?.();
  return {
    noiseSuppression:
      supported?.noiseSuppression === true &&
      capabilities?.noiseSuppression?.includes(true) === true &&
      capabilities.noiseSuppression.includes(false),
    echoCancellation:
      supported?.echoCancellation === true &&
      capabilities?.echoCancellation?.includes(true) === true &&
      capabilities.echoCancellation.includes(false),
  };
}

function readStored(): Record<string, MicrophoneProcessingPreferences> {
  const stored = Object.create(null) as Record<string, MicrophoneProcessingPreferences>;
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(storageKey) ?? "{}");
    if (!raw || typeof raw !== "object" || Array.isArray(raw)) return stored;
    for (const [accountId, value] of Object.entries(raw)) {
      if (!validDeviceId(accountId)) continue;
      const parsed = schema.safeParse(value);
      if (parsed.success) stored[accountId] = parsed.data;
    }
  } catch {
    return stored;
  }
  return stored;
}

export class MicrophoneProcessingStore {
  private accountId: string | null = null;
  private current = { ...defaultMicrophoneProcessing };

  public setAccount(accountId: string | null): void {
    this.accountId = accountId && validDeviceId(accountId) ? accountId : null;
    this.current = {
      ...defaultMicrophoneProcessing,
      ...(this.accountId ? readStored()[this.accountId] : {}),
    };
  }

  public get(): MicrophoneProcessingPreferences {
    return { ...this.current };
  }

  public update(patch: Partial<MicrophoneProcessingPreferences>): boolean {
    const parsed = schema.safeParse({ ...this.current, ...patch });
    if (!parsed.success || !this.accountId) return false;
    this.current = parsed.data;
    try {
      localStorage.setItem(
        storageKey,
        JSON.stringify({ ...readStored(), [this.accountId]: this.current }),
      );
    } catch {
      // Retain the current session preference if device storage is unavailable.
    }
    return true;
  }
}

export class MicrophoneGate {
  private floor = 0.005;
  private above = 0;
  private below = 0;
  private active = false;

  public reset(): void {
    this.floor = 0.005;
    this.above = 0;
    this.below = 0;
    this.active = false;
  }

  public sample(
    level: number,
    preferences: MicrophoneProcessingPreferences,
  ): { active: boolean; threshold: number } {
    const value = Math.min(1, Math.max(0, Number.isFinite(level) ? level : 0));
    if (preferences.sensitivityMode === "automatic" && !this.active) {
      this.floor = this.floor * 0.95 + Math.min(value, this.floor * 1.5) * 0.05;
    }
    const threshold =
      preferences.sensitivityMode === "manual"
        ? preferences.threshold
        : Math.max(0.025, Math.min(0.5, this.floor * 3 + 0.015));
    this.above = value >= threshold ? this.above + 1 : 0;
    this.below = value < threshold * 0.75 ? this.below + 1 : 0;
    if (!this.active && this.above >= 2) this.active = true;
    if (this.active && this.below >= 5) this.active = false;
    return { active: this.active, threshold };
  }
}
