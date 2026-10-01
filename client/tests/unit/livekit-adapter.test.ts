import { describe, expect, it, vi } from "vitest";

import type { OrbitChatPlatformApi } from "../../src/shared/ipc";
import type {
  MediaDevice,
  MicrophoneProcessingPreferences,
} from "../../src/renderer/domain/models";
import { BrowserMediaDevicesService } from "../../src/renderer/services/livekit/BrowserMediaDevicesService";
import {
  DevicePreferences,
  resolveDevices,
  validDeviceId,
} from "../../src/renderer/services/livekit/device-selection";
import {
  LiveKitCallAdapter,
  isAllowedMediaUrl,
  mapMediaParticipant,
} from "../../src/renderer/services/livekit/LiveKitCallAdapter";
import type {
  MediaDriverEvent,
  MediaDriverParticipant,
  MediaRoomDriver,
  ScreenCaptureOptions,
} from "../../src/renderer/services/livekit/driver";
import type { MediaDevicesService, MediaTokensService } from "../../src/renderer/services/ports";

const availableMediaDevices: MediaDevicesService = {
  listDevices: async () => [
    { id: "microphone-1", label: "Microphone", kind: "audioinput" },
    { id: "camera-1", label: "Default camera", kind: "videoinput" },
    { id: "missing-camera", label: "Camera", kind: "videoinput" },
    { id: "output-1", label: "Default output", kind: "audiooutput" },
    { id: "gone-speaker", label: "Output", kind: "audiooutput" },
  ],
  supportsOutputSelection: () => true,
  startMicrophoneTest: async () => ({ kind: "synthetic", stop: () => undefined }),
  startCameraPreview: async () => ({ kind: "synthetic", stop: () => undefined }),
};

const localParticipant: MediaDriverParticipant = {
  id: "participant-local",
  identity: "ada",
  name: "Ada Kestrel",
  metadata: JSON.stringify({ username: "ada", bio: "Interface cartographer" }),
  isLocal: true,
  isSpeaking: false,
  microphoneEnabled: false,
  cameraEnabled: false,
  screenShareEnabled: false,
  connectionQuality: "excellent",
};

class FakeMediaRoom implements MediaRoomDriver {
  public participants = [structuredClone(localParticipant)];
  public listener: ((event: MediaDriverEvent) => void) | null = null;
  public connectFails = false;
  public microphoneFails = false;
  public cameraFails = false;
  public deviceMode: "success" | "default-only" | "missing" | "throws" = "success";
  public screenMode: "success" | "audio-fails" | "fails" | "inactive" = "success";
  public stopFails = false;
  public readonly screenCalls: ScreenCaptureOptions[] = [];
  public readonly switchCalls: Array<[MediaDevice["kind"], string]> = [];
  public readonly microphoneCalls: Array<[boolean, string | undefined]> = [];
  public readonly cameraCalls: Array<[boolean, string | undefined]> = [];
  public readonly attach = vi.fn(
    (
      participantId: string,
      source: "microphone" | "camera" | "screen-share",
      element: HTMLMediaElement,
    ) => {
      void participantId;
      void source;
      void element;
      return vi.fn();
    },
  );

  public subscribe(listener: (event: MediaDriverEvent) => void): () => void {
    this.listener = listener;
    return () => {
      this.listener = null;
    };
  }

  public async connect(): Promise<void> {
    if (this.connectFails) throw new Error("connect failed");
  }

  public async disconnect(): Promise<void> {
    this.listener?.("disconnected");
  }

  public getParticipants(): MediaDriverParticipant[] {
    return structuredClone(this.participants);
  }

  public async setMicrophoneEnabled(enabled: boolean, deviceId?: string): Promise<boolean> {
    this.microphoneCalls.push([enabled, deviceId]);
    if (this.microphoneFails) throw new Error("microphone failed");
    this.participants[0]!.microphoneEnabled = enabled;
    return enabled;
  }

  public async setCameraEnabled(enabled: boolean, deviceId?: string): Promise<boolean> {
    this.cameraCalls.push([enabled, deviceId]);
    if (this.cameraFails) throw new Error("camera failed");
    this.participants[0]!.cameraEnabled = enabled;
    return enabled;
  }

  public async switchDevice(kind: MediaDevice["kind"], deviceId: string): Promise<boolean> {
    this.switchCalls.push([kind, deviceId]);
    if (this.deviceMode === "throws") throw new Error("device disappeared");
    return (
      this.deviceMode === "success" ||
      (this.deviceMode === "default-only" && deviceId === "default")
    );
  }

  public async setScreenShareEnabled(
    enabled: boolean,
    options: ScreenCaptureOptions,
  ): Promise<{ videoActive: boolean; audioActive: boolean }> {
    this.screenCalls.push(options);
    if (!enabled && this.stopFails) throw new Error("stop failed");
    if (this.screenMode === "fails") throw new Error("share failed");
    if (this.screenMode === "audio-fails" && options.audio) throw new Error("audio failed");
    this.participants[0]!.screenShareEnabled = enabled;
    return {
      videoActive: enabled && this.screenMode !== "inactive",
      audioActive: enabled && options.audio,
    };
  }

  public attachTrack(
    participantId: string,
    source: "microphone" | "camera" | "screen-share",
    element: HTMLMediaElement,
  ): () => void {
    return this.attach(participantId, source, element);
  }

  public emit(event: MediaDriverEvent): void {
    this.listener?.(event);
  }
}

function platform(selectScreenSource = vi.fn(async () => true)): OrbitChatPlatformApi {
  const updateState = {
    status: "failed" as const,
    currentVersion: "0.1.0",
    distribution: "development" as const,
    lastCheckedAt: null,
    errorCode: "source-unavailable" as const,
    message: "Updates are unavailable in this test.",
    retryable: false,
  };
  return {
    getAppInfo: async () => ({
      name: "OrbitChat",
      version: "0.1.0",
      platform: "linux",
      testMode: true,
    }),
    getSessionStatus: async () => ({
      hasPersistentSession: false,
      protectedStorageAvailable: false,
    }),
    clearSession: async () => undefined,
    getDesktopPreferences: async () => ({ closeToTray: false, trayAvailable: false }),
    setCloseToTray: async () => ({ closeToTray: false, trayAvailable: false }),
    setDesktopState: async () => undefined,
    onDesktopAction: () => () => undefined,
    pickFiles: async () => [],
    readFileChunk: async () => new Uint8Array(),
    saveFile: async () => ({ status: "saved" }),
    showNotification: async () => false,
    listScreenSources: async () => [],
    selectScreenSource,
    openExternal: async () => false,
    getUpdateState: async () => updateState,
    checkForUpdates: async () => updateState,
    downloadUpdate: async () => updateState,
    applyUpdate: async () => updateState,
    cancelUpdate: async () => undefined,
    onUpdateState: () => () => undefined,
  };
}

const tokens: MediaTokensService = {
  getMediaToken: async (channelId) => ({
    url: "wss://media.orbitchat.example",
    token: "scoped-test-token",
    room: channelId,
    expiresAt: "2026-07-13T18:00:00.000Z",
  }),
};

