import type { OrbitChatPlatformApi, GpuDiagnostics } from "../../../shared/ipc";
import {
  readVideoCapabilities,
  selectVideoCodec,
  readNegotiatedVideo,
  type MediaDiagnostics,
  type CodecSelection,
} from "./media-capabilities";
import type {
  ConnectionQuality,
  Participant,
  Room,
  RoomEvent,
  RoomOptions,
  Track,
} from "livekit-client";

import type {
  MediaDriverEvent,
  MediaDriverParticipant,
  MediaRoomDriver,
  ScreenCaptureOptions,
  ScreenCaptureResult,
} from "./driver";

interface LiveKitModule {
  Room: new (options?: RoomOptions) => Room;
  supportsAV1: () => boolean;
  supportsVP9: () => boolean;
  RoomEvent: typeof RoomEvent;
  Track: typeof Track;
}

function connectionQuality(
  quality: ConnectionQuality,
): MediaDriverParticipant["connectionQuality"] {
  const normalized = String(quality);
  if (normalized === "lost" || normalized === "poor") return "poor";
  if (normalized === "excellent" || normalized === "good") return normalized;
  return "unknown";
}

class BrowserLiveKitRoomDriver implements MediaRoomDriver {
  private readonly room: Room;
  private diagnosticRead: Promise<MediaDiagnostics> | null = null;

  public constructor(
    private readonly livekit: LiveKitModule,
    private readonly selection: CodecSelection,
    private readonly gpu: GpuDiagnostics | null,
  ) {
    this.room = new livekit.Room({
      adaptiveStream: true,
      dynacast: true,
      publishDefaults: {
        ...(selection.preferred ? { videoCodec: selection.preferred } : {}),
        ...(selection.backup
          ? { backupCodec: { codec: selection.backup } }
          : selection.preferred
            ? { backupCodec: false }
            : {}),
      },
    });
  }

  public subscribe(listener: (event: MediaDriverEvent) => void): () => void {
    const bindings: Array<[RoomEvent, MediaDriverEvent]> = [
      [this.livekit.RoomEvent.ParticipantConnected, "participants-changed"],
      [this.livekit.RoomEvent.ParticipantDisconnected, "participants-changed"],
      [this.livekit.RoomEvent.ParticipantMetadataChanged, "participants-changed"],
      [this.livekit.RoomEvent.ParticipantNameChanged, "participants-changed"],
      [this.livekit.RoomEvent.ActiveSpeakersChanged, "participants-changed"],
      [this.livekit.RoomEvent.ConnectionQualityChanged, "participants-changed"],
      [this.livekit.RoomEvent.TrackPublished, "tracks-changed"],
      [this.livekit.RoomEvent.TrackUnpublished, "tracks-changed"],
      [this.livekit.RoomEvent.TrackSubscribed, "tracks-changed"],
      [this.livekit.RoomEvent.TrackUnsubscribed, "tracks-changed"],
      [this.livekit.RoomEvent.TrackMuted, "tracks-changed"],
      [this.livekit.RoomEvent.TrackUnmuted, "tracks-changed"],
      [this.livekit.RoomEvent.LocalTrackPublished, "tracks-changed"],
      [this.livekit.RoomEvent.LocalTrackUnpublished, "tracks-changed"],
      [this.livekit.RoomEvent.Reconnecting, "reconnecting"],
      [this.livekit.RoomEvent.Reconnected, "reconnected"],
      [this.livekit.RoomEvent.Disconnected, "disconnected"],
    ];
    const removers = bindings.map(([roomEvent, mediaEvent]) => {
      const handler = () => listener(mediaEvent);
      this.room.on(roomEvent, handler);
      return () => this.room.off(roomEvent, handler);
    });
    return () => removers.forEach((remove) => remove());
  }

  public getDiagnostics(): Promise<MediaDiagnostics> {
    if (this.diagnosticRead) return this.diagnosticRead;
    this.diagnosticRead = this.collectDiagnostics().finally(() => {
      this.diagnosticRead = null;
    });
    return this.diagnosticRead;
  }

  private async collectDiagnostics(): Promise<MediaDiagnostics> {
    const negotiated: MediaDiagnostics["negotiated"] = [];
    for (const publication of [...this.room.localParticipant.videoTrackPublications.values()].slice(
      0,
      2,
    )) {
      const report = await publication.track?.getRTCStatsReport();
      if (report) negotiated.push(...readNegotiatedVideo(report, String(publication.source)));
    }
    return { ...this.selection, gpu: this.gpu, negotiated, hardwareEncoding: "unknown" };
  }

