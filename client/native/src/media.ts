import { spawn, type ChildProcessWithoutNullStreams } from "node:child_process";
import { once } from "node:events";
import type {
  MediaRoomDriver,
  MediaDriverEvent,
  MediaDriverParticipant,
  MediaPlaybackTarget,
} from "../../src/renderer/services/livekit/driver";
import type * as Rtc from "@livekit/rtc-node";

/** Native capture is injected so tests never open the host microphone. */
export interface PcmCapture {
  frames: AsyncIterable<Int16Array>;
  stop(): void;
}
export type CaptureMicrophone = (device?: string) => Promise<PcmCapture>;

export async function capturePipeWire(device = "default"): Promise<PcmCapture> {
  if (process.platform !== "linux")
    throw new Error("Native microphone capture is not yet available on this platform.");
  const child = spawn(
    "pw-cat",
    [
      "--record",
      "--raw",
      "--rate",
      "48000",
      "--channels",
      "1",
      "--format",
      "s16",
      ...(device === "default" ? [] : ["--target", device]),
      "-",
    ],
    { stdio: ["pipe", "pipe", "pipe"] },
  );
  await once(child, "spawn");
  let reason = "";
  child.stderr.on("data", (value) => {
    reason = (reason + value.toString()).slice(-2048);
  });
  let stopped = false;
  return {
    stop: () => {
      stopped = true;
      child.kill();
    },
    frames: (async function* () {
      let pending = Buffer.alloc(0);
      for await (const chunk of child.stdout) {
        pending = Buffer.concat([pending, chunk as Buffer]);
        while (pending.length >= 960) {
          const samples = new Int16Array(480);
          for (let index = 0; index < samples.length; index++)
            samples[index] = pending.readInt16LE(index * 2);
          pending = pending.subarray(960);
          yield samples;
        }
      }
      if (!stopped) throw new Error(reason || "Microphone capture stopped unexpectedly.");
    })(),
  };
}

export class NativeLiveKitDriver implements MediaRoomDriver {
  private room: Rtc.Room;
  private listeners = new Set<(event: MediaDriverEvent) => void>();
  private capture: PcmCapture | undefined;
  private source: Rtc.AudioSource | undefined;
  private microphone: Rtc.LocalAudioTrack | undefined;
  private publication: Rtc.LocalTrackPublication | undefined;
  private pump: Promise<void> | undefined;
  private gate = true;
  private level: ((value: number | null) => void) | undefined;
  private sinks = new Set<() => void>();
  private speaking = new Set<string>();
  private inputId: string | undefined;
  private closed = false;
  private microphoneOperation: Promise<boolean> | undefined;

