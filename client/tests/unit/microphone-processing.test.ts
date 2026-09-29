import { describe, expect, it, vi } from "vitest";

import {
  defaultPushToTalkShortcut,
  defaultMicrophoneProcessing,
  MicrophoneGate,
  MicrophoneProcessingStore,
} from "../../src/renderer/services/livekit/microphone-processing";

describe("microphone processing", () => {
  it("opens on the manual boundary, ignores lower levels, and releases without flapping", () => {
    const gate = new MicrophoneGate();
    const preferences = {
      ...defaultMicrophoneProcessing,
      sensitivityMode: "manual" as const,
      threshold: 0.1,
    };
    expect(gate.sample(0.099, preferences).active).toBe(false);
    expect(gate.sample(0.1, preferences).active).toBe(false);
    expect(gate.sample(0.101, preferences).active).toBe(true);
    for (let sample = 0; sample < 10; sample++)
      expect(gate.sample(0.09, preferences).active).toBe(true);
    for (let sample = 0; sample < 4; sample++)
      expect(gate.sample(0.01, preferences).active).toBe(true);
    expect(gate.sample(0.01, preferences).active).toBe(false);
  });

  it("calibrates above the noise floor and releases after silence", () => {
    const gate = new MicrophoneGate();
    for (let sample = 0; sample < 20; sample++)
      expect(gate.sample(0.01, defaultMicrophoneProcessing).active).toBe(false);
    expect(gate.sample(0.3, defaultMicrophoneProcessing).active).toBe(false);
    expect(gate.sample(0.3, defaultMicrophoneProcessing).active).toBe(true);
    for (let sample = 0; sample < 4; sample++)
      expect(gate.sample(0, defaultMicrophoneProcessing).active).toBe(true);
    expect(gate.sample(0, defaultMicrophoneProcessing).active).toBe(false);
    gate.reset();
    expect(gate.sample(0.3, defaultMicrophoneProcessing).active).toBe(false);
  });

  it("isolates accounts and rejects invalid persisted preferences", () => {
    const key = "orbitchat.microphone-processing.v1";
    localStorage.removeItem(key);
    const store = new MicrophoneProcessingStore();
    store.setAccount("account-a");
    expect(
      store.update({
        noiseSuppression: false,
        echoCancellation: false,
        sensitivityMode: "manual",
        threshold: 0.12,
        pushToTalkEnabled: true,
        pushToTalkShortcut: {
          code: "Digit2",
          control: false,
          shift: true,
          alt: false,
          meta: false,
        },
      }),
    ).toBe(true);
    expect(store.update({ threshold: Number.NaN })).toBe(false);
    store.setAccount("account-b");
    expect(store.get()).toEqual(defaultMicrophoneProcessing);
    store.setAccount("account-a");
    expect(store.get().threshold).toBe(0.12);
    expect(store.get().pushToTalkEnabled).toBe(true);
    expect(store.get().pushToTalkShortcut.code).toBe("Digit2");
    localStorage.setItem(
      key,
      JSON.stringify({ "account-a": { ...defaultMicrophoneProcessing, threshold: -1 } }),
    );
    store.setAccount("account-a");
    expect(store.get()).toEqual(defaultMicrophoneProcessing);
    localStorage.removeItem(key);
  });

  it("loads legacy account preferences with push-to-talk disabled and its default shortcut", () => {
    const key = "orbitchat.microphone-processing.v1";
    localStorage.setItem(
      key,
      JSON.stringify({
        "account-legacy": {
          noiseSuppression: true,
          echoCancellation: true,
          sensitivityMode: "automatic",
          threshold: 0.1,
        },
      }),
    );
    const store = new MicrophoneProcessingStore();

    store.setAccount("account-legacy");

    expect(store.get()).toEqual(defaultMicrophoneProcessing);
    expect(store.get().pushToTalkEnabled).toBe(false);
    expect(store.get().pushToTalkShortcut).toEqual(defaultPushToTalkShortcut);
    localStorage.removeItem(key);
  });

  it("rejects malformed accounts and storage entries without losing valid settings", () => {
    const key = "orbitchat.microphone-processing.v1";
    const store = new MicrophoneProcessingStore();
    localStorage.setItem(
      key,
      JSON.stringify({
        valid: { ...defaultMicrophoneProcessing, threshold: 0.25 },
        invalid: { ...defaultMicrophoneProcessing, unexpected: true },
        "bad\u0000account": defaultMicrophoneProcessing,
      }),
    );
    try {
      store.setAccount("valid");
      expect(store.get().threshold).toBe(0.25);
      store.setAccount("invalid");
      expect(store.get()).toEqual(defaultMicrophoneProcessing);
      store.setAccount("bad\u0000account");
      expect(store.update({ threshold: 0.2 })).toBe(false);
      for (const stored of ["null", "[]", "{broken"]) {
        localStorage.setItem(key, stored);
        store.setAccount("valid");
        expect(store.get()).toEqual(defaultMicrophoneProcessing);
      }
      const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
        throw new Error("Storage unavailable");
      });
      try {
        expect(store.update({ threshold: 0.3 })).toBe(true);
        expect(store.get().threshold).toBe(0.3);
      } finally {
        setItem.mockRestore();
      }
    } finally {
      localStorage.removeItem(key);
    }
  });

  it("clamps invalid input and does not open on silence or a single spike", () => {
    const gate = new MicrophoneGate();
    expect(gate.sample(Number.NaN, defaultMicrophoneProcessing).active).toBe(false);
    expect(gate.sample(-1, defaultMicrophoneProcessing).active).toBe(false);
    expect(gate.sample(Infinity, defaultMicrophoneProcessing).active).toBe(false);
    expect(gate.sample(2, defaultMicrophoneProcessing).active).toBe(false);
    gate.reset();
    expect(gate.sample(0, defaultMicrophoneProcessing).active).toBe(false);
  });
});
