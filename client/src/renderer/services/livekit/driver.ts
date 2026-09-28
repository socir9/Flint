import type { MediaDiagnostics } from "./media-capabilities";
import type { MicrophoneProcessingPreferences } from "../../domain/models";
import type { MicrophoneProcessingSupport } from "./microphone-processing";
export type MediaDriverEvent =
  "participants-changed" | "tracks-changed" | "reconnecting" | "reconnected" | "disconnected";

export interface MediaDriverParticipant {
  id: string;
  identity: string;
  name?: string;
  metadata?: string;
  isLocal: boolean;
  isSpeaking: boolean;
  microphoneEnabled: boolean;
  cameraEnabled: boolean;
  screenShareEnabled: boolean;
  connectionQuality: "excellent" | "good" | "poor" | "unknown";
}

export interface ScreenCaptureOptions {
  audio: boolean;
  frameRate: 15 | 30 | 60;
  quality: "balanced" | "detail" | "motion";
}

export interface ScreenCaptureResult {
  videoActive: boolean;
  audioActive: boolean;
}

export interface MediaRoomDriver {
  getDiagnostics?: () => Promise<MediaDiagnostics | null>;
  subscribe: (listener: (event: MediaDriverEvent) => void) => () => void;
  connect: (url: string, token: string) => Promise<void>;
  disconnect: () => Promise<void>;
  getParticipants: () => MediaDriverParticipant[];
  setMicrophoneEnabled: (
    enabled: boolean,
    deviceId?: string,
    processing?: MicrophoneProcessingPreferences,
  ) => Promise<boolean>;
  applyMicrophoneProcessing?: (
    processing: MicrophoneProcessingPreferences,
  ) => Promise<{ support: MicrophoneProcessingSupport; applied: MicrophoneProcessingSupport }>;
  monitorMicrophone?: (onLevel: (level: number | null) => void) => (() => void) | null;
  setMicrophoneGate?: (active: boolean) => Promise<void>;
  setCameraEnabled: (enabled: boolean, deviceId?: string) => Promise<boolean>;
  switchDevice: (kind: MediaDeviceKind, deviceId: string) => Promise<boolean>;
  setScreenShareEnabled: (
    enabled: boolean,
    options: ScreenCaptureOptions,
  ) => Promise<ScreenCaptureResult>;
  attachTrack: (
    participantId: string,
    source: "microphone" | "camera" | "screen-share",
    element: HTMLMediaElement,
  ) => () => void;
}

export type MediaRoomDriverLoader = () => Promise<MediaRoomDriver>;
