import type { OrbitChatPlatformApi, GpuDiagnostics } from "../../../shared/ipc";
import type { MicrophoneProcessingPreferences } from "../../domain/models";
import { microphoneSupport, type MicrophoneProcessingSupport } from "./microphone-processing";
import {
  emptyRtcConnectionDiagnostics,
  readVideoCapabilities,
  selectVideoCodec,
  readNegotiatedVideo,
  type MediaDiagnostics,
  type CodecSelection,
  type RtcStatsBaseline,
} from "./media-capabilities";
import { mapRtcStatsReports } from "./rtc-stats";
import type {
  ConnectionQuality,
  LocalAudioTrack,
  Participant,
  Room,
  RoomEvent,
  RoomOptions,
  Track,
  TrackEvent,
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
  TrackEvent: typeof TrackEvent;
}

function connectionQuality(
  quality: ConnectionQuality,
): MediaDriverParticipant["connectionQuality"] {
  const normalized = String(quality);
  if (normalized === "lost" || normalized === "poor") return "poor";
  if (normalized === "excellent" || normalized === "good") return normalized;
  return "unknown";
}

export class BrowserLiveKitRoomDriver implements MediaRoomDriver {
  private readonly room: Room;
  private diagnosticRead: Promise<MediaDiagnostics> | null = null;
  private diagnosticSamples = new Map<string, RtcStatsBaseline>();
  private connected = false;
  private stopMonitor: (() => void) | null = null;
  private monitorCallback: ((level: number | null) => void) | null = null;
  private monitoredTrack: MediaStreamTrack | null = null;
  private gateActive = true;
  private gatedTrack: MediaStreamTrack | null = null;
  private reconnectMutedTrack: LocalAudioTrack | null = null;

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
    let subscribed = true;
    const removers = bindings.map(([roomEvent, mediaEvent]) => {
      const handler = () => {
        if (mediaEvent === "reconnecting") {
          const track = this.room.localParticipant.getTrackPublication(
            this.livekit.Track.Source.Microphone,
          )?.audioTrack;
          if (track && !track.isMuted) {
            track.mediaStreamTrack.enabled = false;
            track.isMuted = true;
            this.reconnectMutedTrack = track;
            this.gateActive = false;
            this.gatedTrack = null;
          }
        }
        if (mediaEvent === "reconnected" && this.reconnectMutedTrack) {
          const track = this.reconnectMutedTrack;
          void this.restoreReconnectedMicrophone(track).finally(() => {
            if (subscribed) listener(mediaEvent);
          });
          return;
        }
        listener(mediaEvent);
      };
      this.room.on(roomEvent, handler);
      return () => this.room.off(roomEvent, handler);
    });
    return () => {
      subscribed = false;
      removers.forEach((remove) => remove());
    };
  }

  private async restoreReconnectedMicrophone(track: LocalAudioTrack): Promise<void> {
    try {
      this.gatedTrack = null;
      await this.setMicrophoneGate(false);
      if (!track.sender) return;
      await track.sender.replaceTrack(null);
      if (
        this.reconnectMutedTrack !== track ||
        this.room.localParticipant.getTrackPublication(this.livekit.Track.Source.Microphone)
          ?.audioTrack !== track ||
        track.mediaStreamTrack.readyState !== "live"
      )
        return;
      track.isMuted = false;
      track.mediaStreamTrack.enabled = true;
      track.emit(this.livekit.TrackEvent.Unmuted, track);
    } catch {
      track.mediaStreamTrack.enabled = false;
      track.isMuted = true;
    } finally {
      if (this.reconnectMutedTrack === track) this.reconnectMutedTrack = null;
    }
  }

  public getDiagnostics(): Promise<MediaDiagnostics> {
    if (!this.connected) return Promise.resolve(this.emptyDiagnostics());
    if (this.diagnosticRead) return this.diagnosticRead;
    this.diagnosticRead = this.collectDiagnostics().finally(() => {
      this.diagnosticRead = null;
    });
    return this.diagnosticRead;
  }

  private emptyDiagnostics(): MediaDiagnostics {
    return {
      ...this.selection,
      ...emptyRtcConnectionDiagnostics(),
      gpu: this.gpu,
      negotiated: [],
      hardwareEncoding: "unknown",
    };
  }

  private async collectDiagnostics(): Promise<MediaDiagnostics> {
    const negotiated: MediaDiagnostics["negotiated"] = [];
    const localVideoPublications = [
      ...this.room.localParticipant.videoTrackPublications.values(),
    ].slice(0, 2);
    const localVideoSources = new Set(
      localVideoPublications.map((publication) => String(publication.source)),
    );
    const publications = [
      ...this.room.localParticipant.trackPublications.values(),
      ...[...this.room.remoteParticipants.values()].flatMap((participant) => [
        ...participant.trackPublications.values(),
      ]),
    ].filter((publication) => Boolean(publication.track));
    const reports: RTCStatsReport[] = [];
    for (const publication of publications.slice(0, 16)) {
      if (!this.connected) return this.emptyDiagnostics();
      try {
        const report = await publication.track?.getRTCStatsReport();
        if (!report) continue;
        reports.push(report);
        if (localVideoSources.has(String(publication.source)))
          negotiated.push(...readNegotiatedVideo(report, String(publication.source)));
      } catch {
        continue;
      }
    }
    if (!this.connected) return this.emptyDiagnostics();
    const mapped = mapRtcStatsReports(reports, this.diagnosticSamples);
    this.diagnosticSamples = mapped.samples;
    return {
      ...this.selection,
      ...mapped.diagnostics,
      gpu: this.gpu,
      negotiated,
      hardwareEncoding: "unknown",
    };
  }

  public async connect(url: string, token: string): Promise<void> {
    await this.room.connect(url, token, { autoSubscribe: true });
    this.connected = true;
  }

  public async disconnect(): Promise<void> {
    this.connected = false;
    this.diagnosticSamples.clear();
    this.monitorCallback = null;
    this.stopMonitor?.();
    this.stopMonitor = null;
    this.gatedTrack = null;
    this.gateActive = true;
    this.reconnectMutedTrack = null;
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

  private microphoneTrack(): MediaStreamTrack | undefined {
    return this.room.localParticipant.getTrackPublication(this.livekit.Track.Source.Microphone)
      ?.track?.mediaStreamTrack;
  }

  public async setMicrophoneEnabled(
    enabled: boolean,
    deviceId?: string,
    processing?: MicrophoneProcessingPreferences,
  ): Promise<boolean> {
    const supported = navigator.mediaDevices?.getSupportedConstraints?.();
    const options = {
      ...(deviceId ? { deviceId } : {}),
      ...(processing && supported?.noiseSuppression
        ? { noiseSuppression: processing.noiseSuppression }
        : {}),
      ...(processing && supported?.echoCancellation
        ? { echoCancellation: processing.echoCancellation }
        : {}),
      ...(processing &&
      supported &&
      "voiceIsolation" in supported &&
      supported.voiceIsolation === true
        ? { voiceIsolation: false }
        : {}),
    };
    const participant = this.room.localParticipant;
    const publication = participant.getTrackPublication(this.livekit.Track.Source.Microphone);
    if (enabled && publication?.track?.mediaStreamTrack.readyState === "ended") {
      await participant.unpublishTrack(publication.track);
      if (participant.getTrackPublication(this.livekit.Track.Source.Microphone)?.track)
        throw new Error("Ended microphone publication could not be removed");
      return this.setMicrophoneEnabled(enabled, deviceId, processing);
    }
    if (enabled && !publication?.track) {
      const [track] = await participant.createTracks({ audio: options, video: false });
      if (!track) throw new Error("Microphone capture returned no track");
      try {
        await track.mute();
        await participant.publishTrack(track);
        if (!participant.getTrackPublication(this.livekit.Track.Source.Microphone)?.track)
          throw new Error("Published microphone track is unavailable");
        await this.setMicrophoneGate(false);
        await track.unmute();
      } catch (error) {
        await track.mute();
        if (!participant.getTrackPublication(this.livekit.Track.Source.Microphone)?.track)
          track.stop();
        throw error;
      }
    } else {
      if (enabled && publication?.track?.isMuted) await this.setMicrophoneGate(false);
      await participant.setMicrophoneEnabled(enabled, enabled ? options : undefined);
    }
    if (!enabled) {
      this.gatedTrack = null;
      this.gateActive = true;
    }
    if (enabled && processing) await this.applyMicrophoneProcessing(processing);
    return this.room.localParticipant.isMicrophoneEnabled;
  }

  public async applyMicrophoneProcessing(
    processing: MicrophoneProcessingPreferences,
  ): Promise<{ support: MicrophoneProcessingSupport; applied: MicrophoneProcessingSupport }> {
    const localTrack = this.room.localParticipant.getTrackPublication(
      this.livekit.Track.Source.Microphone,
    )?.audioTrack;
    const track = localTrack?.mediaStreamTrack;
    const support = track
      ? microphoneSupport(track)
      : { noiseSuppression: false, echoCancellation: false };
    const applied = { noiseSuppression: false, echoCancellation: false };
    if (!track) return { support, applied };
    const supported = navigator.mediaDevices?.getSupportedConstraints?.();
    const constraints = {
      ...track.getConstraints(),
      ...(supported && "voiceIsolation" in supported && supported.voiceIsolation === true
        ? { voiceIsolation: false }
        : {}),
      ...(supported?.autoGainControl && support.noiseSuppression && support.echoCancellation
        ? { autoGainControl: processing.noiseSuppression || processing.echoCancellation }
        : {}),
      ...(support.noiseSuppression ? { noiseSuppression: processing.noiseSuppression } : {}),
      ...(support.echoCancellation ? { echoCancellation: processing.echoCancellation } : {}),
    };
    const matches = (candidate: MediaStreamTrack) =>
      (["noiseSuppression", "echoCancellation"] as const).every(
        (key) => !support[key] || candidate.getSettings()[key] === processing[key],
      );
    if (
      !matches(track) ||
      (["noiseSuppression", "echoCancellation"] as const).some(
        (key) => support[key] && track.getConstraints()[key] !== processing[key],
      )
    ) {
      try {
        await track.applyConstraints(constraints);
      } catch {
        // Some browsers require a fresh capture to change DSP modes.
      }
    }
    try {
      if (!matches(track) && localTrack && navigator.mediaDevices?.getUserMedia) {
        const stream = await navigator.mediaDevices.getUserMedia({
          audio: constraints,
          video: false,
        });
        const replacement = stream.getAudioTracks()[0];
        if (replacement && matches(replacement)) {
          const wasMuted = localTrack.isMuted;
          const onLevel = this.monitorCallback;
          const stopOnMute = localTrack.stopOnMute;
          localTrack.stopOnMute = false;
          try {
            await localTrack.mute();
            this.stopMonitor?.();
            replacement.enabled = false;
            await localTrack.replaceTrack(replacement, false);
            await localTrack.pauseUpstream();
            if (!wasMuted) await localTrack.unmute();
            if (this.gateActive && !wasMuted) await localTrack.resumeUpstream();
          } finally {
            localTrack.stopOnMute = stopOnMute;
            if (localTrack.mediaStreamTrack !== replacement) replacement.stop();
            if (onLevel) this.monitorMicrophone(onLevel);
          }
        } else if (replacement && (processing.noiseSuppression || !processing.echoCancellation)) {
          const previousSettings = track.getSettings();
          const wasMuted = localTrack.isMuted;
          const wasGateActive = this.gateActive;
          const onLevel = this.monitorCallback;
          const stopOnMute = localTrack.stopOnMute;
          let stoppedReplacement = false;
          localTrack.stopOnMute = false;
          try {
            await localTrack.mute();
            await this.setMicrophoneGate(false);
            this.stopMonitor?.();
            replacement.enabled = false;
            await localTrack.replaceTrack(replacement, false);
            this.gatedTrack = null;
            await this.setMicrophoneGate(false);
            replacement.stop();
            stoppedReplacement = true;
            let retry: MediaStreamTrack | undefined;
            let verified = false;
            try {
              const retried = await navigator.mediaDevices.getUserMedia({
                audio: constraints,
                video: false,
              });
              retry = retried.getAudioTracks()[0];
              if (retry && matches(retry)) {
                retry.enabled = false;
                await localTrack.replaceTrack(retry, false);
                this.gatedTrack = null;
                await this.setMicrophoneGate(false);
                verified = true;
              } else retried.getTracks().forEach((capturedTrack) => capturedTrack.stop());
            } catch {
              // Recover the previous effective settings below.
            } finally {
              if (retry && localTrack.mediaStreamTrack !== retry) retry.stop();
            }
            if (!verified) {
              const restored = await navigator.mediaDevices.getUserMedia({
                audio: {
                  ...constraints,
                  ...(typeof previousSettings.noiseSuppression === "boolean"
                    ? { noiseSuppression: previousSettings.noiseSuppression }
                    : {}),
                  ...(typeof previousSettings.echoCancellation === "boolean"
                    ? { echoCancellation: previousSettings.echoCancellation }
                    : {}),
                  ...(typeof previousSettings.autoGainControl === "boolean"
                    ? { autoGainControl: previousSettings.autoGainControl }
                    : {}),
                },
                video: false,
              });
              const restoredTrack = restored.getAudioTracks()[0];
              if (!restoredTrack) throw new Error("Microphone processing recovery failed");
              restoredTrack.enabled = false;
              await localTrack.replaceTrack(restoredTrack, false);
              this.gatedTrack = null;
              await this.setMicrophoneGate(false);
            }
            if (!wasMuted) await localTrack.unmute();
            if (wasGateActive && !wasMuted) await this.setMicrophoneGate(true);
          } finally {
            localTrack.stopOnMute = stopOnMute;
            if (!stoppedReplacement && localTrack.mediaStreamTrack !== replacement)
              replacement.stop();
            if (onLevel) this.monitorMicrophone(onLevel);
          }
        } else {
          stream.getTracks().forEach((capturedTrack) => capturedTrack.stop());
        }
      }
    } catch {
      if (localTrack?.mediaStreamTrack.readyState === "ended") {
        try {
          const publication = this.room.localParticipant.getTrackPublication(
            this.livekit.Track.Source.Microphone,
          );
          if (publication?.track && publication.audioTrack === localTrack)
            await this.room.localParticipant.unpublishTrack(publication.track);
        } catch {
          // A later enable must still refuse to unmute an ended publication.
        }
        this.gatedTrack = null;
        this.gateActive = false;
      }
      // An unverified setting must not be reported as applied.
    }
    const effective = localTrack?.mediaStreamTrack.getSettings();
    for (const key of ["noiseSuppression", "echoCancellation"] as const) {
      applied[key] = support[key] && effective?.[key] === processing[key];
    }
    return { support, applied };
  }

  public monitorMicrophone(onLevel: (level: number | null) => void): (() => void) | null {
    this.stopMonitor?.();
    this.monitorCallback = onLevel;
    const track = this.microphoneTrack();
    if (!track || typeof AudioContext === "undefined") {
      this.monitorCallback = null;
      return null;
    }
    this.monitoredTrack = track;
    const context = new AudioContext();
    const source = context.createMediaStreamSource(new MediaStream([track]));
    const analyser = context.createAnalyser();
    analyser.fftSize = 256;
    source.connect(analyser);
    const samples = new Float32Array(analyser.fftSize);
    const timer = window.setInterval(() => {
      analyser.getFloatTimeDomainData(samples);
      let sum = 0;
      for (const sample of samples) sum += sample * sample;
      onLevel(Math.min(1, Math.sqrt(sum / samples.length) * 4));
    }, 80);
    let stopped = false;
    const stop = () => {
      if (stopped) return;
      stopped = true;
      window.clearInterval(timer);
      track.removeEventListener("ended", stop);
      source.disconnect();
      void context.close();
      if (this.monitoredTrack === track) this.monitoredTrack = null;
      if (this.monitorCallback === onLevel && track.readyState === "ended") {
        this.monitorCallback = null;
        onLevel(null);
      }
      if (this.stopMonitor === stop) this.stopMonitor = null;
    };
    track.addEventListener("ended", stop);
    this.stopMonitor = stop;
    return () => {
      if (this.monitorCallback === onLevel) {
        this.monitorCallback = null;
        this.stopMonitor?.();
      }
    };
  }

  public async setMicrophoneGate(active: boolean): Promise<void> {
    if (active && this.reconnectMutedTrack) return;
    const track = this.room.localParticipant.getTrackPublication(
      this.livekit.Track.Source.Microphone,
    )?.track;
    if (!track) return;
    if (active && track.mediaStreamTrack.readyState === "ended")
      throw new Error("Ended microphone capture cannot be transmitted");
    if (this.gatedTrack === track.mediaStreamTrack && this.gateActive === active) return;
    if (active) await track.resumeUpstream();
    else await track.pauseUpstream();
    this.gateActive = active;
    this.gatedTrack = track.mediaStreamTrack;
  }

  public async setCameraEnabled(enabled: boolean, deviceId?: string): Promise<boolean> {
    await this.room.localParticipant.setCameraEnabled(enabled, deviceId ? { deviceId } : undefined);
    return this.room.localParticipant.isCameraEnabled;
  }

  public async switchDevice(kind: MediaDeviceKind, deviceId: string): Promise<boolean> {
    const participant = this.room.localParticipant;
    const track = participant.getTrackPublication(this.livekit.Track.Source.Microphone)?.audioTrack;
    if (kind !== "audioinput" || !track) return this.room.switchActiveDevice(kind, deviceId, true);

    const wasMuted = track.isMuted;
    const stopOnMute = track.stopOnMute;
    const onLevel = this.monitorCallback;
    track.stopOnMute = false;
    let replacement: MediaStreamTrack | undefined;
    let gateClosed = false;
    try {
      await track.mute();
      await this.setMicrophoneGate(false);
      gateClosed = true;
      this.stopMonitor?.();
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: { ...track.mediaStreamTrack.getConstraints(), deviceId: { exact: deviceId } },
        video: false,
      });
      replacement = stream.getAudioTracks()[0];
      if (
        !replacement ||
        (deviceId !== "default" && replacement.getSettings().deviceId !== deviceId)
      ) {
        stream.getTracks().forEach((capturedTrack) => capturedTrack.stop());
        throw new Error("Selected microphone is unavailable");
      }
      replacement.enabled = false;
      await track.replaceTrack(replacement, false);
      this.gatedTrack = null;
      await this.setMicrophoneGate(false);
      this.room.options.audioCaptureDefaults!.deviceId = { exact: deviceId };
      participant.activeDeviceMap.set("audioinput", deviceId);
      if (!wasMuted) await track.unmute();
      return true;
    } catch (error) {
      if (replacement && track.mediaStreamTrack !== replacement) replacement.stop();
      if (gateClosed && !wasMuted && track.mediaStreamTrack !== replacement && track.isMuted)
        await track.unmute();
      throw error;
    } finally {
      track.stopOnMute = stopOnMute;
      if (onLevel) this.monitorMicrophone(onLevel);
    }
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
