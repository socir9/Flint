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
      getTrackPublication: () => ({ track, audioTrack: track }),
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
        RoomEvent: new Proxy({}, { get: (_, key) => String(key).toLowerCase() }),
        Track: { Source: { Microphone: "microphone" } },
        TrackEvent: { Unmuted: "unmuted" },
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
    return { driver, track, participant, room };
  }

  it("fences the full reconnect republish and restores a live capture behind the gate", async () => {
    const { driver, track, participant, room } = fixture(true);
    const listeners = new Map<string, () => void>();
    let paused = false;
    const capture = Object.assign(track, {
      enabled: true,
      isMuted: false,
      stopOnMute: true,
      sender: { replaceTrack: vi.fn(async () => undefined) },
      pauseUpstream: vi.fn(async () => {
        paused = true;
      }),
      unmute: vi.fn(async () => {
        throw new Error("SDK unmute may reacquire while a device change is pending");
      }),
      emit: vi.fn((event: string) => {
        expect(event).toBe("unmuted");
        expect(paused).toBe(true);
      }),
    });
    Object.assign(room, {
      on: (event: string, listener: () => void) => listeners.set(event, listener),
      off: (event: string) => listeners.delete(event),
    });
    Object.assign(participant, { isMicrophoneEnabled: true });
    const observed: string[] = [];
    const unsubscribe = driver.subscribe((event) => observed.push(event));

    listeners.get("reconnecting")?.();
    expect(observed).toContain("reconnecting");
    expect(capture.enabled).toBe(false);
    expect(capture.isMuted).toBe(true);
    const replacement = { enabled: !capture.isMuted, readyState: "live" };
    expect(replacement.enabled).toBe(false);
    capture.mediaStreamTrack = replacement as MediaStreamTrack;
    listeners.get("reconnected")?.();
    await vi.waitFor(() => expect(observed).toContain("reconnected"));
    expect(capture.pauseUpstream).toHaveBeenCalledOnce();
    expect(capture.unmute).not.toHaveBeenCalled();
    expect(capture.emit).toHaveBeenCalledWith("unmuted", capture);
    expect(capture.isMuted).toBe(false);
    expect(replacement.enabled).toBe(true);
    expect(capture.stopOnMute).toBe(true);
    unsubscribe();
  });

  it("leaves an ended reconnect capture muted and refuses to reopen its sender", async () => {
    const { driver, track, room } = fixture(true);
    const listeners = new Map<string, () => void>();
    Object.assign(room, {
      on: (event: string, listener: () => void) => listeners.set(event, listener),
      off: (event: string) => listeners.delete(event),
    });
    const capture = Object.assign(track, {
      enabled: true,
      isMuted: false,
      unmute: vi.fn(async () => undefined),
    });
    const observed: string[] = [];
    const unsubscribe = driver.subscribe((event) => observed.push(event));
    listeners.get("reconnecting")?.();
    capture.mediaStreamTrack = { enabled: false, readyState: "ended" } as MediaStreamTrack;
    listeners.get("reconnected")?.();
    await vi.waitFor(() => expect(observed).toContain("reconnected"));
    expect(capture.unmute).not.toHaveBeenCalled();
    expect(capture.isMuted).toBe(true);
    await expect(driver.setMicrophoneGate(true)).rejects.toThrow("Ended microphone capture");
    expect(capture.resumeUpstream).not.toHaveBeenCalled();
    unsubscribe();
  });

  it("detaches a new sender when LiveKit retains the previous paused flag", async () => {
    const { driver, track, room } = fixture(true);
    const listeners = new Map<string, () => void>();
    Object.assign(room, {
      on: (event: string, listener: () => void) => listeners.set(event, listener),
      off: (event: string) => listeners.delete(event),
    });
    const sender = {
      replaceTrack: vi.fn(async (replacement: MediaStreamTrack | null) => {
        expect(replacement).toBeNull();
      }),
    };
    const capture = Object.assign(track, {
      enabled: true,
      isMuted: false,
      sender,
      pauseUpstream: vi.fn(async () => undefined),
      emit: vi.fn(() => {
        expect(sender.replaceTrack).toHaveBeenCalledWith(null);
      }),
    });
    const observed: string[] = [];
    const unsubscribe = driver.subscribe((event) => observed.push(event));
    listeners.get("reconnecting")?.();
    capture.mediaStreamTrack = { enabled: false, readyState: "live" } as MediaStreamTrack;
    listeners.get("reconnected")?.();
    await vi.waitFor(() => expect(observed).toContain("reconnected"));
    expect(sender.replaceTrack).toHaveBeenCalledWith(null);
    expect(capture.isMuted).toBe(false);
    unsubscribe();
  });

  it("collects synthetic local and remote RTCStats only while the room is connected", async () => {
    const { driver, participant, room } = fixture(true);
    const localReport = new Map<string, unknown>([
      ["codec", { id: "codec", type: "codec", mimeType: "video/VP9" }],
      [
        "outbound",
        {
          id: "outbound",
          type: "outbound-rtp",
          kind: "video",
          codecId: "codec",
          bytesSent: 1000,
          timestamp: 1000,
          frameWidth: 1920,
          frameHeight: 1080,
          framesPerSecond: 30,
        },
      ],
      ["transport", { id: "transport", type: "transport", selectedCandidatePairId: "pair" }],
      [
        "pair",
        {
          id: "pair",
          type: "candidate-pair",
          currentRoundTripTime: 0.045,
          localCandidateId: "local-candidate",
          remoteCandidateId: "remote-candidate",
        },
      ],
      [
        "local-candidate",
        { id: "local-candidate", type: "local-candidate", candidateType: "host", protocol: "udp" },
      ],
      [
        "remote-candidate",
        {
          id: "remote-candidate",
          type: "remote-candidate",
          candidateType: "srflx",
          protocol: "udp",
        },
      ],
    ]);
    const remoteReport = new Map<string, unknown>([
      ["inbound", { id: "inbound", type: "inbound-rtp", kind: "audio", jitter: 0.003 }],
    ]);
    const localVideo = {
      source: "camera",
      track: { getRTCStatsReport: vi.fn(async () => localReport) },
    };
    const localAudio = {
      source: "microphone",
      track: { getRTCStatsReport: vi.fn(async () => new Map<string, unknown>()) },
    };
    const remoteAudio = { track: { getRTCStatsReport: vi.fn(async () => remoteReport) } };
    Object.assign(participant, {
      trackPublications: new Map([
        ["video", localVideo],
        ["audio", localAudio],
      ]),
      videoTrackPublications: new Map([["video", localVideo]]),
    });
    Object.assign(room, {
      connect: vi.fn(async () => undefined),
      remoteParticipants: new Map([
        ["remote", { trackPublications: new Map([["audio", remoteAudio]]) }],
      ]),
    });

    expect((await driver.getDiagnostics()).network.rttMs).toBeNull();
    await driver.connect("wss://media.invalid", "synthetic-token");
    const diagnostics = await driver.getDiagnostics();
    expect(diagnostics.network).toMatchObject({
      rttMs: 45,
      transport: { protocol: "udp", route: "direct" },
    });
    expect(diagnostics.video.sending).toMatchObject({
      codec: "video/VP9",
      width: 1920,
      height: 1080,
      fps: 30,
    });
    expect(diagnostics.audio.receiving.jitterMs).toBe(3);
    expect(remoteAudio.track.getRTCStatsReport).toHaveBeenCalledOnce();

    await driver.disconnect();
    await driver.getDiagnostics();
    expect(remoteAudio.track.getRTCStatsReport).toHaveBeenCalledOnce();
  });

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
    participant.getTrackPublication = () => ({ track: mutedTrack, audioTrack: mutedTrack });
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

  it("keeps the microphone silent during input replacement and gates the new track", async () => {
    const { driver, track, room, participant } = fixture(true);
    let releaseCapture: (() => void) | undefined;
    const capturing = new Promise<void>((resolve) => {
      releaseCapture = resolve;
    });
    let transmitting = false;
    const replacement = {
      enabled: true,
      getSettings: () => ({ deviceId: "mic-b" }),
      getConstraints: () => ({ deviceId: "mic-b" }),
      stop: vi.fn(),
    };
    Object.assign(participant, { activeDeviceMap: new Map<string, string>() });
    Object.assign(room, { options: { audioCaptureDefaults: {} } });
    const mutedTrack = Object.assign(track, {
      isMuted: false,
      stopOnMute: true,
      mute: vi.fn(async () => {
        expect(mutedTrack.stopOnMute).toBe(false);
        mutedTrack.isMuted = true;
        transmitting = false;
      }),
      unmute: vi.fn(async () => {
        expect(mutedTrack.stopOnMute).toBe(false);
        expect(transmitting).toBe(false);
        mutedTrack.isMuted = false;
      }),
      replaceTrack: vi.fn(async (next: typeof replacement) => {
        expect(next.enabled).toBe(false);
        mutedTrack.mediaStreamTrack = next as unknown as MediaStreamTrack;
        transmitting = next.enabled;
      }),
      pauseUpstream: vi.fn(async () => {
        transmitting = false;
      }),
    });
    const capture = vi.fn(async () => {
      await capturing;
      return { getAudioTracks: () => [replacement], getTracks: () => [replacement] };
    });
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: {
        getSupportedConstraints: () => ({ noiseSuppression: true, echoCancellation: true }),
        getUserMedia: capture,
      },
    });
    const switching = driver.switchDevice("audioinput", "mic-b");
    try {
      await vi.waitFor(() => expect(capture).toHaveBeenCalledOnce());
      expect(transmitting).toBe(false);
      releaseCapture?.();
      await expect(switching).resolves.toBe(true);
      expect(mutedTrack.replaceTrack).toHaveBeenCalledOnce();
      expect(room.switchActiveDevice).not.toHaveBeenCalled();
      expect(track.mediaStreamTrack).toBe(replacement);
      expect(mutedTrack.stopOnMute).toBe(true);
      expect(transmitting).toBe(false);
    } finally {
      releaseCapture?.();
    }
  });

  it("restores the prior capture only behind a closed gate if replacement capture fails", async () => {
    const { driver, track } = fixture(true);
    const original = Object.assign(track, {
      isMuted: false,
      stopOnMute: true,
      mute: vi.fn(async () => {
        original.isMuted = true;
      }),
      unmute: vi.fn(async () => {
        expect(original.pauseUpstream).toHaveBeenCalledOnce();
        original.isMuted = false;
      }),
    });
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: {
        getUserMedia: vi.fn(async () => {
          throw new Error("capture unavailable");
        }),
      },
    });
    await expect(driver.switchDevice("audioinput", "mic-b")).rejects.toThrow("capture unavailable");
    expect(original.isMuted).toBe(false);
    expect(original.stopOnMute).toBe(true);
    expect(original.resumeUpstream).not.toHaveBeenCalled();
  });

  it("leaves the old microphone muted when its upstream cannot be paused", async () => {
    const { driver, track } = fixture(true);
    const oldTrack = Object.assign(track, {
      isMuted: false,
      stopOnMute: true,
      mute: vi.fn(async () => {
        oldTrack.isMuted = true;
      }),
      unmute: vi.fn(async () => {
        oldTrack.isMuted = false;
      }),
      pauseUpstream: vi.fn(async () => {
        throw new Error("sender unavailable");
      }),
    });
    await expect(driver.switchDevice("audioinput", "mic-b")).rejects.toThrow("sender unavailable");
    expect(oldTrack.isMuted).toBe(true);
    expect(oldTrack.unmute).not.toHaveBeenCalled();
    expect(oldTrack.stopOnMute).toBe(true);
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
    participant.getTrackPublication = () => ({ track: replacement, audioTrack: replacement });
    await driver.setMicrophoneEnabled(true, undefined, defaultMicrophoneProcessing);
    await driver.setMicrophoneGate(false);
    expect(replacement.pauseUpstream).toHaveBeenCalledOnce();
    expect(replacement.resumeUpstream).not.toHaveBeenCalled();
  });

  it("disables a fresh DSP capture before replacing the published sender", async () => {
    const { driver, track } = fixture(true);
    let attachedEnabled: boolean | undefined;
    const replacement = {
      enabled: true,
      getSettings: () => ({ noiseSuppression: false, echoCancellation: false }),
      getConstraints: () => ({ noiseSuppression: false, echoCancellation: false }),
      stop: vi.fn(),
    };
    const current = Object.assign(track, {
      isMuted: false,
      stopOnMute: true,
      mute: vi.fn(async () => {
        current.isMuted = true;
      }),
      unmute: vi.fn(async () => {
        expect(current.stopOnMute).toBe(false);
        current.isMuted = false;
      }),
      replaceTrack: vi.fn(async (next: typeof replacement) => {
        attachedEnabled = next.enabled;
        current.mediaStreamTrack = next as unknown as MediaStreamTrack;
      }),
    });
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: {
        getSupportedConstraints: () => ({ noiseSuppression: true, echoCancellation: true }),
        getUserMedia: vi.fn(async () => ({
          getAudioTracks: () => [replacement],
          getTracks: () => [replacement],
        })),
      },
    });
    track.applyConstraints.mockImplementation(async () => ({
      noiseSuppression: true,
      echoCancellation: true,
    }));
    const result = await driver.applyMicrophoneProcessing({
      ...defaultMicrophoneProcessing,
      noiseSuppression: false,
      echoCancellation: false,
    });
    expect(result.applied).toEqual({ noiseSuppression: true, echoCancellation: true });
    expect(current.replaceTrack).toHaveBeenCalledOnce();
    expect(attachedEnabled).toBe(false);
    expect(current.stopOnMute).toBe(true);
  });

  it("retries DSP capture without attaching enabled audio or restarting the sender", async () => {
    const { driver, track } = fixture(true);
    const originalSettings = { noiseSuppression: true, echoCancellation: false };
    const stopped = vi.fn();
    const replacement = {
      enabled: true,
      getSettings: () => ({ ...originalSettings }),
      getConstraints: () => ({}),
      stop: stopped,
    };
    const retry = {
      enabled: true,
      getSettings: () =>
        stopped.mock.calls.length
          ? { noiseSuppression: false, echoCancellation: false }
          : { ...originalSettings },
      getConstraints: () => ({}),
      stop: vi.fn(),
    };
    const capture = vi.fn(async () => ({
      getAudioTracks: () => [capture.mock.calls.length === 1 ? replacement : retry],
      getTracks: () => [capture.mock.calls.length === 1 ? replacement : retry],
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
    const restartTrack = vi.fn(async () => undefined);
    const replaceTrack = vi.fn(async (next: typeof replacement | typeof retry) => {
      expect(next.enabled).toBe(false);
      track.mediaStreamTrack = next as unknown as MediaStreamTrack;
    });
    Object.assign(track, {
      isMuted: false,
      stopOnMute: true,
      mute,
      unmute,
      restartTrack,
      replaceTrack,
    });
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
    expect(capture).toHaveBeenCalledTimes(2);
    expect(replaceTrack).toHaveBeenCalledTimes(2);
    expect(stopped).toHaveBeenCalledOnce();
    expect(mute).toHaveBeenCalledOnce();
    expect(unmute).toHaveBeenCalledOnce();
    expect(track.resumeUpstream).not.toHaveBeenCalled();
    await driver.applyMicrophoneProcessing({
      ...defaultMicrophoneProcessing,
      noiseSuppression: false,
      echoCancellation: true,
    });
    expect(restartTrack).not.toHaveBeenCalled();
  });

  it("restores previous DSP capture behind the gate when the retry fails", async () => {
    const { driver, track } = fixture(true);
    const previous = { noiseSuppression: true, echoCancellation: true };
    const provisional = {
      enabled: true,
      getSettings: () => previous,
      getConstraints: () => ({}),
      stop: vi.fn(),
    };
    const restored = { ...provisional, stop: vi.fn() };
    const attached: boolean[] = [];
    const localTrack = Object.assign(track, {
      isMuted: false,
      stopOnMute: true,
      mute: vi.fn(async () => {
        localTrack.isMuted = true;
      }),
      unmute: vi.fn(async () => {
        localTrack.isMuted = false;
      }),
      replaceTrack: vi.fn(async (next: typeof provisional) => {
        attached.push(next.enabled);
        localTrack.mediaStreamTrack = next as unknown as MediaStreamTrack;
      }),
    });
    const capture = vi.fn(async () => {
      if (capture.mock.calls.length === 2) throw new Error("retry unavailable");
      const next = capture.mock.calls.length === 1 ? provisional : restored;
      return { getAudioTracks: () => [next], getTracks: () => [next] };
    });
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: {
        getSupportedConstraints: () => ({ noiseSuppression: true, echoCancellation: true }),
        getUserMedia: capture,
      },
    });
    localTrack.applyConstraints.mockImplementation(async () => previous);
    await driver.setMicrophoneGate(false);
    const result = await driver.applyMicrophoneProcessing({
      ...defaultMicrophoneProcessing,
      noiseSuppression: false,
      echoCancellation: false,
    });
    expect(result.applied).toEqual({ noiseSuppression: false, echoCancellation: false });
    expect(capture).toHaveBeenCalledTimes(3);
    expect(attached).toEqual([false, false]);
    expect(localTrack.isMuted).toBe(false);
    expect(localTrack.stopOnMute).toBe(true);
    expect(localTrack.resumeUpstream).not.toHaveBeenCalled();
  });

  it("unpublishes an ended microphone when DSP recovery cannot recapture", async () => {
    const { driver, track, participant } = fixture(true);
    const candidate = {
      enabled: true,
      readyState: "live",
      getSettings: () => ({ noiseSuppression: true, echoCancellation: true }),
      getConstraints: () => ({}),
      stop: vi.fn(() => {
        candidate.readyState = "ended";
      }),
    };
    const localTrack = Object.assign(track, {
      isMuted: false,
      stopOnMute: true,
      mute: vi.fn(async () => {
        localTrack.isMuted = true;
      }),
      replaceTrack: vi.fn(async (next: typeof candidate) => {
        expect(next.enabled).toBe(false);
        localTrack.mediaStreamTrack = next as unknown as MediaStreamTrack;
      }),
    });
    const unpublishTrack = vi.fn(async () => undefined);
    Object.assign(participant, { unpublishTrack });
    const capture = vi.fn(async () => {
      if (capture.mock.calls.length !== 1) throw new Error("microphone unavailable");
      return { getAudioTracks: () => [candidate], getTracks: () => [candidate] };
    });
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: {
        getSupportedConstraints: () => ({ noiseSuppression: true, echoCancellation: true }),
        getUserMedia: capture,
      },
    });
    localTrack.applyConstraints.mockImplementation(async () => ({
      noiseSuppression: true,
      echoCancellation: true,
    }));
    await driver.setMicrophoneGate(false);
    await driver.applyMicrophoneProcessing({
      ...defaultMicrophoneProcessing,
      noiseSuppression: false,
      echoCancellation: false,
    });
    expect(localTrack.isMuted).toBe(true);
    expect(unpublishTrack).toHaveBeenCalledWith(localTrack);
    expect(localTrack.resumeUpstream).not.toHaveBeenCalled();
  });

  it("refuses to unmute an ended publication that cannot be removed", async () => {
    const { driver, track, participant } = fixture(true);
    const ended = Object.assign(track, { readyState: "ended" });
    ended.mediaStreamTrack = ended as unknown as MediaStreamTrack;
    const unpublishTrack = vi.fn(async () => undefined);
    Object.assign(participant, { unpublishTrack });
    await expect(driver.setMicrophoneEnabled(true)).rejects.toThrow(
      "Ended microphone publication could not be removed",
    );
    expect(unpublishTrack).toHaveBeenCalledWith(ended);
    expect(participant.setMicrophoneEnabled).not.toHaveBeenCalled();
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
    participant.getTrackPublication = () => ({ track, audioTrack: track });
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
