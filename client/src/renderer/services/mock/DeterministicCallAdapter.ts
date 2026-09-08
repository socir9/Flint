import type { CallResourceType, CallSnapshot, MediaDevice } from "../../domain/models";
import type { CallService } from "../ports";
import { currentUser, people } from "./fixtures";

const initialSnapshot: CallSnapshot = {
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
  selectedDevices: {
    microphoneId: "fake-microphone",
    speakerId: "fake-speaker",
    cameraId: "fake-camera",
  },
};

export class DeterministicCallAdapter implements CallService {
  private snapshot: CallSnapshot = structuredClone(initialSnapshot);
  private readonly listeners = new Set<(snapshot: CallSnapshot) => void>();

  public constructor(private readonly latencyMs = 0) {}

  private async pause(): Promise<void> {
    await new Promise<void>((resolve) => setTimeout(resolve, this.latencyMs));
  }

  private publish(patch: Partial<CallSnapshot>): void {
    this.snapshot = { ...this.snapshot, ...patch };
    const copy = this.getSnapshot();
    this.listeners.forEach((listener) => listener(copy));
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
    this.publish({ status: "joining", resourceType, resourceId });
    await this.pause();
    const local = {
      id: "participant-local",
      user: currentUser,
      isLocal: true,
      microphone: "on" as const,
      camera: "off" as const,
      screenShare: "off" as const,
      speaking: false,
      connectionQuality: "excellent" as const,
    };
    const niko = {
      id: "participant-niko",
      user: people[0]!,
      isLocal: false,
      microphone: "on" as const,
      camera: "on" as const,
      screenShare: "off" as const,
      speaking: true,
      connectionQuality: "good" as const,
    };
    const luma = {
      id: "participant-luma",
      user: people[1]!,
      isLocal: false,
      microphone: "muted" as const,
      camera: "off" as const,
      screenShare: "off" as const,
      speaking: false,
      connectionQuality: "excellent" as const,
    };
    this.publish({
      status: "connected",
      microphoneEnabled: true,
      participants: resourceType === "direct_call" ? [local, niko] : [local, niko, luma],
    });
  }

  public async leave(): Promise<void> {
    await this.pause();
    this.snapshot = structuredClone(initialSnapshot);
    this.publish({});
  }

  public async setMicrophone(enabled: boolean): Promise<void> {
    await this.pause();
    this.publish({
      microphoneEnabled: enabled,
      participants: this.snapshot.participants.map((participant) =>
        participant.isLocal
          ? { ...participant, microphone: enabled ? "on" : "muted" }
          : participant,
      ),
    });
  }

  public async setDeafened(deafened: boolean): Promise<void> {
    await this.pause();
    this.publish({ deafened, ...(deafened ? { microphoneEnabled: false } : {}) });
  }

  public async setCamera(enabled: boolean): Promise<void> {
    await this.pause();
    this.publish({
      cameraEnabled: enabled,
      participants: this.snapshot.participants.map((participant) =>
        participant.isLocal ? { ...participant, camera: enabled ? "on" : "off" } : participant,
      ),
    });
  }

  public async selectDevice(kind: MediaDevice["kind"], deviceId: string): Promise<void> {
    await this.pause();
    const key =
      kind === "audioinput" ? "microphoneId" : kind === "audiooutput" ? "speakerId" : "cameraId";
    this.publish({ selectedDevices: { ...this.snapshot.selectedDevices, [key]: deviceId } });
  }

  public async startScreenShare(input: {
    sourceId: string;
    sourceName: string;
    systemAudioRequested: boolean;
    systemAudioAvailable: boolean;
    quality: "balanced" | "detail" | "motion";
    frameRate: 15 | 30 | 60;
  }): Promise<void> {
    this.publish({ screenShare: { ...this.snapshot.screenShare, status: "starting" } });
    await this.pause();
    this.publish({
      screenShare: {
        status: "active",
        sourceId: input.sourceId,
        sourceName: input.sourceName,
        systemAudioRequested: input.systemAudioRequested,
        systemAudioActive: input.systemAudioRequested && input.systemAudioAvailable,
        quality: input.quality,
        frameRate: input.frameRate,
      },
      participants: this.snapshot.participants.map((participant) =>
        participant.isLocal ? { ...participant, screenShare: "on" } : participant,
      ),
    });
  }

  public async stopScreenShare(): Promise<void> {
    await this.pause();
    this.publish({
      screenShare: {
        status: "idle",
        systemAudioRequested: false,
        systemAudioActive: false,
        quality: this.snapshot.screenShare.quality,
        frameRate: this.snapshot.screenShare.frameRate,
      },
      participants: this.snapshot.participants.map((participant) =>
        participant.isLocal ? { ...participant, screenShare: "off" } : participant,
      ),
    });
  }

  public attachTrack(
    participantId: string,
    source: "microphone" | "camera" | "screen-share",
    element: HTMLMediaElement,
  ): () => void {
    void participantId;
    void source;
    void element;
    return () => undefined;
  }
}