  public async connect(url: string, token: string): Promise<void> {
    await this.room.connect(url, token, { autoSubscribe: true });
  }

  public async disconnect(): Promise<void> {
    await this.room.disconnect(true);
  }

  private participants(): Participant[] {
    return [this.room.localParticipant, ...this.room.remoteParticipants.values()];
  }

  public getParticipants(): MediaDriverParticipant[] {
    return this.participants().map((participant) => ({
      id: participant.sid || participant.identity,
      identity: participant.identity,
      ...(participant.name ? { name: participant.name } : {}),
      ...(participant.metadata ? { metadata: participant.metadata } : {}),
      isLocal: participant.isLocal,
      isSpeaking: participant.isSpeaking,
      // A remote publication can arrive before its subscribed track. Mount the
      // media element only once attachTrack can attach an actual track.
      microphoneEnabled:
        participant.isMicrophoneEnabled &&
        Boolean(participant.getTrackPublication(this.livekit.Track.Source.Microphone)?.track),
      cameraEnabled:
        participant.isCameraEnabled &&
        Boolean(participant.getTrackPublication(this.livekit.Track.Source.Camera)?.track),
      screenShareEnabled:
        participant.isScreenShareEnabled &&
        Boolean(participant.getTrackPublication(this.livekit.Track.Source.ScreenShare)?.track),
      connectionQuality: connectionQuality(participant.connectionQuality),
    }));
  }

  public async setMicrophoneEnabled(enabled: boolean, deviceId?: string): Promise<boolean> {
    await this.room.localParticipant.setMicrophoneEnabled(
      enabled,
      deviceId ? { deviceId } : undefined,
    );
    return this.room.localParticipant.isMicrophoneEnabled;
  }

  public async setCameraEnabled(enabled: boolean, deviceId?: string): Promise<boolean> {
    await this.room.localParticipant.setCameraEnabled(enabled, deviceId ? { deviceId } : undefined);
    return this.room.localParticipant.isCameraEnabled;
  }

  public switchDevice(kind: MediaDeviceKind, deviceId: string): Promise<boolean> {
    return this.room.switchActiveDevice(kind, deviceId, true);
  }

  public async setScreenShareEnabled(
    enabled: boolean,
    options: ScreenCaptureOptions,
  ): Promise<ScreenCaptureResult> {
    const resolution =
      options.quality === "detail"
        ? { width: 1920, height: 1080, frameRate: options.frameRate }
        : { width: 1280, height: 720, frameRate: options.frameRate };
    await this.room.localParticipant.setScreenShareEnabled(enabled, {
      audio: enabled && options.audio,
      video: true,
      resolution,
      contentHint: options.quality === "motion" ? "motion" : "detail",
      systemAudio: options.audio ? "include" : "exclude",
    });
    const participant = this.room.localParticipant;
    const audioPublication = participant.getTrackPublication(
      this.livekit.Track.Source.ScreenShareAudio,
    );
    return {
      videoActive: participant.isScreenShareEnabled,
      audioActive: Boolean(audioPublication && !audioPublication.isMuted),
    };
  }

  public attachTrack(
    participantId: string,
    source: "microphone" | "camera" | "screen-share",
    element: HTMLMediaElement,
  ): () => void {
    const participant = this.participants().find(
      (candidate) => candidate.sid === participantId || candidate.identity === participantId,
    );
    const liveKitSource =
      source === "microphone"
        ? this.livekit.Track.Source.Microphone
        : source === "camera"
          ? this.livekit.Track.Source.Camera
          : this.livekit.Track.Source.ScreenShare;
    const track = participant?.getTrackPublication(liveKitSource)?.track;
    if (!track) return () => undefined;
    track.attach(element);
    return () => track.detach(element);
  }
}

export async function loadBrowserLiveKitDriver(
  platform?: OrbitChatPlatformApi,
): Promise<MediaRoomDriver> {
  const livekit: LiveKitModule = await import("livekit-client");
  const gpu = (await platform?.getGpuDiagnostics?.().catch(() => null)) ?? null;
  const capabilities = readVideoCapabilities(gpu?.videoEncode);
  const compatible = capabilities.supported.filter(
    (codec) =>
      (codec !== "av1" || livekit.supportsAV1()) && (codec !== "vp9" || livekit.supportsVP9()),
  );
  const selection = selectVideoCodec(compatible, gpu?.videoEncode);
  return new BrowserLiveKitRoomDriver(livekit, selection, gpu);
}
