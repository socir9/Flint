import type { MediaDiagnostics } from "./media-capabilities";
import type {
  CallParticipant,
  CallResourceType,
  CallSnapshot,
  MediaDevice,
  UserProfile,
} from "../../domain/models";
import type { CallService, MediaTokensService } from "../ports";
import type { OrbitChatPlatformApi } from "../../../shared/ipc";
import { loadBrowserLiveKitDriver } from "./browser-driver";
import type {
  MediaDriverParticipant,
  MediaRoomDriver,
  MediaRoomDriverLoader,
  ScreenCaptureOptions,
} from "./driver";

function initialSnapshot(): CallSnapshot {
  return {
    status: "idle",
    resourceType: null,
    resourceId: null,
    participants: [],
    microphoneEnabled: false,
    deafened: false,
    cameraEnabled: false,
    screenShare: {
      status: "idle",
      systemAudioRequested: false,
      systemAudioActive: false,
      quality: "balanced",
      frameRate: 30,
    },
    selectedDevices: {},
  };
}

function initials(displayName: string): string {
  return displayName
    .split(/\s+/u)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase() ?? "")
    .join("");
}

function metadataProfile(metadata: string | undefined): Partial<UserProfile> {
  if (!metadata) return {};
  try {
    const value: unknown = JSON.parse(metadata);
    if (!value || typeof value !== "object" || Array.isArray(value)) return {};
    const record = value as Record<string, unknown>;
    return {
      ...(typeof record.displayName === "string" && record.displayName.length <= 80
        ? { displayName: record.displayName }
        : {}),
      ...(typeof record.username === "string" && record.username.length <= 64
        ? { username: record.username }
        : {}),
      ...(typeof record.bio === "string" && record.bio.length <= 240 ? { bio: record.bio } : {}),
    };
  } catch {
    return {};
  }
}

export function mapMediaParticipant(participant: MediaDriverParticipant): CallParticipant {
  const metadata = metadataProfile(participant.metadata);
  const displayName = metadata.displayName ?? participant.name ?? participant.identity;
  const user: UserProfile = {
    id: participant.identity || participant.id,
    username: metadata.username ?? participant.identity,
    displayName,
    initials: initials(displayName) || "?",
    bio: metadata.bio ?? "",
    status: "online",
  };
  return {
    id: participant.id,
    user,
    isLocal: participant.isLocal,
    microphone: participant.microphoneEnabled ? "on" : "muted",
    camera: participant.cameraEnabled ? "on" : "off",
    screenShare: participant.screenShareEnabled ? "on" : "off",
    speaking: participant.isSpeaking,
    connectionQuality: participant.connectionQuality,
  };
}

export function isAllowedMediaUrl(candidate: string, allowedOrigins: ReadonlySet<string>): boolean {
  try {
    const url = new URL(candidate);
    return (
      url.protocol === "wss:" && !url.username && !url.password && allowedOrigins.has(url.origin)
    );
  } catch {
    return false;
  }
}

export class LiveKitCallAdapter implements CallService {
  private snapshot = initialSnapshot();
  private readonly listeners = new Set<(snapshot: CallSnapshot) => void>();
  private driver: MediaRoomDriver | null = null;
  private unsubscribeDriver: (() => void) | null = null;
  private leaving = false;
  private generation = 0;

  public constructor(
    private readonly tokens: MediaTokensService,
    private readonly platform: OrbitChatPlatformApi,
    private readonly loadDriver: MediaRoomDriverLoader = () => loadBrowserLiveKitDriver(platform),
    private readonly allowedMediaOrigins: ReadonlySet<string> = new Set([
      "wss://media.orbitchat.example",
    ]),
  ) {}

  public async getDiagnostics(): Promise<MediaDiagnostics | null> {
    return (await this.driver?.getDiagnostics?.()) ?? null;
  }

  private publish(patch: Partial<CallSnapshot>): void {
    this.snapshot = { ...this.snapshot, ...patch };
    const copy = this.getSnapshot();
    this.listeners.forEach((listener) => listener(copy));
  }

  private refreshParticipants(): void {
    if (!this.driver) return;
    const participants = this.driver.getParticipants().map(mapMediaParticipant);
    const local = participants.find((participant) => participant.isLocal);
    this.publish({
      participants,
      microphoneEnabled: local?.microphone === "on",
      cameraEnabled: local?.camera === "on",
    });
  }