describe("LiveKit call adapter", () => {
  it("uses push-to-talk to gate upstream without reacquiring the microphone", async () => {
    const gate = vi.fn<(active: boolean) => Promise<void>>(async () => undefined);
    const captureTrack = { id: "stable-capture-track" };
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: () => vi.fn(),
      microphoneTrack: () => captureTrack,
      setMicrophoneGate: gate,
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    adapter.setAccount("ptt-account");
    await adapter.join("voice");
    expect(adapter.getSnapshot().pushToTalkSupported).toBe(true);
    const acquisitions = driver.microphoneCalls.length;

    await adapter.setMicrophoneProcessing({ pushToTalkEnabled: true });
    expect(adapter.getSnapshot()).toMatchObject({ gateActive: false, pushToTalkActive: false });
    await adapter.setPushToTalk(true);
    expect(gate).toHaveBeenLastCalledWith(true);
    expect(adapter.getSnapshot()).toMatchObject({ gateActive: true, pushToTalkActive: true });
    await adapter.setPushToTalk(false);
    expect(gate).toHaveBeenLastCalledWith(false);
    expect(adapter.getSnapshot()).toMatchObject({ gateActive: false, pushToTalkActive: false });
    await adapter.setPushToTalk(true);
    await adapter.setPushToTalk(false);
    expect(gate.mock.calls.slice(-4).map(([active]) => active)).toEqual([true, false, true, false]);
    expect(driver.microphoneCalls).toHaveLength(acquisitions);
    expect(driver.microphoneTrack()).toBe(captureTrack);

    await adapter.setPushToTalk(true);
    await adapter.setMicrophone(false);
    await adapter.setPushToTalk(true);
    expect(adapter.getSnapshot()).toMatchObject({
      microphoneEnabled: false,
      gateActive: false,
      pushToTalkActive: false,
    });
    await adapter.setMicrophone(true);

    await adapter.setDeafened(true);
    await adapter.setPushToTalk(true);
    expect(adapter.getSnapshot()).toMatchObject({
      microphoneEnabled: false,
      deafened: true,
      gateActive: false,
      pushToTalkActive: false,
    });
    expect(driver.microphoneCalls).toHaveLength(acquisitions + 3);
    await adapter.leave();
  });

  it("requires a fresh press after input replacement, shortcut change, or disabling PTT", async () => {
    const gate = vi.fn(async () => undefined);
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: vi.fn(() => vi.fn()),
      setMicrophoneGate: gate,
    });
    const mediaDevices: MediaDevicesService = {
      ...availableMediaDevices,
      listDevices: async () => [
        ...(await availableMediaDevices.listDevices()),
        { id: "microphone-2", label: "Second microphone", kind: "audioinput" },
      ],
    };
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      mediaDevices,
    );
    adapter.setAccount("ptt-replacement");
    await adapter.join("voice");
    await adapter.setMicrophoneProcessing({ pushToTalkEnabled: true });
    await adapter.setPushToTalk(true);
    expect(adapter.getSnapshot()).toMatchObject({ gateActive: true, pushToTalkActive: true });

    await adapter.selectDevice("audioinput", "microphone-2");
    expect(adapter.getSnapshot()).toMatchObject({ gateActive: false, pushToTalkActive: false });
    await adapter.setPushToTalk(true);
    expect(adapter.getSnapshot()).toMatchObject({ gateActive: true, pushToTalkActive: true });

    await adapter.setMicrophoneProcessing({
      pushToTalkShortcut: {
        code: "KeyB",
        control: false,
        shift: false,
        alt: false,
        meta: false,
      },
    });
    expect(adapter.getSnapshot()).toMatchObject({ gateActive: false, pushToTalkActive: false });
    await adapter.setPushToTalk(true);
    expect(adapter.getSnapshot()).toMatchObject({ gateActive: true, pushToTalkActive: true });

    await adapter.setMicrophoneProcessing({ pushToTalkEnabled: false });
    expect(adapter.getSnapshot()).toMatchObject({ gateActive: false, pushToTalkActive: false });
    await adapter.setPushToTalk(true);
    expect(adapter.getSnapshot()).toMatchObject({ gateActive: false, pushToTalkActive: false });
    expect(driver.microphoneCalls).toHaveLength(1);
    expect(driver.switchCalls).toContainEqual(["audioinput", "microphone-2"]);
    await adapter.leave();
  });

  it("closes the physical upstream gate when the microphone monitor is lost", async () => {
    let onLevel: ((level: number | null) => void) | undefined;
    let transmitting = false;
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: (listener: (level: number | null) => void) => {
        onLevel = listener;
        return vi.fn();
      },
      setMicrophoneGate: vi.fn(async (active: boolean) => {
        transmitting = active;
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    adapter.setAccount("ptt-monitor-loss");
    await adapter.join("voice");
    await adapter.setMicrophoneProcessing({ pushToTalkEnabled: true });
    await adapter.setPushToTalk(true);
    expect(transmitting).toBe(true);

    onLevel?.(null);
    await vi.waitFor(() => expect(transmitting).toBe(false));
    expect(adapter.getSnapshot()).toMatchObject({
      inputAvailable: false,
      gateActive: false,
      pushToTalkActive: false,
    });
    await adapter.leave();
  });

  it("mutes the microphone if the upstream gate cannot close", async () => {
    let failClose = false;
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: () => vi.fn(),
      setMicrophoneGate: vi.fn(async (active: boolean) => {
        if (!active && failClose) throw new Error("sender pause failed");
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    adapter.setAccount("ptt-gate-failure");
    await adapter.join("voice");
    await adapter.setMicrophoneProcessing({ pushToTalkEnabled: true });
    await adapter.setPushToTalk(true);
    failClose = true;

    await expect(adapter.setPushToTalk(false)).rejects.toThrow("sender pause failed");
    await vi.waitFor(() => expect(driver.microphoneCalls.at(-1)?.[0]).toBe(false));
    expect(adapter.getSnapshot()).toMatchObject({
      microphoneEnabled: false,
      gateActive: false,
      pushToTalkActive: false,
    });
    expect(adapter.getSnapshot().networkWarning).toContain("microphone was muted");
    await adapter.leave();
  });

  it("does not report muted when the microphone remains enabled after a gate failure", async () => {
    let failClose = false;
    let failDisable = false;
    const room = new FakeMediaRoom();
    const setMicrophoneEnabled = room.setMicrophoneEnabled.bind(room);
    const driver = Object.assign(room, {
      monitorMicrophone: () => vi.fn(),
      setMicrophoneGate: vi.fn(async (active: boolean) => {
        if (!active && failClose) throw new Error("sender pause failed");
      }),
      setMicrophoneEnabled: vi.fn(async (enabled: boolean, deviceId?: string) => {
        if (!enabled && failDisable) return true;
        return setMicrophoneEnabled(enabled, deviceId);
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("ptt-track-remains-enabled");
      await adapter.join("voice");
      await adapter.setMicrophoneProcessing({ pushToTalkEnabled: true });
      await adapter.setPushToTalk(true);
      failClose = true;
      failDisable = true;

      await expect(adapter.setPushToTalk(false)).rejects.toThrow("sender pause failed");

      expect(driver.getParticipants()[0]).toMatchObject({ microphoneEnabled: true });
      expect(adapter.getSnapshot()).toMatchObject({
        microphoneEnabled: true,
        gateActive: true,
        pushToTalkActive: false,
      });
      expect(adapter.getSnapshot().networkWarning).toContain("Leave the call");
    } finally {
      await adapter.leave();
    }
  });

  it("forces manual microphone mute when the upstream PTT gate refuses to close", async () => {
    let failClose = false;
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: () => vi.fn(),
      setMicrophoneGate: vi.fn(async (active: boolean) => {
        if (!active && failClose) throw new Error("sender pause failed");
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("manual-mute-gate-failure");
      await adapter.join("voice");
      await adapter.setMicrophoneProcessing({ pushToTalkEnabled: true });
      await adapter.setPushToTalk(true);
      failClose = true;

      await adapter.setMicrophone(false);

      expect(driver.microphoneCalls.at(-1)?.[0]).toBe(false);
      expect(adapter.getSnapshot()).toMatchObject({
        microphoneEnabled: false,
        gateActive: false,
        pushToTalkActive: false,
      });
    } finally {
      await adapter.leave();
    }
  });

  it.each(["reports-enabled", "throws"])(
    "warns when manual mute cannot close either the gate or microphone (%s)",
    async (disableMode) => {
      let failClose = false;
      let failDisable = false;
      const room = new FakeMediaRoom();
      const setMicrophoneEnabled = room.setMicrophoneEnabled.bind(room);
      const driver = Object.assign(room, {
        monitorMicrophone: () => vi.fn(),
        setMicrophoneGate: vi.fn(async (active: boolean) => {
          if (!active && failClose) throw new Error("sender pause failed");
        }),
        setMicrophoneEnabled: vi.fn(async (enabled: boolean, deviceId?: string) => {
          if (!enabled && failDisable) {
            if (disableMode === "throws") throw new Error("microphone disable failed");
            return true;
          }
          return setMicrophoneEnabled(enabled, deviceId);
        }),
      });
      const adapter = new LiveKitCallAdapter(
        tokens,
        platform(),
        async () => driver,
        undefined,
        availableMediaDevices,
      );
      try {
        adapter.setAccount("manual-mute-remains-enabled");
        await adapter.join("voice");
        await adapter.setMicrophoneProcessing({ pushToTalkEnabled: true });
        await adapter.setPushToTalk(true);
        failClose = true;
        failDisable = true;

        await adapter.setMicrophone(false);

        expect(driver.getParticipants()[0]).toMatchObject({ microphoneEnabled: true });
        expect(adapter.getSnapshot()).toMatchObject({
          microphoneEnabled: true,
          gateActive: true,
          pushToTalkActive: false,
        });
        expect(adapter.getSnapshot().networkWarning).toContain("Leave the call");
      } finally {
        await adapter.leave();
      }
    },
  );

  it("mutes the microphone if disabling PTT cannot close the upstream gate", async () => {
    let failClose = false;
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: () => vi.fn(),
      setMicrophoneGate: vi.fn(async (active: boolean) => {
        if (!active && failClose) throw new Error("sender pause failed");
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("disable-ptt-gate-failure");
      await adapter.join("voice");
      await adapter.setMicrophoneProcessing({ pushToTalkEnabled: true });
      await adapter.setPushToTalk(true);
      failClose = true;

      await expect(adapter.setMicrophoneProcessing({ pushToTalkEnabled: false })).resolves.toBe(
        undefined,
      );

      expect(driver.microphoneCalls.at(-1)?.[0]).toBe(false);
      expect(adapter.getSnapshot()).toMatchObject({
        microphoneEnabled: false,
        gateActive: false,
        pushToTalkActive: false,
      });
      expect(adapter.getSnapshot().networkWarning).toContain("microphone was muted");
    } finally {
      await adapter.leave();
    }
  });

  it("keeps PTT closed through reconnect and disconnect and closes on call leave", async () => {
    let transmitting = false;
    const gate = vi.fn(async (active: boolean) => {
      transmitting = active;
    });
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: () => vi.fn(),
      setMicrophoneGate: gate,
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    adapter.setAccount("ptt-reconnect");
    await adapter.join("voice");
    await adapter.setMicrophoneProcessing({ pushToTalkEnabled: true });
    await adapter.setPushToTalk(true);
    expect(transmitting).toBe(true);

    driver.emit("reconnecting");
    await vi.waitFor(() => expect(transmitting).toBe(false));
    expect(adapter.getSnapshot()).toMatchObject({
      status: "reconnecting",
      gateActive: false,
      pushToTalkActive: false,
    });
    driver.emit("reconnected");
    expect(transmitting).toBe(false);
    expect(adapter.getSnapshot()).toMatchObject({
      status: "connected",
      gateActive: false,
      pushToTalkActive: false,
    });

    await adapter.setPushToTalk(true);
    expect(transmitting).toBe(true);
    driver.emit("disconnected");
    await vi.waitFor(() => expect(transmitting).toBe(false));
    expect(adapter.getSnapshot()).toMatchObject({
      status: "failed",
      gateActive: false,
      pushToTalkActive: false,
    });
    await adapter.leave();
    expect(transmitting).toBe(false);
  });

  it("closes an in-flight PTT gate after reconnect changes the call state", async () => {
    let finishOpen: (() => void) | undefined;
    const opening = new Promise<void>((resolve) => {
      finishOpen = resolve;
    });
    let transmitting = false;
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: () => vi.fn(),
      setMicrophoneGate: vi.fn(async (active: boolean) => {
        if (active) await opening;
        transmitting = active;
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("ptt-reconnect-gate-race");
      await adapter.join("voice");
      await adapter.setMicrophoneProcessing({ pushToTalkEnabled: true });
      const press = adapter.setPushToTalk(true);
      await vi.waitFor(() => expect(driver.setMicrophoneGate).toHaveBeenCalledWith(true));

      driver.emit("reconnecting");
      finishOpen?.();
      await press;
      await vi.waitFor(() => expect(transmitting).toBe(false));
      expect(adapter.getSnapshot()).toMatchObject({
        status: "reconnecting",
        gateActive: false,
        pushToTalkActive: false,
      });
    } finally {
      finishOpen?.();
      await adapter.leave();
    }
  });

  it("gates transmission from measured input without bypassing mute, deafen or leave", async () => {
    let onLevel: ((level: number) => void) | undefined;
    const stop = vi.fn();
    const gate = vi.fn(async (active: boolean) => {
      void active;
    });
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: (listener: (level: number | null) => void) => {
        onLevel = (level) => listener(level);
        return stop;
      },
      setMicrophoneGate: gate,
      applyMicrophoneProcessing: async () => ({
        support: { noiseSuppression: true, echoCancellation: true },
        applied: { noiseSuppression: true, echoCancellation: true },
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    adapter.setAccount("gate-account");
    await adapter.join("voice");
    expect(gate).toHaveBeenCalledWith(false);
    expect(adapter.getSnapshot().inputAvailable).toBe(true);
    for (let sample = 0; sample < 10; sample++) onLevel?.(0.01);
    expect(adapter.getSnapshot().gateActive).toBe(false);
    onLevel?.(0.3);
    onLevel?.(0.3);
    await vi.waitFor(() => expect(adapter.getSnapshot().gateActive).toBe(true));
    expect(gate).toHaveBeenCalledWith(true);
    for (let sample = 0; sample < 5; sample++) onLevel?.(0);
    await vi.waitFor(() => expect(adapter.getSnapshot().gateActive).toBe(false));
    await adapter.setMicrophone(false);
    const callsBeforeMute = gate.mock.calls.filter(([active]) => active).length;
    onLevel?.(0.3);
    onLevel?.(0.3);
    expect(gate.mock.calls.filter(([active]) => active)).toHaveLength(callsBeforeMute);
    await adapter.setDeafened(true);
    await adapter.setMicrophone(true);
    expect(adapter.getSnapshot().microphoneEnabled).toBe(false);
    await adapter.leave();
    expect(stop).toHaveBeenCalled();
    expect(adapter.getSnapshot().inputAvailable).toBe(false);
  });

  it("restores transmission if microphone monitoring cannot start", async () => {
    let transmitting = true;
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: () => null,
      setMicrophoneGate: vi.fn(async (active: boolean) => {
        transmitting = active;
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    adapter.setAccount("monitor-unavailable");
    await adapter.join("voice");
    expect(adapter.getSnapshot()).toMatchObject({ microphoneEnabled: true, inputAvailable: false });
    expect(transmitting).toBe(true);
    await adapter.setMicrophone(false);
    expect(transmitting).toBe(false);
    await adapter.setMicrophone(true);
    expect(adapter.getSnapshot()).toMatchObject({ microphoneEnabled: true, inputAvailable: false });
    expect(transmitting).toBe(true);
    await adapter.setMicrophoneProcessing({ sensitivityMode: "manual", threshold: 0.5 });
    expect(transmitting).toBe(true);
    await adapter.leave();
  });

  it("keeps push-to-talk closed when microphone monitoring is unavailable", async () => {
    let transmitting = false;
    const gate = vi.fn(async (active: boolean) => {
      transmitting = active;
    });
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: () => null,
      setMicrophoneGate: gate,
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    adapter.setAccount("ptt-monitor-unavailable");
    await adapter.join("voice");
    await adapter.setMicrophoneProcessing({ pushToTalkEnabled: true });
    const gateCallsBeforePress = gate.mock.calls.length;

    await adapter.setPushToTalk(true);

    expect(gate.mock.calls.slice(gateCallsBeforePress)).not.toContainEqual([true]);
    expect(transmitting).toBe(false);
    expect(adapter.getSnapshot()).toMatchObject({
      inputAvailable: false,
      gateActive: false,
      pushToTalkActive: false,
    });
    await adapter.leave();
  });

  it("closes an open sender when sensitivity changes during reconnecting", async () => {
    let onLevel: ((level: number | null) => void) | undefined;
    let transmitting = false;
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: (listener: (level: number | null) => void) => {
        onLevel = listener;
        return () => undefined;
      },
      setMicrophoneGate: vi.fn(async (active: boolean) => {
        transmitting = active;
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    adapter.setAccount("reconnect-sensitivity");
    await adapter.join("voice");
    onLevel?.(0.3);
    onLevel?.(0.3);
    await vi.waitFor(() => expect(transmitting).toBe(true));
    driver.emit("reconnecting");
    await adapter.setMicrophoneProcessing({ sensitivityMode: "manual", threshold: 0.5 });
    expect(adapter.getSnapshot().gateActive).toBe(false);
    expect(transmitting).toBe(false);
    await adapter.leave();
  });

  it("rebuilds the microphone monitor and gate after a full reconnect", async () => {
    let onLevel: ((level: number | null) => void) | undefined;
    let transmitting = false;
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: vi.fn((listener: (level: number | null) => void) => {
        onLevel = listener;
        return () => {
          if (onLevel === listener) onLevel = undefined;
        };
      }),
      setMicrophoneGate: vi.fn(async (active: boolean) => {
        transmitting = active;
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    adapter.setAccount("full-reconnect-gate");
    await adapter.join("voice");
    onLevel?.(0.3);
    onLevel?.(0.3);
    await vi.waitFor(() => expect(transmitting).toBe(true));
    driver.emit("reconnecting");
    expect(onLevel).toBeUndefined();
    expect(adapter.getSnapshot()).toMatchObject({ gateActive: false, inputAvailable: false });
    driver.emit("reconnected");
    expect(transmitting).toBe(true);
    expect(driver.monitorMicrophone).toHaveBeenCalledTimes(2);
    expect(adapter.getSnapshot()).toMatchObject({ gateActive: false, inputAvailable: true });
    onLevel?.(0.3);
    onLevel?.(0.3);
    await vi.waitFor(() => expect(transmitting).toBe(true));
    await vi.waitFor(() => expect(adapter.getSnapshot().gateActive).toBe(true));
    await adapter.leave();
  });

  it("does not reopen transmission when an earlier gate request completes after mute", async () => {
    let onLevel: ((level: number | null) => void) | undefined;
    let finishOpen: (() => void) | undefined;
    const opening = new Promise<void>((resolve) => {
      finishOpen = resolve;
    });
    let transmitting = false;
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: (listener: (level: number | null) => void) => {
        onLevel = listener;
        return () => undefined;
      },
      setMicrophoneGate: vi.fn(async (active: boolean) => {
        if (active) await opening;
        transmitting = active;
      }),
      applyMicrophoneProcessing: async () => ({
        support: { noiseSuppression: true, echoCancellation: true },
        applied: { noiseSuppression: true, echoCancellation: true },
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("late-gate-mute");
      await adapter.join("voice");
      onLevel?.(0.3);
      onLevel?.(0.3);
      await vi.waitFor(() => expect(driver.setMicrophoneGate).toHaveBeenCalledWith(true));
      const mute = adapter.setMicrophone(false);
      finishOpen?.();
      await mute;
      await vi.waitFor(() => expect(adapter.getSnapshot().gateActive).toBe(false));
      expect(transmitting).toBe(false);
    } finally {
      finishOpen?.();
      await adapter.leave();
    }
  });

  it("does not unmute while deafen is still closing an in-flight gate", async () => {
    let onLevel: ((level: number | null) => void) | undefined;
    let finishOpen: (() => void) | undefined;
    const opening = new Promise<void>((resolve) => {
      finishOpen = resolve;
    });
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: (listener: (level: number | null) => void) => {
        onLevel = listener;
        return () => undefined;
      },
      setMicrophoneGate: vi.fn(async (active: boolean) => {
        if (active) await opening;
      }),
      applyMicrophoneProcessing: async () => ({
        support: { noiseSuppression: true, echoCancellation: true },
        applied: { noiseSuppression: true, echoCancellation: true },
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("deafen-race");
      await adapter.join("voice");
      onLevel?.(0.3);
      onLevel?.(0.3);
      await vi.waitFor(() => expect(driver.setMicrophoneGate).toHaveBeenCalledWith(true));
      const deafen = adapter.setDeafened(true);
      const unmute = adapter.setMicrophone(true);
      finishOpen?.();
      await Promise.all([deafen, unmute]);
      expect(adapter.getSnapshot()).toMatchObject({
        deafened: true,
        microphoneEnabled: false,
        gateActive: false,
      });
      expect(driver.participants[0]!.microphoneEnabled).toBe(false);
    } finally {
      finishOpen?.();
      await adapter.leave();
    }
  });

  it("keeps transmission closed during DSP changes and preserves queued preferences", async () => {
    const key = "orbitchat.microphone-processing.v1";
    localStorage.removeItem(key);
    let onLevel: ((level: number | null) => void) | undefined;
    let releaseFirst: (() => void) | undefined;
    const first = new Promise<void>((resolve) => {
      releaseFirst = resolve;
    });
    const gate = vi.fn(async (active: boolean) => {
      expect(typeof active).toBe("boolean");
    });
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: (listener: (level: number | null) => void) => {
        onLevel = listener;
        return () => undefined;
      },
      setMicrophoneGate: gate,
      applyMicrophoneProcessing: vi.fn(async (settings: MicrophoneProcessingPreferences) => {
        if (!settings.noiseSuppression && settings.echoCancellation) await first;
        return {
          support: { noiseSuppression: true, echoCancellation: true },
          applied: { noiseSuppression: true, echoCancellation: true },
        };
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("processing-race");
      await adapter.join("voice");
      onLevel?.(0.3);
      onLevel?.(0.3);
      await vi.waitFor(() => expect(adapter.getSnapshot().gateActive).toBe(true));
      const changeNoise = adapter.setMicrophoneProcessing({ noiseSuppression: false });
      await vi.waitFor(() => expect(driver.applyMicrophoneProcessing).toHaveBeenCalledTimes(2));
      const openCalls = gate.mock.calls.filter(([active]) => active).length;
      onLevel?.(0.3);
      onLevel?.(0.3);
      const changeEcho = adapter.setMicrophoneProcessing({ echoCancellation: false });
      expect(gate.mock.calls.filter(([active]) => active)).toHaveLength(openCalls);
      expect(adapter.getSnapshot().gateActive).toBe(false);
      releaseFirst?.();
      await Promise.all([changeNoise, changeEcho]);
      expect(adapter.getSnapshot().microphoneProcessing).toMatchObject({
        noiseSuppression: false,
        echoCancellation: false,
      });
      expect(gate.mock.calls.filter(([active]) => active)).toHaveLength(openCalls);
    } finally {
      releaseFirst?.();
      await adapter.leave();
      localStorage.removeItem(key);
    }
  });

  it("rolls back a DSP change that disturbs the other supported preference", async () => {
    const key = "orbitchat.microphone-processing.v1";
    localStorage.removeItem(key);
    const apply = vi.fn(async (settings: MicrophoneProcessingPreferences) => ({
      support: { noiseSuppression: true, echoCancellation: true },
      applied: {
        noiseSuppression: true,
        echoCancellation: settings.noiseSuppression,
      },
    }));
    const driver = Object.assign(new FakeMediaRoom(), {
      setMicrophoneGate: vi.fn(async () => undefined),
      applyMicrophoneProcessing: apply,
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("coupled-dsp");
      await adapter.join("voice");
      await adapter.setMicrophoneProcessing({ noiseSuppression: false });
      expect(adapter.getSnapshot().microphoneProcessing).toMatchObject({
        noiseSuppression: true,
        echoCancellation: true,
      });
      expect(adapter.getSnapshot().networkWarning).toContain("unavailable");
      expect(apply).toHaveBeenLastCalledWith(
        expect.objectContaining({ noiseSuppression: true, echoCancellation: true }),
      );
      const stored = JSON.parse(localStorage.getItem(key) ?? "{}") as Record<
        string,
        MicrophoneProcessingPreferences
      >;
      expect(stored["coupled-dsp"]?.noiseSuppression).toBe(true);
    } finally {
      await adapter.leave();
      localStorage.removeItem(key);
    }
  });

  it("rolls back unverified DSP updates and clears levels when the captured track ends", async () => {
    const key = "orbitchat.microphone-processing.v1";
    localStorage.removeItem(key);
    let onLevel: ((level: number | null) => void) | undefined;
    const stop = vi.fn();
    const apply = vi.fn(async (settings: MicrophoneProcessingPreferences) => {
      if (!settings.echoCancellation) throw new Error("Cannot update microphone");
      return {
        support: { noiseSuppression: true, echoCancellation: true },
        applied: { noiseSuppression: true, echoCancellation: true },
      };
    });
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: (listener: (level: number | null) => void) => {
        onLevel = listener;
        return stop;
      },
      setMicrophoneGate: vi.fn(async (active: boolean) => {
        expect(typeof active).toBe("boolean");
      }),
      applyMicrophoneProcessing: apply,
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("rollback-account");
      await adapter.join("voice");
      onLevel?.(0.2);
      expect(adapter.getSnapshot().inputLevel).toBeGreaterThan(0);
      await adapter.setMicrophoneProcessing({ noiseSuppression: false });
      expect(adapter.getSnapshot().microphoneProcessing?.noiseSuppression).toBe(false);
      await adapter.setMicrophoneProcessing({ echoCancellation: false });
      expect(adapter.getSnapshot().microphoneProcessing).toMatchObject({
        noiseSuppression: false,
        echoCancellation: true,
      });
      expect(adapter.getSnapshot().networkWarning).toContain("could not be changed");
      const stored = JSON.parse(localStorage.getItem(key) ?? "{}") as Record<
        string,
        MicrophoneProcessingPreferences
      >;
      expect(stored["rollback-account"]?.echoCancellation).toBe(true);
      apply.mockImplementation(async () => ({
        support: { noiseSuppression: false, echoCancellation: true },
        applied: { noiseSuppression: false, echoCancellation: true },
      }));
      await adapter.setMicrophoneProcessing({ noiseSuppression: true });
      expect(adapter.getSnapshot().microphoneProcessing?.noiseSuppression).toBe(false);
      expect(adapter.getSnapshot().networkWarning).toContain("unavailable");
      onLevel?.(null);
      expect(stop).toHaveBeenCalled();
      expect(adapter.getSnapshot()).toMatchObject({ inputAvailable: false, inputLevel: 0 });
    } finally {
      await adapter.leave();
      localStorage.removeItem(key);
    }
  });

  it("ignores invalid and stale DSP changes when the active account changes", async () => {
    const key = "orbitchat.microphone-processing.v1";
    localStorage.removeItem(key);
    let release: (() => void) | undefined;
    const blocked = new Promise<void>((resolve) => {
      release = resolve;
    });
    const apply = vi.fn(async (settings: MicrophoneProcessingPreferences) => {
      if (!settings.noiseSuppression) await blocked;
      return {
        support: { noiseSuppression: true, echoCancellation: true },
        applied: { noiseSuppression: true, echoCancellation: true },
      };
    });
    const driver = Object.assign(new FakeMediaRoom(), {
      applyMicrophoneProcessing: apply,
      monitorMicrophone: () => () => undefined,
      setMicrophoneGate: vi.fn(async (active: boolean) => {
        expect(typeof active).toBe("boolean");
      }),
    });
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    try {
      await adapter.setMicrophoneProcessing({ threshold: 0.2 });
      adapter.setAccount("old-account");
      await adapter.setMicrophoneProcessing({ threshold: -1 });
      expect(adapter.getSnapshot().microphoneProcessing?.threshold).toBe(0.1);
      await adapter.setMicrophoneProcessing({ sensitivityMode: "manual", threshold: 0.3 });
      expect(adapter.getSnapshot().microphoneProcessing).toMatchObject({
        sensitivityMode: "manual",
        threshold: 0.3,
      });
      await adapter.join("voice");
      const pending = adapter.setMicrophoneProcessing({ noiseSuppression: false });
      await vi.waitFor(() => expect(apply).toHaveBeenCalledTimes(2));
      const stale = adapter.setMicrophoneProcessing({ echoCancellation: false });
      adapter.setAccount("new-account");
      release?.();
      await Promise.all([pending, stale, adapter.leave()]);
      expect(adapter.getSnapshot().microphoneProcessing).toMatchObject({
        noiseSuppression: true,
        echoCancellation: true,
        threshold: 0.1,
      });
      const stored = JSON.parse(localStorage.getItem(key) ?? "{}") as Record<
        string,
        MicrophoneProcessingPreferences
      >;
      expect(stored["new-account"]).toBeUndefined();
    } finally {
      release?.();
      await adapter.leave();
      localStorage.removeItem(key);
    }
  });

  it("keeps valid account preferences when a neighboring stored entry is malformed", () => {
    const key = "orbitchat.media-device-preferences.v1";
    localStorage.setItem(
      key,
      JSON.stringify({
        "account-a": { microphoneId: "mic-a" },
        "account-b": { cameraId: "camera-b" },
        "bad-account": { microphoneId: "mic\u0000bad" },
      }),
    );
    try {
      const saved = new DevicePreferences();
      saved.setAccount("account-a");
      expect(saved.get()).toEqual({ microphoneId: "mic-a" });
      saved.select("videoinput", "camera-a");
      const stored = JSON.parse(localStorage.getItem(key) ?? "{}") as Record<string, unknown>;
      expect(stored["account-a"]).toEqual({ microphoneId: "mic-a", cameraId: "camera-a" });
      expect(stored["account-b"]).toEqual({ cameraId: "camera-b" });
      expect(stored["bad-account"]).toBeUndefined();
      saved.setAccount("account-b");
      expect(saved.get()).toEqual({ cameraId: "camera-b" });
      expect(validDeviceId("mic\u0000bad")).toBe(false);
      expect(validDeviceId("mic\u001fbad")).toBe(false);
      expect(validDeviceId("mic\u007fbad")).toBe(false);
    } finally {
      localStorage.removeItem(key);
    }
  });

  it("rejects corrupt preferences and retains an in-memory selection when storage fails", () => {
    const key = "orbitchat.media-device-preferences.v1";
    const saved = new DevicePreferences();
    saved.select("audioinput", "mic-ignored");
    expect(saved.get()).toEqual({});
    try {
      for (const corrupt of ["null", "[]", "{invalid"]) {
        localStorage.setItem(key, corrupt);
        saved.setAccount("account-a");
        expect(saved.get()).toEqual({});
      }
      localStorage.setItem(
        key,
        JSON.stringify({ "account-a": { microphoneId: "mic-a", unexpected: "ignored" } }),
      );
      saved.setAccount("account-a");
      expect(saved.get()).toEqual({});
      saved.select("audioinput", "mic\u0000invalid");
      expect(saved.get()).toEqual({});
      const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
        throw new Error("Storage unavailable");
      });
      try {
        saved.select("audioinput", "mic-valid");
        expect(saved.get()).toEqual({ microphoneId: "mic-valid" });
      } finally {
        setItem.mockRestore();
      }
      saved.setAccount(null);
      expect(saved.get()).toEqual({});
      expect(validDeviceId("")).toBe(false);
      expect(validDeviceId("x".repeat(257))).toBe(false);
      expect(validDeviceId("x".repeat(256))).toBe(true);
    } finally {
      localStorage.removeItem(key);
    }
  });

  it("resolves supported device kinds without selecting invalid or missing device IDs", () => {
    const preferred = { microphoneId: "mic-missing", speakerId: "speaker-1", cameraId: "camera-2" };
    const devices: MediaDevice[] = [
      { id: "", kind: "audioinput", label: "Unknown microphone" },
      { id: "mic-1", kind: "audioinput", label: "Default microphone" },
      { id: "speaker-1", kind: "audiooutput", label: "Preferred speaker" },
      { id: "camera-1", kind: "videoinput", label: "Default camera" },
      { id: "camera-2", kind: "videoinput", label: "Preferred camera" },
    ];
    expect(resolveDevices(preferred, devices, false)).toEqual({
      microphoneId: "mic-1",
      cameraId: "camera-2",
    });
    expect(resolveDevices(preferred, devices, true)).toEqual({
      microphoneId: "mic-1",
      speakerId: "speaker-1",
      cameraId: "camera-2",
    });
    expect(resolveDevices(preferred, [], true)).toEqual({});
  });

  it("persists per-account preferences, applies output on every join and keeps muted input switches muted", async () => {
    const key = "orbitchat.media-device-preferences.v1";
    localStorage.removeItem(key);
    const devices: MediaDevice[] = [
      { id: "mic-1", kind: "audioinput", label: "Mic 1" },
      { id: "mic-2", kind: "audioinput", label: "Mic 2" },
      { id: "speaker-1", kind: "audiooutput", label: "Speaker 1" },
      { id: "speaker-2", kind: "audiooutput", label: "Speaker 2" },
      { id: "camera-1", kind: "videoinput", label: "Camera 1" },
      { id: "camera-2", kind: "videoinput", label: "Camera 2" },
    ];
    const media: MediaDevicesService = {
      ...availableMediaDevices,
      listDevices: async () => devices,
    };
    const driver = new FakeMediaRoom();
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      media,
    );
    try {
      adapter.setAccount("account-a");
      await adapter.selectDevice("audioinput", "mic-2");
      await adapter.selectDevice("audiooutput", "speaker-2");
      await adapter.selectDevice("videoinput", "camera-2");
      expect(adapter.getSnapshot().preferredDevices).toEqual({
        microphoneId: "mic-2",
        speakerId: "speaker-2",
        cameraId: "camera-2",
      });
      await adapter.join("voice-a");
      expect(driver.switchCalls).toContainEqual(["audiooutput", "speaker-2"]);
      expect(driver.microphoneCalls).toContainEqual([true, "mic-2"]);
      await adapter.setCamera(true);
      expect(driver.cameraCalls).toContainEqual([true, "camera-2"]);
      await adapter.setMicrophone(false);
      await adapter.selectDevice("audioinput", "mic-1");
      expect(adapter.getSnapshot().microphoneEnabled).toBe(false);
      expect(driver.microphoneCalls.at(-1)).toEqual([false, "mic-2"]);
      await adapter.setMicrophone(true);
      expect(driver.microphoneCalls.at(-1)).toEqual([true, "mic-1"]);
      await adapter.leave();
      await adapter.join("voice-b");
      expect(
        driver.switchCalls.filter(([kind, id]) => kind === "audiooutput" && id === "speaker-2"),
      ).toHaveLength(2);
      await adapter.leave();
      adapter.setAccount("account-b");
      await adapter.refreshDevices();
      expect(adapter.getSnapshot().preferredDevices).toEqual({});
      adapter.setAccount("account-a");
      await adapter.refreshDevices();
      expect(adapter.getSnapshot().preferredDevices).toMatchObject({
        microphoneId: "mic-1",
        speakerId: "speaker-2",
        cameraId: "camera-2",
      });
    } finally {
      await adapter.leave();
      localStorage.removeItem(key);
    }
  });

  it("falls back on hotplug and restores preferences without writing over them", async () => {
    const key = "orbitchat.media-device-preferences.v1";
    localStorage.removeItem(key);
    let devices: MediaDevice[] = [
      { id: "mic-fallback", kind: "audioinput", label: "Fallback" },
      { id: "mic-preferred", kind: "audioinput", label: "Preferred" },
    ];
    const media: MediaDevicesService = {
      ...availableMediaDevices,
      listDevices: async () => devices,
    };
    const driver = new FakeMediaRoom();
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      media,
    );
    try {
      adapter.setAccount("account-hotplug");
      await adapter.selectDevice("audioinput", "mic-preferred");
      await adapter.join("voice-hotplug");
      devices = devices.slice(0, 1);
      await adapter.refreshDevices();
      expect(driver.switchCalls).toContainEqual(["audioinput", "mic-fallback"]);
      expect(adapter.getSnapshot().selectedDevices.microphoneId).toBe("mic-fallback");
      expect(adapter.getSnapshot().preferredDevices?.microphoneId).toBe("mic-preferred");
      devices = [];
      await adapter.refreshDevices();
      expect(driver.switchCalls).toContainEqual(["audioinput", "default"]);
      expect(adapter.getSnapshot().selectedDevices.microphoneId).toBeUndefined();
      devices = [{ id: "mic-preferred", kind: "audioinput", label: "Preferred" }];
      await adapter.refreshDevices();
      expect(driver.switchCalls.at(-1)).toEqual(["audioinput", "mic-preferred"]);
      expect(adapter.getSnapshot().selectedDevices.microphoneId).toBe("mic-preferred");
    } finally {
      await adapter.leave();
      localStorage.removeItem(key);
    }
  });

  it("reconciles the microphone gate and monitor after an automatic input switch", async () => {
    let devices: MediaDevice[] = [
      { id: "mic-1", kind: "audioinput", label: "Mic 1" },
      { id: "mic-2", kind: "audioinput", label: "Mic 2" },
    ];
    let onLevel: ((level: number | null) => void) | undefined;
    const monitor = vi.fn((listener: (level: number | null) => void) => {
      onLevel = listener;
      return vi.fn();
    });
    const gate = vi.fn(async (active: boolean) => {
      void active;
    });
    const driver = Object.assign(new FakeMediaRoom(), {
      monitorMicrophone: monitor,
      setMicrophoneGate: gate,
      switchDevice: vi.fn(async (kind: MediaDevice["kind"], deviceId: string) => {
        driver.switchCalls.push([kind, deviceId]);
        await gate(false);
        return true;
      }),
    });
    const adapter = new LiveKitCallAdapter(tokens, platform(), async () => driver, undefined, {
      ...availableMediaDevices,
      listDevices: async () => devices,
    });
    try {
      await adapter.join("voice-monitor-fallback");
      onLevel?.(0.3);
      onLevel?.(0.3);
      await vi.waitFor(() => expect(adapter.getSnapshot().gateActive).toBe(true));
      devices = devices.slice(1);
      await adapter.refreshDevices();
      expect(driver.switchCalls).toContainEqual(["audioinput", "mic-2"]);
      expect(adapter.getSnapshot().gateActive).toBe(false);
      expect(monitor).toHaveBeenCalledTimes(2);
      onLevel?.(0.3);
      onLevel?.(0.3);
      await vi.waitFor(() => expect(adapter.getSnapshot().gateActive).toBe(true));
      expect(gate.mock.calls.at(-1)).toEqual([true]);
    } finally {
      await adapter.leave();
    }
  });

  it("does not switch input devices when the upstream gate cannot be closed", async () => {
    let devices: MediaDevice[] = [
      { id: "mic-a", kind: "audioinput", label: "Mic A" },
      { id: "mic-b", kind: "audioinput", label: "Mic B" },
    ];
    let failGate = false;
    const driver = Object.assign(new FakeMediaRoom(), {
      setMicrophoneGate: vi.fn(async () => {
        if (failGate) throw new Error("gate unavailable");
      }),
      monitorMicrophone: vi.fn(() => vi.fn()),
    });
    const adapter = new LiveKitCallAdapter(tokens, platform(), async () => driver, undefined, {
      ...availableMediaDevices,
      listDevices: async () => devices,
    });
    try {
      await adapter.join("voice-gate-failure");
      failGate = true;
      devices = devices.slice(1);
      await expect(adapter.refreshDevices()).resolves.toBeUndefined();
      expect(driver.switchCalls).not.toContainEqual(["audioinput", "mic-b"]);
      expect(adapter.getSnapshot().selectedDevices.microphoneId).toBe("mic-a");
      expect(adapter.getSnapshot().networkWarning).toMatch(/could not be switched/u);
    } finally {
      await adapter.leave();
    }
  });

  it("closes an active microphone gate before manual input replacement", async () => {
    let onLevel: ((level: number | null) => void) | undefined;
    const gate = vi.fn(async (active: boolean) => {
      void active;
    });
    const driver = Object.assign(new FakeMediaRoom(), {
      setMicrophoneGate: gate,
      monitorMicrophone: vi.fn((listener: (level: number | null) => void) => {
        onLevel = listener;
        return vi.fn();
      }),
      switchDevice: vi.fn(async () => {
        expect(gate.mock.calls.at(-1)).toEqual([false]);
        return true;
      }),
    });
    const adapter = new LiveKitCallAdapter(tokens, platform(), async () => driver, undefined, {
      ...availableMediaDevices,
      listDevices: async () => [
        { id: "microphone-1", kind: "audioinput", label: "Mic 1" },
        { id: "microphone-2", kind: "audioinput", label: "Mic 2" },
      ],
    });
    try {
      await adapter.join("voice-manual-switch");
      onLevel?.(0.3);
      onLevel?.(0.3);
      await vi.waitFor(() => expect(adapter.getSnapshot().gateActive).toBe(true));
      await adapter.selectDevice("audioinput", "microphone-2");
      expect(driver.switchDevice).toHaveBeenCalledWith("audioinput", "microphone-2");
      expect(adapter.getSnapshot().gateActive).toBe(false);
      expect(driver.monitorMicrophone).toHaveBeenCalledTimes(2);
    } finally {
      await adapter.leave();
    }
  });

  it("reacquires an ended camera publication when its removed device falls back", async () => {
    const key = "orbitchat.media-device-preferences.v1";
    localStorage.removeItem(key);
    let devices: MediaDevice[] = [
      { id: "camera-a", kind: "videoinput", label: "Camera A" },
      { id: "camera-b", kind: "videoinput", label: "Camera B" },
    ];
    const driver = new FakeMediaRoom();
    const adapter = new LiveKitCallAdapter(tokens, platform(), async () => driver, undefined, {
      ...availableMediaDevices,
      listDevices: async () => devices,
    });
    try {
      adapter.setAccount("camera-fallback");
      await adapter.join("voice-camera-fallback");
      await adapter.setCamera(true);
      await adapter.selectDevice("videoinput", "camera-b");
      const cameraCallsBeforeRemoval = driver.cameraCalls.length;
      driver.participants[0]!.cameraEnabled = false;
      driver.emit("tracks-changed");
      devices = devices.slice(0, 1);
      await adapter.refreshDevices();
      expect(driver.switchCalls).toContainEqual(["videoinput", "camera-a"]);
      expect(driver.cameraCalls.slice(cameraCallsBeforeRemoval)).toEqual([[true, "camera-a"]]);
      expect(adapter.getSnapshot()).toMatchObject({
        cameraEnabled: true,
        selectedDevices: { cameraId: "camera-a" },
        preferredDevices: { cameraId: "camera-b" },
      });
    } finally {
      await adapter.leave();
      localStorage.removeItem(key);
    }
  });

  it("keeps preferences when an active microphone or camera falls back to default", async () => {
    const key = "orbitchat.media-device-preferences.v1";
    localStorage.removeItem(key);
    const devices: MediaDevice[] = [
      { id: "mic-1", kind: "audioinput", label: "Default microphone" },
      { id: "mic-2", kind: "audioinput", label: "Selected microphone" },
      { id: "camera-1", kind: "videoinput", label: "Default camera" },
      { id: "camera-2", kind: "videoinput", label: "Selected camera" },
    ];
    const driver = new FakeMediaRoom();
    const microphone = driver.setMicrophoneEnabled.bind(driver);
    const camera = driver.setCameraEnabled.bind(driver);
    vi.spyOn(driver, "setMicrophoneEnabled").mockImplementation(async (enabled, id) => {
      if (enabled && id === "mic-2") throw new Error("Selected microphone disappeared");
      return microphone(enabled, id);
    });
    vi.spyOn(driver, "setCameraEnabled").mockImplementation(async (enabled, id) => {
      if (enabled && id === "camera-2") throw new Error("Selected camera disappeared");
      return camera(enabled, id);
    });
    const adapter = new LiveKitCallAdapter(tokens, platform(), async () => driver, undefined, {
      ...availableMediaDevices,
      listDevices: async () => devices,
    });
    try {
      adapter.setAccount("account-fallback");
      await adapter.join("voice-fallback");
      await adapter.selectDevice("audioinput", "mic-2");
      await adapter.selectDevice("videoinput", "camera-2");
      await adapter.setMicrophone(false);
      await adapter.setMicrophone(true);
      expect(driver.microphoneCalls.at(-1)).toEqual([true, undefined]);
      expect(adapter.getSnapshot()).toMatchObject({
        microphoneEnabled: true,
        selectedDevices: { cameraId: "camera-2" },
        preferredDevices: { microphoneId: "mic-2", cameraId: "camera-2" },
      });
      expect(adapter.getSnapshot().selectedDevices.microphoneId).toBeUndefined();
      await adapter.setCamera(true);
      expect(driver.cameraCalls.at(-1)).toEqual([true, undefined]);
      expect(adapter.getSnapshot()).toMatchObject({
        cameraEnabled: true,
        preferredDevices: { microphoneId: "mic-2", cameraId: "camera-2" },
      });
      expect(adapter.getSnapshot().selectedDevices.cameraId).toBeUndefined();
    } finally {
      await adapter.leave();
      localStorage.removeItem(key);
    }
  });

  it("does not report default output when both the selected switch and fallback fail", async () => {
    let devices: MediaDevice[] = [
      { id: "speaker-1", kind: "audiooutput", label: "Speaker 1" },
      { id: "speaker-2", kind: "audiooutput", label: "Speaker 2" },
      { id: "mic-1", kind: "audioinput", label: "Microphone" },
      { id: "camera-1", kind: "videoinput", label: "Camera" },
    ];
    const media: MediaDevicesService = {
      ...availableMediaDevices,
      listDevices: async () => devices,
    };
    const driver = new FakeMediaRoom();
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      media,
    );
    try {
      await adapter.join("voice-output-failure");
      expect(adapter.getSnapshot().selectedDevices.speakerId).toBe("speaker-1");
      await adapter.setMicrophone(false);
      await adapter.setCamera(true);
      devices = devices.slice(1);
      driver.deviceMode = "missing";
      await adapter.refreshDevices();
      expect(driver.switchCalls.slice(-2)).toEqual([
        ["audiooutput", "speaker-2"],
        ["audiooutput", "default"],
      ]);
      expect(adapter.getSnapshot().selectedDevices.speakerId).toBe("speaker-1");
      expect(adapter.getSnapshot().networkWarning).toMatch(/could not be switched/u);
      expect(adapter.getSnapshot()).toMatchObject({
        microphoneEnabled: false,
        cameraEnabled: true,
      });
    } finally {
      await adapter.leave();
    }
  });

  it("confirms default fallback without changing microphone or camera publication", async () => {
    let devices: MediaDevice[] = [
      { id: "mic-1", kind: "audioinput", label: "Mic 1" },
      { id: "mic-2", kind: "audioinput", label: "Mic 2" },
      { id: "camera-1", kind: "videoinput", label: "Camera 1" },
    ];
    const media: MediaDevicesService = {
      ...availableMediaDevices,
      listDevices: async () => devices,
    };
    const driver = new FakeMediaRoom();
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      media,
    );
    try {
      await adapter.join("voice-default-success");
      await adapter.setMicrophone(false);
      await adapter.setCamera(true);
      devices = devices.slice(1);
      driver.deviceMode = "default-only";
      await adapter.refreshDevices();
      expect(driver.switchCalls.slice(-2)).toEqual([
        ["audioinput", "mic-2"],
        ["audioinput", "default"],
      ]);
      expect(adapter.getSnapshot()).toMatchObject({
        microphoneEnabled: false,
        cameraEnabled: true,
        networkWarning: "A media device changed. Using the system default.",
      });
      expect(adapter.getSnapshot().selectedDevices.microphoneId).toBeUndefined();
    } finally {
      await adapter.leave();
    }
  });

  it("does not claim default output when both output switches fail during join", async () => {
    const driver = new FakeMediaRoom();
    driver.deviceMode = "missing";
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    try {
      await adapter.join("voice-output-join-failure");
      expect(driver.switchCalls).toContainEqual(["audiooutput", "output-1"]);
      expect(driver.switchCalls).toContainEqual(["audiooutput", "default"]);
      expect(adapter.getSnapshot().selectedDevices.speakerId).toBeUndefined();
      expect(adapter.getSnapshot().networkWarning).toMatch(/could not be switched/u);
    } finally {
      await adapter.leave();
    }
  });

  it("confirms default output fallback on join while retaining the saved speaker preference", async () => {
    const key = "orbitchat.media-device-preferences.v1";
    localStorage.removeItem(key);
    const driver = new FakeMediaRoom();
    driver.deviceMode = "default-only";
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("account-output-fallback");
      await adapter.selectDevice("audiooutput", "gone-speaker");
      await adapter.join("voice-output-fallback");
      expect(driver.switchCalls.slice(-2)).toEqual([
        ["audiooutput", "gone-speaker"],
        ["audiooutput", "default"],
      ]);
      expect(adapter.getSnapshot()).toMatchObject({
        status: "connected",
        preferredDevices: { speakerId: "gone-speaker" },
        networkWarning: "Selected output is unavailable. Using the system default.",
      });
      expect(adapter.getSnapshot().selectedDevices.speakerId).toBeUndefined();
      expect(JSON.parse(localStorage.getItem(key) ?? "{}")).toMatchObject({
        "account-output-fallback": { speakerId: "gone-speaker" },
      });
    } finally {
      await adapter.leave();
      localStorage.removeItem(key);
    }
  });

  it("reports unsupported output without storing or switching a false selection", async () => {
    const driver = new FakeMediaRoom();
    const media: MediaDevicesService = {
      ...availableMediaDevices,
      supportsOutputSelection: () => false,
    };
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      media,
    );
    await adapter.join("voice-output-unsupported");
    await adapter.selectDevice("audiooutput", "output-1");
    expect(adapter.getSnapshot().selectedDevices.speakerId).toBeUndefined();
    expect(adapter.getSnapshot().networkWarning).toMatch(/unavailable/u);
    expect(driver.switchCalls.some(([kind]) => kind === "audiooutput")).toBe(false);
    await adapter.leave();
  });

  it("recovers from device enumeration failure without persisting unavailable selections", async () => {
    const key = "orbitchat.media-device-preferences.v1";
    localStorage.removeItem(key);
    let enumerationFails = false;
    const media: MediaDevicesService = {
      ...availableMediaDevices,
      listDevices: async () => {
        if (enumerationFails) throw new Error("Devices unavailable");
        return availableMediaDevices.listDevices();
      },
    };
    const driver = new FakeMediaRoom();
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => driver,
      undefined,
      media,
    );
    try {
      adapter.setAccount("account-enumeration");
      await adapter.join("voice-enumeration");
      enumerationFails = true;
      await adapter.refreshDevices();
      expect(adapter.getSnapshot().networkWarning).toBe("Media devices could not be listed.");
      await adapter.selectDevice("videoinput", "camera-1");
      expect(adapter.getSnapshot().networkWarning).toBe("Media devices could not be listed.");
      enumerationFails = false;
      await adapter.selectDevice("videoinput", "camera-absent");
      expect(adapter.getSnapshot().networkWarning).toBe("The selected device is not available.");
      const switches = driver.switchCalls.length;
      await adapter.selectDevice("videoinput", "camera\u0000invalid");
      expect(driver.switchCalls).toHaveLength(switches);
      expect(adapter.getSnapshot().preferredDevices).toEqual({});
      expect(localStorage.getItem(key)).toBeNull();
    } finally {
      await adapter.leave();
      localStorage.removeItem(key);
    }
  });

  it("does not open media after hangup while a token request is pending", async () => {
    let release: (() => void) | undefined;
    const waiting = new Promise<void>((resolve) => {
      release = resolve;
    });
    const loader = vi.fn(async () => new FakeMediaRoom());
    const adapter = new LiveKitCallAdapter(
      {
        getMediaToken: async (...args) => {
          await waiting;
          return tokens.getMediaToken(...args);
        },
      },
      platform(),
      loader,
    );
    const join = adapter.join("dm-niko", "direct_call");
    await adapter.leave();
    release!();
    await join;
    expect(loader).not.toHaveBeenCalled();
    expect(adapter.getSnapshot().status).toBe("idle");
  });

  it("waits for account teardown before joining another room and keeps the new driver", async () => {
    let finishDisconnect: (() => void) | undefined;
    const disconnectWaiting = new Promise<void>((resolve) => {
      finishDisconnect = resolve;
    });
    const oldDriver = new FakeMediaRoom();
    const disconnectOld = oldDriver.disconnect.bind(oldDriver);
    const disconnect = vi.spyOn(oldDriver, "disconnect").mockImplementation(async () => {
      await disconnectWaiting;
      await disconnectOld();
    });
    const newDriver = new FakeMediaRoom();
    const loader = vi.fn().mockResolvedValueOnce(oldDriver).mockResolvedValueOnce(newDriver);
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      loader,
      undefined,
      availableMediaDevices,
    );

    adapter.setAccount("old-account");
    await adapter.join("old-room");
    adapter.setAccount("new-account");
    const newJoin = adapter.join("new-room");
    expect(disconnect).toHaveBeenCalledOnce();
    expect(loader).toHaveBeenCalledTimes(1);
    finishDisconnect!();
    await newJoin;
    expect(loader).toHaveBeenCalledTimes(2);
    expect(oldDriver.listener).toBeNull();
    expect(newDriver.listener).not.toBeNull();
    expect(adapter.getSnapshot()).toMatchObject({ status: "connected", resourceId: "new-room" });
    await adapter.setMicrophone(false);
    expect(newDriver.microphoneCalls.at(-1)?.[0]).toBe(false);
    await adapter.leave();
    expect(newDriver.listener).toBeNull();
  });

  it("does not resume a waiting join after logout during disconnect", async () => {
    let finishDisconnect: (() => void) | undefined;
    const disconnectWaiting = new Promise<void>((resolve) => {
      finishDisconnect = resolve;
    });
    const oldDriver = new FakeMediaRoom();
    const disconnectOld = oldDriver.disconnect.bind(oldDriver);
    vi.spyOn(oldDriver, "disconnect").mockImplementation(async () => {
      await disconnectWaiting;
      await disconnectOld();
    });
    const getMediaToken = vi.fn(tokens.getMediaToken);
    const loader = vi.fn(async () => oldDriver);
    const adapter = new LiveKitCallAdapter(
      { getMediaToken },
      platform(),
      loader,
      undefined,
      availableMediaDevices,
    );

    adapter.setAccount("old-account");
    await adapter.join("old-room");
    const leaving = adapter.leave();
    const waitingJoin = adapter.join("old-room-again");
    adapter.setAccount(null);
    finishDisconnect!();
    await Promise.all([leaving, waitingJoin]);
    expect(getMediaToken).toHaveBeenCalledTimes(1);
    expect(loader).toHaveBeenCalledTimes(1);
    expect(adapter.getSnapshot()).toMatchObject({ status: "idle", resourceId: null });
  });

  it.each(["microphone", "camera"] as const)(
    "does not retry an old %s enablement on a replacement room",
    async (kind) => {
      let rejectEnable: ((error: Error) => void) | undefined;
      const oldDriver = new FakeMediaRoom();
      const newDriver = new FakeMediaRoom();
      const loader = vi.fn().mockResolvedValueOnce(oldDriver).mockResolvedValueOnce(newDriver);
      const adapter = new LiveKitCallAdapter(
        tokens,
        platform(),
        loader,
        undefined,
        availableMediaDevices,
      );
      try {
        adapter.setAccount(`old-${kind}-account`);
        await adapter.join("old-room");
        await adapter.setMicrophone(false);
        if (kind === "microphone") {
          vi.spyOn(oldDriver, "setMicrophoneEnabled").mockImplementation(
            () => new Promise<boolean>((_resolve, reject) => (rejectEnable = reject)),
          );
        } else {
          vi.spyOn(oldDriver, "setCameraEnabled").mockImplementation(
            () => new Promise<boolean>((_resolve, reject) => (rejectEnable = reject)),
          );
        }
        const pendingEnable =
          kind === "microphone" ? adapter.setMicrophone(true) : adapter.setCamera(true);
        expect(rejectEnable).toBeDefined();
        adapter.setAccount(`new-${kind}-account`);
        await adapter.join("new-room");
        await adapter.setMicrophone(false);
        const microphoneCalls = newDriver.microphoneCalls.length;
        const cameraCalls = newDriver.cameraCalls.length;
        rejectEnable!(new Error("Old selected device failed"));
        await pendingEnable;
        expect(newDriver.microphoneCalls).toHaveLength(microphoneCalls);
        expect(newDriver.cameraCalls).toHaveLength(cameraCalls);
        expect(adapter.getSnapshot()).toMatchObject({
          status: "connected",
          resourceId: "new-room",
          microphoneEnabled: false,
          cameraEnabled: false,
        });
      } finally {
        rejectEnable?.(new Error("Old operation cancelled"));
        await adapter.leave();
      }
    },
  );

  it("does not publish a stale join's microphone fallback over a new room", async () => {
    let finishFallback: (() => void) | undefined;
    const fallback = new Promise<boolean>((resolve) => {
      finishFallback = () => resolve(true);
    });
    const oldDriver = new FakeMediaRoom();
    const setOldMicrophone = vi
      .spyOn(oldDriver, "setMicrophoneEnabled")
      .mockImplementation(async (enabled, deviceId) => {
        if (enabled && deviceId) throw new Error("Selected microphone unavailable");
        return fallback;
      });
    const newDriver = new FakeMediaRoom();
    const loader = vi.fn().mockResolvedValueOnce(oldDriver).mockResolvedValueOnce(newDriver);
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      loader,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("old-account");
      const oldJoin = adapter.join("old-room");
      await vi.waitFor(() =>
        expect(setOldMicrophone).toHaveBeenCalledWith(
          true,
          undefined,
          expect.objectContaining({ noiseSuppression: true }),
        ),
      );
      adapter.setAccount("new-account");
      await adapter.join("new-room");
      finishFallback!();
      await oldJoin;
      expect(adapter.getSnapshot()).toMatchObject({
        status: "connected",
        resourceId: "new-room",
        selectedDevices: { microphoneId: "microphone-1" },
      });
    } finally {
      finishFallback?.();
      await adapter.leave();
    }
  });

  it("does not publish a queued device-listing failure after logout", async () => {
    let rejectListing: ((error: Error) => void) | undefined;
    let delayListing = false;
    const media: MediaDevicesService = {
      ...availableMediaDevices,
      listDevices: () =>
        delayListing
          ? new Promise<MediaDevice[]>((_resolve, reject) => (rejectListing = reject))
          : availableMediaDevices.listDevices(),
    };
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => new FakeMediaRoom(),
      undefined,
      media,
    );
    adapter.setAccount("old-account");
    await adapter.refreshDevices();
    delayListing = true;
    const refresh = adapter.refreshDevices();
    try {
      await vi.waitFor(() => expect(rejectListing).toBeDefined());
      adapter.setAccount(null);
      delayListing = false;
      rejectListing!(new Error("Old device listing failed"));
      await refresh;
      await adapter.refreshDevices();
      expect(adapter.getSnapshot().networkWarning).toBeUndefined();
    } finally {
      rejectListing?.(new Error("Old device listing cancelled"));
      await adapter.leave();
    }
  });

  it("does not start screen sharing on a replacement room after source selection", async () => {
    let finishSelection: (() => void) | undefined;
    const selection = new Promise<boolean>((resolve) => {
      finishSelection = () => resolve(true);
    });
    const selectScreenSource = vi.fn(() => selection);
    const oldDriver = new FakeMediaRoom();
    const newDriver = new FakeMediaRoom();
    const loader = vi.fn().mockResolvedValueOnce(oldDriver).mockResolvedValueOnce(newDriver);
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(selectScreenSource),
      loader,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("old-account");
      await adapter.join("old-room");
      const pendingShare = adapter.startScreenShare({
        sourceId: "screen:test",
        sourceName: "Test source",
        systemAudioRequested: true,
        systemAudioAvailable: true,
        quality: "balanced",
        frameRate: 30,
      });
      expect(selectScreenSource).toHaveBeenCalledOnce();
      adapter.setAccount("new-account");
      await adapter.join("new-room");
      finishSelection!();
      await pendingShare;
      expect(newDriver.screenCalls).toHaveLength(0);
      expect(adapter.getSnapshot()).toMatchObject({
        status: "connected",
        resourceId: "new-room",
        screenShare: { status: "idle" },
      });
    } finally {
      finishSelection?.();
      await adapter.leave();
    }
  });

  it("cancels a pending screen source selection without publishing after stop", async () => {
    let finishSelection: (() => void) | undefined;
    const selectScreenSource = vi.fn(
      () =>
        new Promise<boolean>((resolve) => {
          finishSelection = () => resolve(true);
        }),
    );
    const driver = new FakeMediaRoom();
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(selectScreenSource),
      async () => driver,
    );
    await adapter.join("voice-selection-cancel");
    const start = adapter.startScreenShare({
      sourceId: "screen:old",
      sourceName: "Old",
      systemAudioRequested: false,
      systemAudioAvailable: false,
      quality: "balanced",
      frameRate: 30,
    });
    await adapter.stopScreenShare();
    finishSelection!();
    await start;
    expect(driver.screenCalls).toHaveLength(1);
    expect(driver.participants[0]!.screenShareEnabled).toBe(false);
    expect(adapter.getSnapshot().screenShare.status).toBe("idle");
    await adapter.leave();
  });

  it("cleans up publication that finishes after screen sharing was stopped", async () => {
    let finishPublication: (() => void) | undefined;
    const driver = new FakeMediaRoom();
    const original = driver.setScreenShareEnabled.bind(driver);
    const screenCall = vi
      .spyOn(driver, "setScreenShareEnabled")
      .mockImplementation((enabled, options) => {
        if (enabled)
          return new Promise((resolve) => {
            finishPublication = () => {
              void original(enabled, options).then(resolve);
            };
          });
        return original(enabled, options);
      });
    const adapter = new LiveKitCallAdapter(tokens, platform(), async () => driver);
    await adapter.join("voice-publication-cancel");
    const start = adapter.startScreenShare({
      sourceId: "screen:old",
      sourceName: "Old",
      systemAudioRequested: false,
      systemAudioAvailable: false,
      quality: "balanced",
      frameRate: 30,
    });
    await vi.waitFor(() => expect(finishPublication).toBeDefined());
    const stop = adapter.stopScreenShare();
    await stop;
    finishPublication!();
    await start;
    expect(screenCall.mock.calls.map(([enabled]) => enabled)).toEqual([true, false, false]);
    expect(driver.participants[0]!.screenShareEnabled).toBe(false);
    expect(adapter.getSnapshot().screenShare.status).toBe("idle");
    await adapter.leave();
  });

  it("does not let an older screen operation stop or reset a newer share", async () => {
    let finishOld: (() => void) | undefined;
    const driver = new FakeMediaRoom();
    const original = driver.setScreenShareEnabled.bind(driver);
    let delayed = true;
    const screenCall = vi
      .spyOn(driver, "setScreenShareEnabled")
      .mockImplementation((enabled, options) => {
        if (enabled && delayed) {
          delayed = false;
          return new Promise((resolve) => {
            finishOld = () => {
              void original(enabled, options).then(resolve);
            };
          });
        }
        return original(enabled, options);
      });
    const adapter = new LiveKitCallAdapter(tokens, platform(), async () => driver);
    await adapter.join("voice-replacement-share");
    const oldStart = adapter.startScreenShare({
      sourceId: "screen:old",
      sourceName: "Old",
      systemAudioRequested: false,
      systemAudioAvailable: false,
      quality: "balanced",
      frameRate: 30,
    });
    await vi.waitFor(() => expect(finishOld).toBeDefined());
    await adapter.stopScreenShare();
    const newStart = adapter.startScreenShare({
      sourceId: "screen:new",
      sourceName: "New",
      systemAudioRequested: false,
      systemAudioAvailable: false,
      quality: "motion",
      frameRate: 60,
    });
    expect(screenCall.mock.calls.filter(([enabled]) => enabled)).toHaveLength(1);
    finishOld!();
    await Promise.all([oldStart, newStart]);
    expect(screenCall.mock.calls.map(([enabled]) => enabled)).toEqual([true, false, false, true]);
    expect(driver.participants[0]!.screenShareEnabled).toBe(true);
    expect(adapter.getSnapshot().screenShare).toMatchObject({
      status: "active",
      sourceId: "screen:new",
    });
    await adapter.leave();
  });

  it("starts sharing in a replacement room while the old publication never settles", async () => {
    let oldEnableStarted: (() => void) | undefined;
    const oldEnableEntered = new Promise<void>((resolve) => {
      oldEnableStarted = resolve;
    });
    const oldDriver = new FakeMediaRoom();
    const original = oldDriver.setScreenShareEnabled.bind(oldDriver);
    vi.spyOn(oldDriver, "setScreenShareEnabled").mockImplementation((enabled, options) => {
      if (enabled)
        return new Promise<Awaited<ReturnType<typeof original>>>(() => {
          oldEnableStarted?.();
        });
      return original(enabled, options);
    });
    const newDriver = new FakeMediaRoom();
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      vi.fn().mockResolvedValueOnce(oldDriver).mockResolvedValueOnce(newDriver),
    );
    adapter.setAccount("old-account");
    await adapter.join("old-room");
    void adapter.startScreenShare({
      sourceId: "screen:old",
      sourceName: "Old",
      systemAudioRequested: false,
      systemAudioAvailable: false,
      quality: "balanced",
      frameRate: 30,
    });
    await oldEnableEntered;
    await adapter.stopScreenShare();
    await adapter.leave();
    adapter.setAccount("new-account");
    await adapter.join("new-room");
    await adapter.startScreenShare({
      sourceId: "screen:new",
      sourceName: "New",
      systemAudioRequested: false,
      systemAudioAvailable: false,
      quality: "balanced",
      frameRate: 30,
    });
    expect(newDriver.participants[0]!.screenShareEnabled).toBe(true);
    expect(adapter.getSnapshot().screenShare).toMatchObject({
      status: "active",
      sourceId: "screen:new",
    });
  });

  it("tears down a late publication on its old driver without stopping the replacement room", async () => {
    let finishOld: (() => void) | undefined;
    const oldDriver = new FakeMediaRoom();
    const original = oldDriver.setScreenShareEnabled.bind(oldDriver);
    const oldCalls = vi
      .spyOn(oldDriver, "setScreenShareEnabled")
      .mockImplementation((enabled, options) => {
        if (enabled)
          return new Promise((resolve) => {
            finishOld = () => {
              void original(enabled, options).then(resolve);
            };
          });
        return original(enabled, options);
      });
    const newDriver = new FakeMediaRoom();
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      vi.fn().mockResolvedValueOnce(oldDriver).mockResolvedValueOnce(newDriver),
    );
    adapter.setAccount("old-account");
    await adapter.join("old-room");
    const oldStart = adapter.startScreenShare({
      sourceId: "screen:old",
      sourceName: "Old",
      systemAudioRequested: false,
      systemAudioAvailable: false,
      quality: "balanced",
      frameRate: 30,
    });
    await vi.waitFor(() => expect(finishOld).toBeDefined());
    adapter.setAccount("new-account");
    await adapter.join("new-room");
    const newStart = adapter.startScreenShare({
      sourceId: "screen:new",
      sourceName: "New",
      systemAudioRequested: false,
      systemAudioAvailable: false,
      quality: "motion",
      frameRate: 60,
    });
    finishOld!();
    await Promise.all([oldStart, newStart]);
    expect(oldCalls.mock.calls.map(([enabled]) => enabled)).toEqual([true, false]);
    expect(oldDriver.participants[0]!.screenShareEnabled).toBe(false);
    expect(newDriver.participants[0]!.screenShareEnabled).toBe(true);
    expect(newDriver.screenCalls).toHaveLength(1);
    expect(adapter.getSnapshot().screenShare).toMatchObject({
      status: "active",
      sourceId: "screen:new",
    });
    await adapter.leave();
  });

  it("does not deafen a replacement room when an old mute finishes late", async () => {
    let finishMute: (() => void) | undefined;
    const oldDriver = new FakeMediaRoom();
    const newDriver = new FakeMediaRoom();
    const loader = vi.fn().mockResolvedValueOnce(oldDriver).mockResolvedValueOnce(newDriver);
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(),
      loader,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("old-account");
      await adapter.join("old-room");
      vi.spyOn(oldDriver, "setMicrophoneEnabled").mockImplementation(
        () => new Promise<boolean>((resolve) => (finishMute = () => resolve(false))),
      );
      const pendingDeafen = adapter.setDeafened(true);
      expect(finishMute).toBeDefined();
      adapter.setAccount("new-account");
      await adapter.join("new-room");
      await adapter.setMicrophone(false);
      finishMute!();
      await pendingDeafen;
      expect(adapter.getSnapshot()).toMatchObject({
        resourceId: "new-room",
        microphoneEnabled: false,
        deafened: false,
      });
    } finally {
      finishMute?.();
      await adapter.leave();
    }
  });

  it("does not retry a rejected old screen share on a replacement room", async () => {
    let rejectShare: ((error: Error) => void) | undefined;
    const selectScreenSource = vi.fn(async () => true);
    const oldDriver = new FakeMediaRoom();
    const original = oldDriver.setScreenShareEnabled.bind(oldDriver);
    vi.spyOn(oldDriver, "setScreenShareEnabled").mockImplementation((enabled, options) =>
      enabled
        ? new Promise((_resolve, reject) => (rejectShare = reject))
        : original(enabled, options),
    );
    const newDriver = new FakeMediaRoom();
    const loader = vi.fn().mockResolvedValueOnce(oldDriver).mockResolvedValueOnce(newDriver);
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(selectScreenSource),
      loader,
      undefined,
      availableMediaDevices,
    );
    try {
      adapter.setAccount("old-account");
      await adapter.join("old-room");
      const pendingShare = adapter.startScreenShare({
        sourceId: "screen:test",
        sourceName: "Test source",
        systemAudioRequested: true,
        systemAudioAvailable: true,
        quality: "balanced",
        frameRate: 30,
      });
      await vi.waitFor(() => expect(rejectShare).toBeDefined());
      adapter.setAccount("new-account");
      await adapter.join("new-room");
      rejectShare!(new Error("Old audio capture failed"));
      await pendingShare;
      expect(selectScreenSource).toHaveBeenCalledOnce();
      expect(newDriver.screenCalls).toHaveLength(0);
      expect(adapter.getSnapshot()).toMatchObject({
        status: "connected",
        resourceId: "new-room",
        screenShare: { status: "idle" },
      });
    } finally {
      rejectShare?.(new Error("Old share cancelled"));
      await adapter.leave();
    }
  });

  it("ignores a device selection whose enumeration finishes after logout and rejoin", async () => {
    let finishListing: ((devices: MediaDevice[]) => void) | undefined;
    const delayedList = new Promise<MediaDevice[]>((resolve) => {
      finishListing = resolve;
    });
    let delayListing = false;
    const listDevices = vi.fn(() =>
      delayListing ? delayedList : availableMediaDevices.listDevices(),
    );
    const oldDriver = new FakeMediaRoom();
    const newDriver = new FakeMediaRoom();
    const loader = vi.fn().mockResolvedValueOnce(oldDriver).mockResolvedValueOnce(newDriver);
    const adapter = new LiveKitCallAdapter(tokens, platform(), loader, undefined, {
      ...availableMediaDevices,
      listDevices,
    });
    try {
      adapter.setAccount("old-account");
      await adapter.join("old-room");
      delayListing = true;
      const listCount = listDevices.mock.calls.length;
      const selection = adapter.selectDevice("videoinput", "missing-camera");
      await vi.waitFor(() => expect(listDevices).toHaveBeenCalledTimes(listCount + 1));
      adapter.setAccount(null);
      await adapter.leave();
      adapter.setAccount("new-account");
      delayListing = false;
      const rejoin = adapter.join("new-room");
      finishListing!(await availableMediaDevices.listDevices());
      await selection;
      await rejoin;
      expect(oldDriver.switchCalls).not.toContainEqual(["videoinput", "missing-camera"]);
      expect(newDriver.switchCalls).not.toContainEqual(["videoinput", "missing-camera"]);
      expect(adapter.getSnapshot()).toMatchObject({
        status: "connected",
        resourceId: "new-room",
        preferredDevices: {},
        selectedDevices: { cameraId: "camera-1" },
      });
    } finally {
      finishListing?.(await availableMediaDevices.listDevices());
      await adapter.leave();
    }
  });

  it("does not fall back on an old room when a device switch finishes after logout", async () => {
    let finishSwitch: (() => void) | undefined;
    const switching = new Promise<void>((resolve) => {
      finishSwitch = resolve;
    });
    let devices: MediaDevice[] = [{ id: "mic-1", kind: "audioinput", label: "Mic 1" }];
    const driver = new FakeMediaRoom();
    const originalSwitch = driver.switchDevice.bind(driver);
    const switchDevice = vi.spyOn(driver, "switchDevice").mockImplementation(async (kind, id) => {
      if (kind === "audioinput" && id === "mic-2") {
        await switching;
        return false;
      }
      return originalSwitch(kind, id);
    });
    const adapter = new LiveKitCallAdapter(tokens, platform(), async () => driver, undefined, {
      ...availableMediaDevices,
      listDevices: async () => devices,
    });
    try {
      adapter.setAccount("account-a");
      await adapter.join("old-room");
      devices = [{ id: "mic-2", kind: "audioinput", label: "Mic 2" }];
      const refresh = adapter.refreshDevices();
      await vi.waitFor(() => expect(switchDevice).toHaveBeenCalledWith("audioinput", "mic-2"));
      adapter.setAccount(null);
      await adapter.leave();
      finishSwitch!();
      await refresh;
      expect(switchDevice).not.toHaveBeenCalledWith("audioinput", "default");
      expect(adapter.getSnapshot().status).toBe("idle");
    } finally {
      finishSwitch?.();
      await adapter.leave();
    }
  });

  it("accepts only credential-free WSS media origins from the build allowlist", () => {
    const allowed = new Set(["wss://media.orbitchat.example"]);
    expect(isAllowedMediaUrl("wss://media.orbitchat.example/rtc", allowed)).toBe(true);
    expect(isAllowedMediaUrl("ws://media.orbitchat.example", allowed)).toBe(false);
    expect(isAllowedMediaUrl("wss://media.orbitchat.example.attacker.test", allowed)).toBe(false);
    expect(isAllowedMediaUrl("wss://user:secret@media.orbitchat.example", allowed)).toBe(false);
    expect(isAllowedMediaUrl("not-a-url", allowed)).toBe(false);
  });
  it("maps bounded participant metadata without trusting malformed JSON", () => {
    expect(mapMediaParticipant(localParticipant)).toMatchObject({
      user: { username: "ada", displayName: "Ada Kestrel", initials: "AK" },
      microphone: "muted",
    });
    const unnamed = {
      ...localParticipant,
      identity: "solo",
      metadata: "not-json",
    };
    delete unnamed.name;
    expect(mapMediaParticipant(unnamed)).toMatchObject({
      user: { displayName: "solo", initials: "S", bio: "" },
    });
    expect(
      mapMediaParticipant({
        ...localParticipant,
        identity: "?",
        name: " ",
        metadata: JSON.stringify({ displayName: 42, username: "x".repeat(100), bio: [] }),
      }).user.initials,
    ).toBe("?");
  });

  it("joins, publishes only confirmed device state, reconnects, and falls back to video-only", async () => {
    const driver = new FakeMediaRoom();
    const selectScreenSource = vi.fn(async () => true);
    const getMediaToken = vi.fn(tokens.getMediaToken);
    const adapter = new LiveKitCallAdapter(
      { getMediaToken },
      platform(selectScreenSource),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    const states: string[] = [];
    const unsubscribe = adapter.subscribe((snapshot) => states.push(snapshot.status));

    await adapter.selectDevice("audioinput", "microphone-1");
    await adapter.join("voice-1");
    expect(getMediaToken).toHaveBeenCalledWith("voice-1", "voice_channel");
    expect(adapter.getSnapshot()).toMatchObject({
      status: "connected",
      resourceType: "voice_channel",
      resourceId: "voice-1",
      microphoneEnabled: true,
      selectedDevices: { microphoneId: "microphone-1" },
    });
    await adapter.setCamera(true);
    await adapter.setMicrophone(false);
    await adapter.setDeafened(true);
    expect(adapter.getSnapshot()).toMatchObject({
      cameraEnabled: true,
      microphoneEnabled: false,
      deafened: true,
    });

    driver.screenMode = "audio-fails";
    await adapter.startScreenShare({
      sourceId: "screen:1",
      sourceName: "Display 1",
      systemAudioRequested: true,
      systemAudioAvailable: true,
      quality: "detail",
      frameRate: 30,
    });
    expect(selectScreenSource).toHaveBeenCalledTimes(2);
    expect(driver.screenCalls.map((call) => call.audio)).toEqual([true, false]);
    expect(adapter.getSnapshot().screenShare).toMatchObject({
      status: "active",
      systemAudioRequested: true,
      systemAudioActive: false,
    });
    expect(adapter.getSnapshot().networkWarning).toContain("system audio");

    const media = document.createElement("video");
    const detach = adapter.attachTrack("participant-local", "screen-share", media);
    expect(driver.attach).toHaveBeenCalledWith("participant-local", "screen-share", media);
    detach();

    driver.emit("reconnecting");
    expect(adapter.getSnapshot().status).toBe("reconnecting");
    driver.emit("reconnected");
    expect(adapter.getSnapshot().status).toBe("connected");
    driver.emit("tracks-changed");
    driver.emit("participants-changed");
    await adapter.stopScreenShare();
    await adapter.leave();
    expect(adapter.getSnapshot().status).toBe("idle");
    await adapter.join("dm-niko", "direct_call");
    expect(getMediaToken).toHaveBeenLastCalledWith("dm-niko", "direct_call");
    expect(adapter.getSnapshot()).toMatchObject({
      status: "connected",
      resourceType: "direct_call",
      resourceId: "dm-niko",
    });
    await adapter.leave();
    expect(states).toContain("joining");
    unsubscribe();
  });

  it("reports denied capture and a portal failure after best-effort track teardown", async () => {
    const deniedDriver = new FakeMediaRoom();
    deniedDriver.stopFails = true;
    const deniedError = new Error("Permission denied");
    deniedError.name = "NotAllowedError";
    const denied = new LiveKitCallAdapter(
      tokens,
      platform(
        vi.fn(async () => {
          throw deniedError;
        }),
      ),
      async () => deniedDriver,
      undefined,
      availableMediaDevices,
    );
    try {
      await denied.join("voice-denied");
      await denied.startScreenShare({
        sourceId: "screen:denied",
        sourceName: "Denied",
        systemAudioRequested: false,
        systemAudioAvailable: false,
        quality: "balanced",
        frameRate: 30,
      });
      expect(denied.getSnapshot().screenShare).toMatchObject({
        status: "failed",
        systemAudioActive: false,
      });
      expect(denied.getSnapshot().screenShare.error).toMatch(/cancelled or denied/u);
      expect(deniedDriver.screenCalls).toEqual([
        { audio: false, quality: "balanced", frameRate: 30 },
      ]);
    } finally {
      await denied.leave();
    }

    const portalDriver = new FakeMediaRoom();
    portalDriver.screenMode = "fails";
    const portal = new LiveKitCallAdapter(
      tokens,
      platform(),
      async () => portalDriver,
      undefined,
      availableMediaDevices,
    );
    try {
      await portal.join("voice-portal");
      await portal.startScreenShare({
        sourceId: "screen:portal",
        sourceName: "Portal",
        systemAudioRequested: false,
        systemAudioAvailable: false,
        quality: "motion",
        frameRate: 60,
      });
      expect(portalDriver.screenCalls).toHaveLength(2);
      expect(portal.getSnapshot().screenShare).toMatchObject({
        status: "failed",
      });
      expect(portal.getSnapshot().screenShare.error).toMatch(/PipeWire and your desktop portal/u);
    } finally {
      await portal.leave();
    }
  });

  it("reports connection, device, capture, and track failures without optimistic success", async () => {
    const blockedLoader = vi.fn(async () => new FakeMediaRoom());
    const blocked = new LiveKitCallAdapter(
      {
        getMediaToken: async () => ({
          url: "wss://media.attacker.test",
          token: "blocked",
          room: "blocked",
          expiresAt: "2026-07-13T18:00:00.000Z",
        }),
      },
      platform(),
      blockedLoader,
    );
    await blocked.join("voice-blocked");
    expect(blocked.getSnapshot().status).toBe("failed");
    expect(blockedLoader).not.toHaveBeenCalled();

    const failedDriver = new FakeMediaRoom();
    failedDriver.connectFails = true;
    const failed = new LiveKitCallAdapter(tokens, platform(), async () => failedDriver);
    await failed.join("voice-fail");
    expect(failed.getSnapshot()).toMatchObject({ status: "failed" });

    const driver = new FakeMediaRoom();
    const adapter = new LiveKitCallAdapter(
      tokens,
      platform(vi.fn(async () => false)),
      async () => driver,
      undefined,
      availableMediaDevices,
    );
    await adapter.join("voice-2");
    driver.microphoneFails = true;
    await adapter.setMicrophone(false);
    expect(adapter.getSnapshot().networkWarning).toContain("microphone");
    driver.cameraFails = true;
    await adapter.setCamera(true);
    expect(adapter.getSnapshot().cameraEnabled).toBe(false);
    driver.deviceMode = "missing";
    await adapter.selectDevice("videoinput", "missing-camera");
    expect(adapter.getSnapshot().selectedDevices.cameraId).toBe("camera-1");
    driver.deviceMode = "throws";
    await adapter.selectDevice("audiooutput", "gone-speaker");
    expect(adapter.getSnapshot().networkWarning).toContain("disappeared");
    await adapter.startScreenShare({
      sourceId: "missing",
      sourceName: "Missing",
      systemAudioRequested: false,
      systemAudioAvailable: false,
      quality: "balanced",
      frameRate: 15,
    });
    expect(adapter.getSnapshot().screenShare.status).toBe("failed");
    driver.stopFails = true;
    await adapter.stopScreenShare();
    expect(adapter.getSnapshot().screenShare.status).toBe("idle");
    driver.emit("disconnected");
    expect(adapter.getSnapshot().status).toBe("failed");
    expect(adapter.attachTrack("unknown", "camera", document.createElement("video"))).toBeTypeOf(
      "function",
    );
  });
});

describe("browser media device adapter", () => {
  it("notifies active device-change subscribers and removes the browser listener after the last one", () => {
    const originalMediaDevices = navigator.mediaDevices;
    const addEventListener = vi.fn();
    const removeEventListener = vi.fn();
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: { addEventListener, removeEventListener },
    });
    try {
      const service = new BrowserMediaDevicesService();
      const first = vi.fn();
      const second = vi.fn();
      const unsubscribeFirst = service.onDevicesChanged(first);
      const unsubscribeSecond = service.onDevicesChanged(second);
      expect(addEventListener).toHaveBeenCalledOnce();
      const notify = addEventListener.mock.calls[0]![1] as () => void;
      notify();
      expect(first).toHaveBeenCalledOnce();
      expect(second).toHaveBeenCalledOnce();
      unsubscribeFirst();
      notify();
      expect(first).toHaveBeenCalledOnce();
      expect(second).toHaveBeenCalledTimes(2);
      expect(removeEventListener).not.toHaveBeenCalled();
      unsubscribeSecond();
      expect(removeEventListener).toHaveBeenCalledWith("devicechange", notify);
    } finally {
      Object.defineProperty(navigator, "mediaDevices", {
        configurable: true,
        value: originalMediaDevices,
      });
    }
  });

  it("does not clear a replacement preview when an older active session stops", async () => {
    const originalMediaDevices = navigator.mediaDevices;
    const stopA = vi.fn();
    const stopB = vi.fn();
    const streamA = { getTracks: () => [{ stop: stopA }] } as unknown as MediaStream;
    const streamB = { getTracks: () => [{ stop: stopB }] } as unknown as MediaStream;
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: {
        getUserMedia: async ({ video }: { video: { deviceId: { exact: string } } }) =>
          video.deviceId.exact === "camera-a" ? streamA : streamB,
      },
    });
    const video = document.createElement("video");
    const pause = vi.fn();
    Object.defineProperty(video, "play", {
      configurable: true,
      value: vi.fn(async () => undefined),
    });
    Object.defineProperty(video, "pause", { configurable: true, value: pause });
    try {
      const service = new BrowserMediaDevicesService();
      const sessionA = await service.startCameraPreview("camera-a", video);
      const sessionB = await service.startCameraPreview("camera-b", video);
      sessionA.stop();
      expect(video.srcObject).toBe(streamB);
      expect(pause).not.toHaveBeenCalled();
      expect(stopA).toHaveBeenCalledOnce();
      expect(stopB).not.toHaveBeenCalled();
      sessionB.stop();
      expect(video.srcObject).toBeNull();
      expect(stopB).toHaveBeenCalledOnce();
    } finally {
      Object.defineProperty(navigator, "mediaDevices", {
        configurable: true,
        value: originalMediaDevices,
      });
    }
  });

  it("keeps the newer camera preview bound when an older request finishes late", async () => {
    const originalMediaDevices = navigator.mediaDevices;
    const pending = new Map<string, (stream: MediaStream) => void>();
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: {
        getUserMedia: ({ video }: { video: { deviceId: { exact: string } } }) =>
          new Promise<MediaStream>((resolve) => pending.set(video.deviceId.exact, resolve)),
      },
    });
    const video = document.createElement("video");
    const pause = vi.fn();
    Object.defineProperty(video, "play", {
      configurable: true,
      value: vi.fn(async () => undefined),
    });
    Object.defineProperty(video, "pause", { configurable: true, value: pause });
    const stopA = vi.fn();
    const stopB = vi.fn();
    const streamA = { getTracks: () => [{ stop: stopA }] } as unknown as MediaStream;
    const streamB = { getTracks: () => [{ stop: stopB }] } as unknown as MediaStream;
    try {
      const service = new BrowserMediaDevicesService();
      const requestA = service.startCameraPreview("camera-a", video);
      const requestB = service.startCameraPreview("camera-b", video);
      pending.get("camera-b")!(streamB);
      const sessionB = await requestB;
      pending.get("camera-a")!(streamA);
      const sessionA = await requestA;
      sessionA.stop();
      expect(video.srcObject).toBe(streamB);
      expect(pause).not.toHaveBeenCalled();
      expect(stopA).toHaveBeenCalledOnce();
      expect(stopB).not.toHaveBeenCalled();
      sessionB.stop();
      expect(video.srcObject).toBeNull();
      expect(stopB).toHaveBeenCalledOnce();
    } finally {
      Object.defineProperty(navigator, "mediaDevices", {
        configurable: true,
        value: originalMediaDevices,
      });
    }
  });

  it("does not clear the newer camera when an older play attempt rejects", async () => {
    const originalMediaDevices = navigator.mediaDevices;
    const stopA = vi.fn();
    const stopB = vi.fn();
    const streamA = { getTracks: () => [{ stop: stopA }] } as unknown as MediaStream;
    const streamB = { getTracks: () => [{ stop: stopB }] } as unknown as MediaStream;
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: {
        getUserMedia: async ({ video }: { video: { deviceId: { exact: string } } }) =>
          video.deviceId.exact === "camera-a" ? streamA : streamB,
      },
    });
    let rejectPlay: ((error: Error) => void) | undefined;
    const video = document.createElement("video");
    const pause = vi.fn();
    Object.defineProperty(video, "play", {
      configurable: true,
      value: vi
        .fn()
        .mockImplementationOnce(
          () =>
            new Promise<void>((_resolve, reject) => {
              rejectPlay = reject;
            }),
        )
        .mockResolvedValue(undefined),
    });
    Object.defineProperty(video, "pause", { configurable: true, value: pause });
    try {
      const service = new BrowserMediaDevicesService();
      const requestA = service.startCameraPreview("camera-a", video);
      await vi.waitFor(() => expect(video.srcObject).toBe(streamA));
      const sessionB = await service.startCameraPreview("camera-b", video);
      rejectPlay!(new Error("play failed"));
      await expect(requestA).rejects.toThrow("play failed");
      expect(video.srcObject).toBe(streamB);
      expect(pause).not.toHaveBeenCalled();
      expect(stopA).toHaveBeenCalledOnce();
      expect(stopB).not.toHaveBeenCalled();
      sessionB.stop();
      expect(stopB).toHaveBeenCalledOnce();
    } finally {
      Object.defineProperty(navigator, "mediaDevices", {
        configurable: true,
        value: originalMediaDevices,
      });
    }
  });

  it("releases an acquired microphone when audio setup fails", async () => {
    const originalMediaDevices = navigator.mediaDevices;
    const originalAudioContext = globalThis.AudioContext;
    const stop = vi.fn();
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: { getUserMedia: async () => ({ getTracks: () => [{ stop }] }) },
    });
    Object.defineProperty(globalThis, "AudioContext", {
      configurable: true,
      value: class {
        constructor() {
          throw new Error("Audio setup failed");
        }
      },
    });
    try {
      await expect(
        new BrowserMediaDevicesService().startMicrophoneTest(undefined, vi.fn()),
      ).rejects.toThrow("Audio setup failed");
      expect(stop).toHaveBeenCalledOnce();
    } finally {
      Object.defineProperty(navigator, "mediaDevices", {
        configurable: true,
        value: originalMediaDevices,
      });
      Object.defineProperty(globalThis, "AudioContext", {
        configurable: true,
        value: originalAudioContext,
      });
    }
  });

  it("disconnects the audio source and closes the context when analyser setup fails", async () => {
    const originalMediaDevices = navigator.mediaDevices;
    const originalAudioContext = globalThis.AudioContext;
    const stop = vi.fn();
    const disconnect = vi.fn();
    const close = vi.fn(async () => undefined);
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: { getUserMedia: async () => ({ getTracks: () => [{ stop }] }) },
    });
    Object.defineProperty(globalThis, "AudioContext", {
      configurable: true,
      value: class {
        createMediaStreamSource() {
          return { disconnect };
        }
        createAnalyser() {
          throw new Error("Analyser unavailable");
        }
        close() {
          return close();
        }
      },
    });
    try {
      await expect(
        new BrowserMediaDevicesService().startMicrophoneTest(undefined, vi.fn()),
      ).rejects.toThrow("Analyser unavailable");
      expect(disconnect).toHaveBeenCalledOnce();
      expect(stop).toHaveBeenCalledOnce();
      expect(close).toHaveBeenCalledOnce();
    } finally {
      Object.defineProperty(navigator, "mediaDevices", {
        configurable: true,
        value: originalMediaDevices,
      });
      Object.defineProperty(globalThis, "AudioContext", {
        configurable: true,
        value: originalAudioContext,
      });
    }
  });

  it("releases a camera track and clears its preview when playback is denied", async () => {
    const originalMediaDevices = navigator.mediaDevices;
    const stop = vi.fn();
    const stream = { getTracks: () => [{ stop }] } as unknown as MediaStream;
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: { getUserMedia: async () => stream },
    });
    const video = document.createElement("video");
    const pause = vi.fn();
    Object.defineProperty(video, "play", {
      configurable: true,
      value: vi.fn(async () => {
        throw new Error("Playback denied");
      }),
    });
    Object.defineProperty(video, "pause", { configurable: true, value: pause });
    try {
      await expect(
        new BrowserMediaDevicesService().startCameraPreview(undefined, video),
      ).rejects.toThrow("Playback denied");
      expect(video.srcObject).toBeNull();
      expect(pause).toHaveBeenCalledOnce();
      expect(stop).toHaveBeenCalledOnce();
    } finally {
      Object.defineProperty(navigator, "mediaDevices", {
        configurable: true,
        value: originalMediaDevices,
      });
    }
  });

  it("returns no devices when enumeration is unavailable and maps supported kinds", async () => {
    const original = navigator.mediaDevices;
    Object.defineProperty(navigator, "mediaDevices", { configurable: true, value: undefined });
    const unavailable = new BrowserMediaDevicesService();
    expect(await unavailable.listDevices()).toEqual([]);
    await expect(unavailable.startMicrophoneTest(undefined, vi.fn())).rejects.toThrow(
      /unavailable/u,
    );
    await expect(
      unavailable.startCameraPreview(undefined, document.createElement("video")),
    ).rejects.toThrow(/unavailable/u);
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: {
        enumerateDevices: async () => [
          { deviceId: "mic", kind: "audioinput", label: "Desk microphone" },
          { deviceId: "speaker", kind: "audiooutput", label: "" },
          { deviceId: "camera", kind: "videoinput", label: "Camera" },
          { deviceId: "other", kind: "other", label: "Ignored" },
        ],
      },
    });
    expect(await new BrowserMediaDevicesService().listDevices()).toEqual([
      { id: "mic", kind: "audioinput", label: "Desk microphone" },
      { id: "speaker", kind: "audiooutput", label: "Available audiooutput 2" },
      { id: "camera", kind: "videoinput", label: "Camera" },
    ]);
    Object.defineProperty(navigator, "mediaDevices", { configurable: true, value: original });
  });

  it("owns and disposes real microphone-test and camera-preview tracks", async () => {
    vi.useFakeTimers();
    const originalMediaDevices = navigator.mediaDevices;
    const originalAudioContext = globalThis.AudioContext;
    const stopTrack = vi.fn();
    const endedListeners = new Map<string, () => void>();
    const track = {
      stop: stopTrack,
      getSettings: () => ({ noiseSuppression: false, echoCancellation: false }),
      getCapabilities: () => ({
        noiseSuppression: [true, false],
        echoCancellation: [true, false],
      }),
      addEventListener: vi.fn((event: string, listener: () => void) => {
        endedListeners.set(event, listener);
      }),
      removeEventListener: vi.fn((event: string) => {
        endedListeners.delete(event);
      }),
    };
    const stream = {
      getTracks: () => [track],
      getAudioTracks: () => [track],
    } as unknown as MediaStream;
    const source = { connect: vi.fn(), disconnect: vi.fn() };
    const analyser = {
      fftSize: 0,
      getFloatTimeDomainData: (samples: Float32Array) => samples.fill(0.25),
    };
    const close = vi.fn(async () => undefined);
    class FakeAudioContext {
      public createMediaStreamSource(): MediaStreamAudioSourceNode {
        return source as unknown as MediaStreamAudioSourceNode;
      }
      public createAnalyser(): AnalyserNode {
        return analyser as unknown as AnalyserNode;
      }
      public close(): Promise<void> {
        return close();
      }
    }
    const getUserMedia = vi.fn(async () => stream);
    Object.defineProperty(globalThis, "AudioContext", {
      configurable: true,
      value: FakeAudioContext,
    });
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: {
        getUserMedia,
        enumerateDevices: async () => [],
        getSupportedConstraints: () => ({
          noiseSuppression: true,
          echoCancellation: true,
          autoGainControl: true,
          voiceIsolation: true,
        }),
      },
    });
    try {
      const service = new BrowserMediaDevicesService();
      const levels: Array<number | null> = [];
      const microphone = await service.startMicrophoneTest("mic-1", (level) => levels.push(level));
      await vi.advanceTimersByTimeAsync(80);
      expect(levels).toEqual([1]);
      expect(getUserMedia).toHaveBeenCalledWith({
        audio: { deviceId: { exact: "mic-1" } },
        video: false,
      });
      expect(track.addEventListener).toHaveBeenCalledWith("ended", expect.any(Function));
      const audio = document.createElement("audio");
      const playMonitor = vi.fn(async () => undefined);
      const pauseMonitor = vi.fn();
      const selectOutput = vi.fn(async () => undefined);
      Object.defineProperties(audio, {
        play: { configurable: true, value: playMonitor },
        pause: { configurable: true, value: pauseMonitor },
        setSinkId: { configurable: true, value: selectOutput },
      });
      const originalCreateElement = document.createElement.bind(document);
      const createAudio = vi
        .spyOn(document, "createElement")
        .mockImplementation(((tagName: string) =>
          tagName === "audio"
            ? audio
            : originalCreateElement(tagName)) as typeof document.createElement);
      await microphone.setMonitoring?.(true, "selected-output");
      expect(selectOutput).toHaveBeenCalledWith("selected-output");
      expect(playMonitor).toHaveBeenCalledOnce();
      expect(audio.srcObject).toBe(stream);
      expect(audio.volume).toBe(0.25);
      createAudio.mockRestore();
      endedListeners.get("ended")?.();
      microphone.stop();
      microphone.stop();
      expect(levels.at(-1)).toBeNull();
      expect(source.disconnect).toHaveBeenCalledOnce();
      expect(close).toHaveBeenCalledOnce();
      expect(track.removeEventListener).toHaveBeenCalledOnce();
      expect(pauseMonitor).toHaveBeenCalledOnce();
      expect(audio.srcObject).toBeNull();
      await microphone.setMonitoring?.(true, "selected-output");
      expect(playMonitor).toHaveBeenCalledOnce();

      const processed = await service.startMicrophoneTest(undefined, vi.fn(), {
        noiseSuppression: false,
        echoCancellation: false,
        sensitivityMode: "manual",
        threshold: 0.2,
        pushToTalkEnabled: false,
        pushToTalkShortcut: { code: "KeyV", control: false, shift: false, alt: false, meta: false },
      });
      expect(getUserMedia).toHaveBeenLastCalledWith({
        audio: {
          noiseSuppression: false,
          echoCancellation: false,
          autoGainControl: false,
          voiceIsolation: false,
        },
        video: false,
      });
      expect(processed.processingSupport).toEqual({
        noiseSuppression: true,
        echoCancellation: true,
      });
      expect(processed.processingApplied).toEqual({
        noiseSuppression: true,
        echoCancellation: true,
      });
      processed.stop();
      expect(close).toHaveBeenCalledTimes(2);

      const video = document.createElement("video");
      const play = vi.fn(async () => undefined);
      const pause = vi.fn();
      Object.defineProperty(video, "play", { configurable: true, value: play });
      Object.defineProperty(video, "pause", { configurable: true, value: pause });
      const camera = await service.startCameraPreview("camera-1", video);
      expect(camera.kind).toBe("stream");
      expect(video.srcObject).toBe(stream);
      expect(play).toHaveBeenCalledOnce();
      camera.stop();
      camera.stop();
      expect(video.srcObject).toBeNull();
      expect(pause).toHaveBeenCalledOnce();
      expect(stopTrack).toHaveBeenCalledTimes(3);
    } finally {
      Object.defineProperty(navigator, "mediaDevices", {
        configurable: true,
        value: originalMediaDevices,
      });
      Object.defineProperty(globalThis, "AudioContext", {
        configurable: true,
        value: originalAudioContext,
      });
      vi.useRealTimers();
    }
  });
});
