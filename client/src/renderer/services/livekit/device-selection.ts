import { z } from "zod";

import type { CallSnapshot, MediaDevice } from "../../domain/models";

type SelectedDevices = CallSnapshot["selectedDevices"];

const storageKey = "orbitchat.media-device-preferences.v1";
const deviceId = z
  .string()
  .min(1)
  .max(256)
  .refine((value) => {
    for (const character of value) {
      const code = character.charCodeAt(0);
      if (code < 32 || code === 127) return false;
    }
    return true;
  });
const preferences = z
  .object({
    microphoneId: deviceId.optional(),
    speakerId: deviceId.optional(),
    cameraId: deviceId.optional(),
  })
  .strict();

function readStoredPreferences(): Record<string, SelectedDevices> {
  const stored = Object.create(null) as Record<string, SelectedDevices>;
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(storageKey) ?? "{}");
    if (!raw || typeof raw !== "object" || Array.isArray(raw)) return stored;
    for (const [accountId, value] of Object.entries(raw)) {
      if (!validDeviceId(accountId)) continue;
      const entry = preferences.safeParse(value);
      if (entry.success) {
        stored[accountId] = {
          ...(entry.data.microphoneId ? { microphoneId: entry.data.microphoneId } : {}),
          ...(entry.data.speakerId ? { speakerId: entry.data.speakerId } : {}),
          ...(entry.data.cameraId ? { cameraId: entry.data.cameraId } : {}),
        };
      }
    }
  } catch {
    return stored;
  }
  return stored;
}

export const deviceKey = {
  audioinput: "microphoneId",
  audiooutput: "speakerId",
  videoinput: "cameraId",
} as const;

export function validDeviceId(value: string): boolean {
  return deviceId.safeParse(value).success;
}

export function resolveDevices(
  preferred: SelectedDevices,
  devices: MediaDevice[],
  outputSupported: boolean,
): SelectedDevices {
  const result: SelectedDevices = {};
  for (const kind of ["audioinput", "audiooutput", "videoinput"] as const) {
    if (kind === "audiooutput" && !outputSupported) continue;
    const available = devices.filter((device) => device.kind === kind && validDeviceId(device.id));
    const wanted = preferred[deviceKey[kind]];
    const effective = available.find((device) => device.id === wanted) ?? available[0];
    if (effective) result[deviceKey[kind]] = effective.id;
  }
  return result;
}

export class DevicePreferences {
  private accountId: string | null = null;
  private preferred: SelectedDevices = {};

  public get(): SelectedDevices {
    return { ...this.preferred };
  }

  public setAccount(accountId: string | null): void {
    this.accountId = accountId && validDeviceId(accountId) ? accountId : null;
    this.preferred = {};
    if (!this.accountId) return;
    const saved = readStoredPreferences()[this.accountId];
    this.preferred = { ...saved };
  }

  public select(kind: MediaDevice["kind"], id: string): void {
    if (!this.accountId || !validDeviceId(id)) return;
    this.preferred = { ...this.preferred, [deviceKey[kind]]: id };
    try {
      const stored = readStoredPreferences();
      localStorage.setItem(
        storageKey,
        JSON.stringify({ ...stored, [this.accountId]: this.preferred }),
      );
    } catch {
      // The in-memory preference remains usable when local storage is unavailable.
    }
  }
}