  private handleDriverEvent(
    event: Parameters<MediaRoomDriver["subscribe"]>[0] extends (value: infer Value) => void
      ? Value
      : never,
  ): void {
    if (event === "reconnecting") {
      this.publish({ status: "reconnecting", networkWarning: "Media connection interrupted." });
      return;
    }
    if (event === "reconnected") {
      this.publish({ status: "connected" });
      this.refreshParticipants();
      return;
    }
    if (event === "disconnected") {
      if (!this.leaving)
        this.publish({ status: "failed", networkWarning: "The media room disconnected." });
      return;
    }
    this.refreshParticipants();
  }

  public getSnapshot(): CallSnapshot {
    return structuredClone(this.snapshot);
  }

  public subscribe(listener: (snapshot: CallSnapshot) => void): () => void {
    this.listeners.add(listener);
    listener(this.getSnapshot());
    return () => this.listeners.delete(listener);
  }

  public async join(
    resourceId: string,
    resourceType: CallResourceType = "voice_channel",
  ): Promise<void> {
    if (this.driver) await this.leave();
    const generation = ++this.generation;
    let joiningDriver: MediaRoomDriver | null = null;
    this.publish({ status: "joining", resourceType, resourceId });
    try {
      const token = await this.tokens.getMediaToken(resourceId, resourceType);
      if (generation !== this.generation) return;
      if (!isAllowedMediaUrl(token.url, this.allowedMediaOrigins))
        throw new Error("Media URL is outside the configured allowlist");
      const driver = await this.loadDriver();
      joiningDriver = driver;
      if (generation !== this.generation) {
        await driver.disconnect();
        return;
      }
      this.driver = driver;
      this.unsubscribeDriver = driver.subscribe((event) => this.handleDriverEvent(event));
      await driver.connect(token.url, token.token);
      if (generation !== this.generation) {
        await driver.disconnect();
        return;
      }
      let microphoneEnabled = false;
      let networkWarning: string | undefined;
      try {
        microphoneEnabled = await driver.setMicrophoneEnabled(
          true,
          this.snapshot.selectedDevices.microphoneId,
        );
      } catch {
        networkWarning = "Connected without a microphone. Check device permission and selection.";
      }
      if (generation !== this.generation) {
        await driver.disconnect();
        return;
      }
      this.publish({
        status: "connected",
        microphoneEnabled,
        ...(networkWarning ? { networkWarning } : { networkWarning: undefined }),
      });
      this.refreshParticipants();
    } catch {
      if (generation !== this.generation) {
        await joiningDriver?.disconnect().catch(() => undefined);
        return;
      }
      await joiningDriver?.disconnect().catch(() => undefined);
      this.unsubscribeDriver?.();
      this.unsubscribeDriver = null;
      this.driver = null;
      this.publish({ status: "failed", networkWarning: "Could not join the media room." });
    }
  }

  public async leave(): Promise<void> {
    this.generation += 1;
    this.leaving = true;
    try {
      await this.driver?.disconnect();
    } finally {
      this.unsubscribeDriver?.();
      this.unsubscribeDriver = null;
      this.driver = null;
      const selectedDevices = this.snapshot.selectedDevices;
      this.snapshot = { ...initialSnapshot(), selectedDevices };
      this.publish({});
      this.leaving = false;
    }
  }

  public async setMicrophone(enabled: boolean): Promise<void> {
    if (!this.driver || this.snapshot.status !== "connected") return;
    try {
      const active = await this.driver.setMicrophoneEnabled(
        enabled,
        this.snapshot.selectedDevices.microphoneId,
      );
      this.publish({ microphoneEnabled: active, networkWarning: undefined });
      this.refreshParticipants();
    } catch {
      this.publish({ networkWarning: "The microphone change did not complete." });
    }
  }

  public async setDeafened(deafened: boolean): Promise<void> {
    if (deafened && this.snapshot.microphoneEnabled) await this.setMicrophone(false);
    this.publish({ deafened });
  }

  public async setCamera(enabled: boolean): Promise<void> {
    if (!this.driver || this.snapshot.status !== "connected") return;
    try {
      const active = await this.driver.setCameraEnabled(
        enabled,
        this.snapshot.selectedDevices.cameraId,
      );
      this.publish({ cameraEnabled: active, networkWarning: undefined });
      this.refreshParticipants();
    } catch {
      this.publish({ networkWarning: "The camera change did not complete." });
    }
  }

