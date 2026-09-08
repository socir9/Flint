import { describe, expect, it, vi } from "vitest";

import type { OrbitChatPlatformApi } from "../../src/shared/ipc";
import { BrowserMediaDevicesService } from "../../src/renderer/services/livekit/BrowserMediaDevicesService";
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
import type { MediaTokensService } from "../../src/renderer/services/ports";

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
  public deviceMode: "success" | "missing" | "throws" = "success";
  public screenMode: "success" | "audio-fails" | "fails" | "inactive" = "success";
  public stopFails = false;
  public readonly screenCalls: ScreenCaptureOptions[] = [];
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

  public async setMicrophoneEnabled(enabled: boolean): Promise<boolean> {
    if (this.microphoneFails) throw new Error("microphone failed");
    this.participants[0]!.microphoneEnabled = enabled;
    return enabled;
  }

  public async setCameraEnabled(enabled: boolean): Promise<boolean> {
    if (this.cameraFails) throw new Error("camera failed");
    this.participants[0]!.cameraEnabled = enabled;
    return enabled;
  }

  public async switchDevice(): Promise<boolean> {
    if (this.deviceMode === "throws") throw new Error("device disappeared");
    return this.deviceMode === "success";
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
    pickFiles: async () => [],
    readFileChunk: async () => new Uint8Array(),
    saveFile: async () => ({ status: "saved" }),
    showNotification: async () => false,
    listScreenSources: async () => [],
    selectScreenSource,
    openExternal: async () => false,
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
    expect(adapter.getSnapshot().selectedDevices.cameraId).toBeUndefined();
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
    const stream = { getTracks: () => [{ stop: stopTrack }] } as unknown as MediaStream;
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
      value: { getUserMedia, enumerateDevices: async () => [] },
    });
    try {
      const service = new BrowserMediaDevicesService();
      const levels: number[] = [];
      const microphone = await service.startMicrophoneTest("mic-1", (level) => levels.push(level));
      await vi.advanceTimersByTimeAsync(80);
      expect(levels).toEqual([1]);
      expect(getUserMedia).toHaveBeenCalledWith({
        audio: { deviceId: { exact: "mic-1" } },
        video: false,
      });
      microphone.stop();
      microphone.stop();
      expect(levels.at(-1)).toBe(0);
      expect(source.disconnect).toHaveBeenCalledOnce();
      expect(close).toHaveBeenCalledOnce();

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
      expect(stopTrack).toHaveBeenCalledTimes(2);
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