  constructor(
    private readonly rtc: typeof Rtc,
    private readonly captureMicrophone: CaptureMicrophone = capturePipeWire,
  ) {
    this.room = new rtc.Room();
    for (const event of [
      rtc.RoomEvent.ParticipantConnected,
      rtc.RoomEvent.ParticipantDisconnected,
      rtc.RoomEvent.TrackPublished,
      rtc.RoomEvent.TrackUnpublished,
      rtc.RoomEvent.TrackMuted,
      rtc.RoomEvent.TrackUnmuted,
    ])
      this.room.on(event, () => this.emit("participants-changed"));
    this.room.on(rtc.RoomEvent.TrackSubscribed, () => this.emit("tracks-changed"));
    this.room.on(rtc.RoomEvent.TrackUnsubscribed, () => this.emit("tracks-changed"));
    this.room.on(rtc.RoomEvent.Reconnecting, () => this.emit("reconnecting"));
    this.room.on(rtc.RoomEvent.Reconnected, () => this.emit("reconnected"));
    this.room.on(rtc.RoomEvent.Disconnected, () => this.emit("disconnected"));
    this.room.on(rtc.RoomEvent.ActiveSpeakersChanged, (participants) => {
      this.speaking = new Set(participants.map((participant) => participant.identity));
      this.emit("participants-changed");
    });
  }
  private emit(event: MediaDriverEvent): void {
    this.listeners.forEach((listener) => listener(event));
  }
  subscribe(listener: (event: MediaDriverEvent) => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }
  async connect(url: string, token: string): Promise<void> {
    await this.room.connect(url, token);
  }
  async disconnect(): Promise<void> {
    this.closed = true;
    await this.microphoneOperation?.catch(() => undefined);
    await this.stopMicrophone();
    this.sinks.forEach((stop) => stop());
    this.sinks.clear();
    await this.room.disconnect();
    this.listeners.clear();
  }
  getParticipants(): MediaDriverParticipant[] {
    const participants = [
      ...this.room.remoteParticipants.values(),
      ...(this.room.localParticipant ? [this.room.localParticipant] : []),
    ];
    return participants.map((participant) => {
      const has = (source: Rtc.TrackSource) =>
        [...participant.trackPublications.values()].some(
          (publication) =>
            publication.source === source && Boolean(publication.track) && !publication.muted,
        );
      return {
        id: participant.sid ?? participant.identity,
        identity: participant.identity,
        name: participant.name ?? participant.identity,
        metadata: participant.metadata,
        isLocal: participant === this.room.localParticipant,
        isSpeaking: this.speaking.has(participant.identity),
        microphoneEnabled: has(this.rtc.TrackSource.SOURCE_MICROPHONE),
        cameraEnabled: has(this.rtc.TrackSource.SOURCE_CAMERA),
        screenShareEnabled: has(this.rtc.TrackSource.SOURCE_SCREENSHARE),
        connectionQuality: "unknown",
      };
    });
  }
  async setMicrophoneEnabled(enabled: boolean, device?: string): Promise<boolean> {
    if (this.microphoneOperation) await this.microphoneOperation;
    const operation = this.changeMicrophone(enabled, device);
    this.microphoneOperation = operation;
    try {
      return await operation;
    } finally {
      if (this.microphoneOperation === operation) this.microphoneOperation = undefined;
    }
  }
  private async changeMicrophone(enabled: boolean, device?: string): Promise<boolean> {
    if (!enabled) {
      await this.stopMicrophone();
      return false;
    }
    if (this.closed) return false;
    if (this.microphone && this.inputId === device) return true;
    await this.stopMicrophone();
    const capture = await this.captureMicrophone(device);
    const iterator = capture.frames[Symbol.asyncIterator]();
    let timer: ReturnType<typeof setTimeout> | undefined;
    try {
      // Do not claim a running microphone merely because a helper spawned.
      const first = await Promise.race([
        iterator.next(),
        new Promise<never>((_, reject) => {
          timer = setTimeout(() => reject(new Error("No microphone frames received.")), 5000);
        }),
      ]);
      if (first.done || this.closed) throw new Error("Microphone capture unavailable.");
      const source = new this.rtc.AudioSource(48000, 1, 100);
      const track = this.rtc.LocalAudioTrack.createAudioTrack("microphone", source);
      this.capture = capture;
      this.source = source;
      this.microphone = track;
      this.inputId = device;
      const local = this.room.localParticipant;
      if (!local) throw new Error("Media room is not connected.");
      this.publication = await local.publishTrack(
        track,
        new this.rtc.TrackPublishOptions({ source: this.rtc.TrackSource.SOURCE_MICROPHONE }),
      );
      this.pump = (async () => {
        let frame: IteratorResult<Int16Array> = first;
        while (!frame.done && this.capture === capture) {
          const samples = frame.value;
          let sum = 0;
          for (const sample of samples) sum += (sample / 32768) ** 2;
          this.level?.(Math.sqrt(sum / samples.length));
          await source.captureFrame(
            new this.rtc.AudioFrame(
              this.gate ? samples : new Int16Array(samples.length),
              48000,
              1,
              samples.length,
            ),
          );
          frame = await iterator.next();
        }
      })().catch(() => {
        if (this.capture === capture) {
          capture.stop();
          this.emit("disconnected");
        }
      });
      this.emit("participants-changed");
      return true;
    } catch (error) {
      capture.stop();
      await this.stopMicrophone();
      throw error;
    } finally {
      if (timer) clearTimeout(timer);
    }
  }
  private async stopMicrophone(): Promise<void> {
    const capture = this.capture;
    this.capture = undefined;
    capture?.stop();
    await this.pump;
    this.pump = undefined;
    if (this.publication?.sid)
      await this.room.localParticipant?.unpublishTrack(this.publication.sid);
    this.publication = undefined;
    await this.microphone?.close();
    this.microphone = undefined;
    await this.source?.close();
    this.source = undefined;
    this.emit("participants-changed");
  }
  monitorMicrophone(listener: (level: number | null) => void): () => void {
    this.level = listener;
    return () => {
      this.level = undefined;
    };
  }
  async setMicrophoneGate(active: boolean): Promise<void> {
    this.gate = active;
  }
  async setCameraEnabled(enabled: boolean): Promise<boolean> {
    if (enabled) throw new Error("Native camera capture is not implemented yet.");
    return false;
  }
  async switchDevice(kind: MediaDeviceKind, deviceId: string): Promise<boolean> {
    if (kind === "audioinput") {
      if (this.microphone) return this.setMicrophoneEnabled(true, deviceId);
      this.inputId = deviceId;
      return true;
    }
    return deviceId === "default";
  }
  async setScreenShareEnabled(
    enabled: boolean,
  ): Promise<{ videoActive: boolean; audioActive: boolean }> {
    if (enabled)
      throw new Error("Native screen capture and portal selection are not implemented yet.");
    return { videoActive: false, audioActive: false };
  }
  attachTrack(
    participantId: string,
    source: "microphone" | "camera" | "screen-share",
    element: MediaPlaybackTarget,
  ): () => void {
    if (!("kind" in element) || element.kind !== "native")
      throw new Error("Native media requires a native frame target.");
    const participant = [...this.room.remoteParticipants.values()].find(
      (item) => item.sid === participantId || item.identity === participantId,
    );
    const wanted =
      source === "microphone"
        ? this.rtc.TrackSource.SOURCE_MICROPHONE
        : source === "camera"
          ? this.rtc.TrackSource.SOURCE_CAMERA
          : this.rtc.TrackSource.SOURCE_SCREENSHARE;
    const track = [...(participant?.trackPublications.values() ?? [])].find(
      (publication) => publication.source === wanted,
    )?.track;
    if (!track) return () => undefined;
    const reader =
      source === "microphone"
        ? new this.rtc.AudioStream(track, 48000, 1).getReader()
        : new this.rtc.VideoStream(track).getReader();
    let stopped = false;
    const stop = () => {
      stopped = true;
      void reader.cancel().catch(() => undefined);
      this.sinks.delete(stop);
    };
    this.sinks.add(stop);
    void (async () => {
      while (!stopped) {
        const { value, done } = await reader.read();
        if (done) break;
        if ("frame" in value) {
          const rgba = value.frame.convert(this.rtc.VideoBufferType.RGBA);
          element.videoFrame?.(rgba.data, rgba.width, rgba.height);
        } else if (!element.muted)
          await element.audioFrame?.(value.data, value.sampleRate, value.channels);
      }
    })()
      .catch(stop)
      .finally(stop);
    return stop;
  }
}

export class PipeWirePlayback {
  private child: ChildProcessWithoutNullStreams | undefined;
  private failure: Error | undefined;
  async write(samples: Int16Array): Promise<void> {
    if (this.failure) throw this.failure;
    if (!this.child) {
      if (process.platform !== "linux")
        throw new Error("Native audio playback is not available on this platform.");
      this.child = spawn(
        "pw-cat",
        ["--playback", "--raw", "--rate", "48000", "--channels", "1", "--format", "s16", "-"],
        { stdio: ["pipe", "pipe", "pipe"] },
      );
      this.child.stderr.resume();
      this.child.stdout.resume();
      this.child.stdin.on("error", (error) => {
        this.failure = error;
      });
      this.child.on("error", (error) => {
        this.failure = error;
      });
      await once(this.child, "spawn");
    }
    const bytes = Buffer.alloc(samples.length * 2);
    for (let i = 0; i < samples.length; i++) bytes.writeInt16LE(samples[i]!, i * 2);
    if (!this.child.stdin.write(bytes)) await once(this.child.stdin, "drain");
  }
  stop(): void {
    this.child?.kill();
    this.child = undefined;
  }
}