  public async selectDevice(kind: MediaDevice["kind"], deviceId: string): Promise<void> {
    const key =
      kind === "audioinput" ? "microphoneId" : kind === "audiooutput" ? "speakerId" : "cameraId";
    if (this.driver) {
      try {
        const selected = await this.driver.switchDevice(kind, deviceId);
        if (!selected) {
          this.publish({ networkWarning: "The selected device is not available." });
          return;
        }
      } catch {
        this.publish({ networkWarning: "The selected device disappeared." });
        return;
      }
    }
    this.publish({
      selectedDevices: { ...this.snapshot.selectedDevices, [key]: deviceId },
      networkWarning: undefined,
    });
  }

  public async startScreenShare(input: {
    sourceId: string;
    sourceName: string;
    systemAudioRequested: boolean;
    systemAudioAvailable: boolean;
    quality: "balanced" | "detail" | "motion";
    frameRate: 15 | 30 | 60;
  }): Promise<void> {
    if (!this.driver || this.snapshot.status !== "connected") return;
    this.publish({
      screenShare: {
        ...this.snapshot.screenShare,
        status: "starting",
        systemAudioRequested: input.systemAudioRequested,
        systemAudioActive: false,
        quality: input.quality,
        frameRate: input.frameRate,
      },
    });
    const options: ScreenCaptureOptions = {
      audio: input.systemAudioRequested && input.systemAudioAvailable,
      quality: input.quality,
      frameRate: input.frameRate,
    };
    try {
      const selected = await this.platform.selectScreenSource({
        sourceId: input.sourceId,
        systemAudioRequested: options.audio,
      });
      if (!selected) throw new Error("Screen source expired");
      let result;
      try {
        result = await this.driver.setScreenShareEnabled(true, options);
      } catch (error) {
        if (!options.audio) throw error;
        const videoOnlySelected = await this.platform.selectScreenSource({
          sourceId: input.sourceId,
          systemAudioRequested: false,
        });
        if (!videoOnlySelected) throw error;
        result = await this.driver.setScreenShareEnabled(true, { ...options, audio: false });
      }
      if (!result.videoActive) throw new Error("Screen video track was not published");
      this.publish({
        screenShare: {
          status: "active",
          sourceId: input.sourceId,
          sourceName: input.sourceName,
          systemAudioRequested: input.systemAudioRequested,
          systemAudioActive: result.audioActive,
          quality: input.quality,
          frameRate: input.frameRate,
        },
        ...(input.systemAudioRequested && !result.audioActive
          ? { networkWarning: "Screen video is live, but system audio could not be published." }
          : { networkWarning: undefined }),
      });
      this.refreshParticipants();
    } catch (error) {
      // A driver may have created a local track before publication failed.
      try {
        await this.driver?.setScreenShareEnabled(false, options);
      } catch {
        /* Best-effort teardown. */
      }
      const denied = error instanceof Error && error.name === "NotAllowedError";
      this.publish({
        screenShare: {
          ...this.snapshot.screenShare,
          status: "failed",
          systemAudioActive: false,
          error: denied
            ? "Screen sharing was cancelled or denied. Choose Share Screen to try again."
            : input.sourceId === "screen:portal"
              ? "Screen sharing could not start. Check that PipeWire and your desktop portal are running, then try again."
              : "Screen sharing could not start.",
        },
      });
    }
  }

  public async stopScreenShare(): Promise<void> {
    if (this.driver) {
      try {
        await this.driver.setScreenShareEnabled(false, {
          audio: false,
          quality: this.snapshot.screenShare.quality,
          frameRate: this.snapshot.screenShare.frameRate,
        });
      } catch {
        this.publish({ networkWarning: "The screen track ended unexpectedly." });
      }
    }
    this.publish({
      screenShare: {
        status: "idle",
        systemAudioRequested: false,
        systemAudioActive: false,
        quality: this.snapshot.screenShare.quality,
        frameRate: this.snapshot.screenShare.frameRate,
      },
    });
    this.refreshParticipants();
  }

  public attachTrack(
    participantId: string,
    source: "microphone" | "camera" | "screen-share",
    element: HTMLMediaElement,
  ): () => void {
    if (source === "microphone") element.muted = this.snapshot.deafened;
    return this.driver?.attachTrack(participantId, source, element) ?? (() => undefined);
  }
}
