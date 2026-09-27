import { afterEach, describe, expect, it, vi } from "vitest";

import { BrowserLiveKitRoomDriver } from "../../src/renderer/services/livekit/browser-driver";
import { defaultMicrophoneProcessing } from "../../src/renderer/services/livekit/microphone-processing";

describe("LiveKit microphone capture", () => {
  const originalMediaDevices = navigator.mediaDevices;
  afterEach(() => {
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: originalMediaDevices,
    });
  });

  function fixture(capable: boolean) {
    const settings = { noiseSuppression: true, echoCancellation: true };
    const track = {
      getCapabilities: () =>
        capable ? { noiseSuppression: [true, false], echoCancellation: [true, false] } : {},
      getSettings: () => ({ ...settings }),
      getConstraints: () => ({}),
      applyConstraints: vi.fn(async (options: MediaTrackConstraints) =>
        Object.assign(settings, options),
      ),
      pauseUpstream: vi.fn(async () => undefined),
      resumeUpstream: vi.fn(async () => undefined),
      mediaStreamTrack: null as unknown as MediaStreamTrack,
    };
    track.mediaStreamTrack = track as unknown as MediaStreamTrack;
    const participant = {
      isMicrophoneEnabled: false,
      getTrackPublication: () => ({ track }),
      setMicrophoneEnabled: vi.fn(async (enabled: boolean) => {
        participant.isMicrophoneEnabled = enabled;
      }),
    };
    const room = {
      localParticipant: participant,
      switchActiveDevice: vi.fn(async () => true),
      disconnect: vi.fn(async () => undefined),
    };
    class RoomConstructor {
      constructor() {
        return room;
      }
    }
    const driver = new BrowserLiveKitRoomDriver(
      {
        Room: RoomConstructor,
        Track: { Source: { Microphone: "microphone" } },
      } as unknown as ConstructorParameters<typeof BrowserLiveKitRoomDriver>[0],
      { supported: [], preferred: null, backup: null, fallbackReason: "test" },
      null,
    );
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: {
        getSupportedConstraints: () => ({ noiseSuppression: capable, echoCancellation: capable }),
      },
    });
    return { driver, track, participant };
  }

  it("applies ON and OFF to the captured track and pauses the published sender", async () => {
    const { driver, track, participant } = fixture(true);
    await driver.setMicrophoneEnabled(true, "mic-a", defaultMicrophoneProcessing);
    expect(participant.setMicrophoneEnabled).toHaveBeenCalledWith(true, {
      deviceId: "mic-a",
      noiseSuppression: true,
      echoCancellation: true,
    });
    const disabled = {
      ...defaultMicrophoneProcessing,
      noiseSuppression: false,
      echoCancellation: false,
    };
    expect(await driver.applyMicrophoneProcessing(disabled)).toEqual({
      support: { noiseSuppression: true, echoCancellation: true },
      applied: { noiseSuppression: true, echoCancellation: true },
    });
    expect(track.getSettings()).toMatchObject({ noiseSuppression: false, echoCancellation: false });
    await driver.setMicrophoneGate(false);
    expect(track.pauseUpstream).toHaveBeenCalledOnce();
    await driver.setMicrophoneGate(true);
    expect(track.resumeUpstream).toHaveBeenCalledOnce();
  });

  it("publishes an initially captured microphone muted until the upstream is gated", async () => {
    const { driver, track, participant } = fixture(true);
    let releasePublish: (() => void) | undefined;
    const publishing = new Promise<void>((resolve) => {
      releasePublish = resolve;
    });
    let published = false;
    let upstreamPaused = false;
    const captureTrack = Object.assign(track, {
      enabled: true,
      stop: vi.fn(),
      mute: vi.fn(async () => {
        captureTrack.enabled = false;
      }),
      unmute: vi.fn(async () => {
        expect(upstreamPaused).toBe(true);
        captureTrack.enabled = true;
      }),
      pauseUpstream: vi.fn(async () => {
        upstreamPaused = true;
      }),
    });
    const createTracks = vi.fn(async () => [captureTrack]);
    const publishTrack = vi.fn(async () => {
      expect(captureTrack.enabled).toBe(false);
      await publishing;
      published = true;
      return { track: captureTrack };
    });
    Object.assign(participant, {
      getTrackPublication: () => (published ? { track: captureTrack } : undefined),
      createTracks,
      publishTrack,
    });
    const enabling = driver.setMicrophoneEnabled(true, undefined, defaultMicrophoneProcessing);
    try {
      await vi.waitFor(() => expect(publishTrack).toHaveBeenCalledOnce());
      expect(captureTrack.enabled).toBe(false);
      expect(upstreamPaused).toBe(false);
      releasePublish?.();
      await enabling;
      expect(createTracks).toHaveBeenCalledOnce();
      expect(captureTrack.pauseUpstream).toHaveBeenCalledOnce();
      expect(upstreamPaused).toBe(true);
      expect(captureTrack.enabled).toBe(true);
    } finally {
      releasePublish?.();
    }
  });

  it("gates an existing muted publication before LiveKit unmutes it", async () => {
    const { driver, track, participant } = fixture(true);
    let upstreamPaused = false;
    const mutedTrack = Object.assign(track, {
      isMuted: true,
      pauseUpstream: vi.fn(async () => {
        upstreamPaused = true;
      }),
    });
    participant.getTrackPublication = () => ({ track: mutedTrack });
    participant.setMicrophoneEnabled.mockImplementation(async (enabled: boolean) => {
      if (enabled) expect(upstreamPaused).toBe(true);
      participant.isMicrophoneEnabled = enabled;
    });
    await driver.setMicrophoneEnabled(true, undefined, defaultMicrophoneProcessing);
    expect(mutedTrack.pauseUpstream).toHaveBeenCalledOnce();
  });

  it("does not unmute capture if LiveKit has no publication to gate", async () => {
    const { driver, track, participant } = fixture(true);
    const captureTrack = Object.assign(track, {
      stop: vi.fn(),
      mute: vi.fn(async () => undefined),
      unmute: vi.fn(async () => undefined),
    });
    Object.assign(participant, {
      getTrackPublication: () => undefined,
      createTracks: vi.fn(async () => [captureTrack]),
      publishTrack: vi.fn(async () => ({ track: captureTrack })),
    });
    await expect(
      driver.setMicrophoneEnabled(true, undefined, defaultMicrophoneProcessing),
    ).rejects.toThrow("Published microphone track is unavailable");
    expect(captureTrack.unmute).not.toHaveBeenCalled();
    expect(captureTrack.stop).toHaveBeenCalledOnce();
  });

  it("pauses a replacement microphone after unmute even when the previous gate was closed", async () => {
    const { driver, track, participant } = fixture(true);
    await driver.setMicrophoneEnabled(true, undefined, defaultMicrophoneProcessing);
    await driver.setMicrophoneGate(false);
    await driver.setMicrophoneEnabled(false);
    const replacement = {
      ...track,
      pauseUpstream: vi.fn(async () => undefined),
      resumeUpstream: vi.fn(async () => undefined),
    };
    replacement.mediaStreamTrack = replacement as unknown as MediaStreamTrack;
    participant.getTrackPublication = () => ({ track: replacement });
    await driver.setMicrophoneEnabled(true, undefined, defaultMicrophoneProcessing);
    await driver.setMicrophoneGate(false);
    expect(replacement.pauseUpstream).toHaveBeenCalledOnce();
    expect(replacement.resumeUpstream).not.toHaveBeenCalled();
  });

  it("restarts capture only when a shared microphone cannot verify both DSP settings", async () => {
    const { driver, track } = fixture(true);
    const originalSettings = { noiseSuppression: true, echoCancellation: false };
    const stopped = vi.fn();
    const replacement = {
      getSettings: () => ({ ...originalSettings }),
      stop: stopped,
    };
    const capture = vi.fn(async () => ({
      getAudioTracks: () => [replacement],
      getTracks: () => [replacement],
    }));
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: {
        getSupportedConstraints: () => ({
          noiseSuppression: true,
          echoCancellation: true,
          autoGainControl: true,
        }),
        getUserMedia: capture,
      },
    });
    track.getSettings = () => ({ ...originalSettings });
    track.getConstraints = () => ({ noiseSuppression: true, echoCancellation: false });
    track.applyConstraints.mockImplementation(async () => originalSettings);
    const mute = vi.fn(async () => undefined);
    const unmute = vi.fn(async () => undefined);
    const restartTrack = vi.fn(async (constraints: MediaTrackConstraints) => {
      originalSettings.noiseSuppression = constraints.noiseSuppression === true;
      originalSettings.echoCancellation = constraints.echoCancellation === true;
    });
    Object.assign(track, { isMuted: false, mute, unmute, restartTrack });
    await driver.setMicrophoneGate(false);
    const result = await driver.applyMicrophoneProcessing({
      ...defaultMicrophoneProcessing,
      noiseSuppression: false,
      echoCancellation: false,
    });
    expect(result).toEqual({
      support: { noiseSuppression: true, echoCancellation: true },
      applied: { noiseSuppression: true, echoCancellation: true },
    });
    expect(restartTrack).toHaveBeenCalledWith({
      noiseSuppression: false,
      echoCancellation: false,
      autoGainControl: false,
    });
    expect(stopped).toHaveBeenCalledOnce();
    expect(mute).toHaveBeenCalledOnce();
    expect(unmute).toHaveBeenCalledOnce();
    expect(track.resumeUpstream).not.toHaveBeenCalled();
    await driver.applyMicrophoneProcessing({
      ...defaultMicrophoneProcessing,
      noiseSuppression: false,
      echoCancellation: true,
    });
    expect(restartTrack).toHaveBeenCalledTimes(1);
  });

  it("does not claim DSP support when track capabilities or browser constraints are missing", async () => {
    const { driver, track, participant } = fixture(false);
    await driver.setMicrophoneEnabled(true, undefined, defaultMicrophoneProcessing);
    expect(participant.setMicrophoneEnabled).toHaveBeenCalledWith(true, {});
    expect(await driver.applyMicrophoneProcessing(defaultMicrophoneProcessing)).toEqual({
      support: { noiseSuppression: false, echoCancellation: false },
      applied: { noiseSuppression: false, echoCancellation: false },
    });
    expect(track.applyConstraints).not.toHaveBeenCalled();
  });

  it("reports a missing track and independently detects partially supported DSP", async () => {
    const { driver, track, participant } = fixture(true);
    participant.getTrackPublication = () => undefined as never;
    expect(await driver.applyMicrophoneProcessing(defaultMicrophoneProcessing)).toEqual({
      support: { noiseSuppression: false, echoCancellation: false },
      applied: { noiseSuppression: false, echoCancellation: false },
    });
    participant.getTrackPublication = () => ({ track });
    Object.assign(track, {
      getCapabilities: () => ({
        noiseSuppression: [true, false],
        echoCancellation: [true],
      }),
    });
    expect(
      await driver.applyMicrophoneProcessing({
        ...defaultMicrophoneProcessing,
        noiseSuppression: false,
      }),
    ).toEqual({
      support: { noiseSuppression: true, echoCancellation: false },
      applied: { noiseSuppression: true, echoCancellation: false },
    });
  });
});
