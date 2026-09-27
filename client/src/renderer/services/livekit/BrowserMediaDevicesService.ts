import type { MediaDevice, MicrophoneProcessingPreferences } from "../../domain/models";
import type { MediaDevicesService, MediaTestSession } from "../ports";
import { microphoneSupport } from "./microphone-processing";

export class BrowserMediaDevicesService implements MediaDevicesService {
  private readonly listeners = new Set<() => void>();
  private readonly cameraRequests = new WeakMap<HTMLVideoElement, object>();

  public onDevicesChanged(listener: () => void): () => void {
    if (this.listeners.size === 0)
      navigator.mediaDevices?.addEventListener?.("devicechange", this.notify);
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
      if (this.listeners.size === 0)
        navigator.mediaDevices?.removeEventListener?.("devicechange", this.notify);
    };
  }

  private readonly notify = (): void => {
    this.listeners.forEach((listener) => listener());
  };

  public supportsOutputSelection(): boolean {
    return typeof HTMLMediaElement.prototype.setSinkId === "function";
  }

  public async listDevices(): Promise<MediaDevice[]> {
    if (!navigator.mediaDevices?.enumerateDevices) return [];
    const devices = await navigator.mediaDevices.enumerateDevices();
    return devices
      .filter(
        (device): device is MediaDeviceInfo & { kind: MediaDevice["kind"] } =>
          device.kind === "audioinput" ||
          device.kind === "audiooutput" ||
          device.kind === "videoinput",
      )
      .map((device, index) => ({
        id: device.deviceId,
        label: device.label || `Available ${device.kind} ${index + 1}`,
        kind: device.kind,
      }));
  }

  public async startMicrophoneTest(
    deviceId: string | undefined,
    onLevel: (level: number | null) => void,
    processing?: MicrophoneProcessingPreferences,
  ): Promise<MediaTestSession> {
    if (!navigator.mediaDevices?.getUserMedia)
      throw new Error("Microphone testing is unavailable on this device.");
    const supported = navigator.mediaDevices.getSupportedConstraints?.();
    const stream = await navigator.mediaDevices.getUserMedia({
      audio: {
        ...(deviceId ? { deviceId: { exact: deviceId } } : {}),
        ...(processing && supported?.noiseSuppression
          ? { noiseSuppression: processing.noiseSuppression }
          : {}),
        ...(processing && supported?.echoCancellation
          ? { echoCancellation: processing.echoCancellation }
          : {}),
        ...(processing && supported?.autoGainControl
          ? { autoGainControl: processing.noiseSuppression || processing.echoCancellation }
          : {}),
        ...(processing &&
        supported &&
        "voiceIsolation" in supported &&
        supported.voiceIsolation === true
          ? { voiceIsolation: false }
          : {}),
      },
      video: false,
    });
    this.notify();
    let context: AudioContext | undefined;
    let source: MediaStreamAudioSourceNode | undefined;
    try {
      context = new AudioContext();
      source = context.createMediaStreamSource(stream);
      const analyser = context.createAnalyser();
      analyser.fftSize = 256;
      source.connect(analyser);
      const samples = new Float32Array(analyser.fftSize);
      const interval = window.setInterval(() => {
        analyser.getFloatTimeDomainData(samples);
        const rms = Math.sqrt(
          samples.reduce((sum, sample) => sum + sample * sample, 0) / samples.length,
        );
        onLevel(Math.min(1, rms * 4));
      }, 80);
      let stopped = false;
      const activeSource = source;
      const activeContext = context;
      const track = stream.getAudioTracks()[0];
      const onEnded = () => {
        session.stop();
        onLevel(null);
      };
      const session: MediaTestSession = {
        kind: "stream",
        ...(track ? { processingSupport: microphoneSupport(track) } : {}),
        ...(track && processing
          ? {
              processingApplied: {
                noiseSuppression:
                  track.getSettings().noiseSuppression === processing.noiseSuppression,
                echoCancellation:
                  track.getSettings().echoCancellation === processing.echoCancellation,
              },
            }
          : {}),
        stop: () => {
          if (stopped) return;
          stopped = true;
          window.clearInterval(interval);
          track?.removeEventListener("ended", onEnded);
          activeSource.disconnect();
          stream.getTracks().forEach((track) => track.stop());
          void activeContext.close();
          onLevel(0);
        },
      };
      track?.addEventListener("ended", onEnded);
      return session;
    } catch (error) {
      source?.disconnect();
      stream.getTracks().forEach((track) => track.stop());
      if (context) void context.close();
      throw error;
    }
  }

  public async startCameraPreview(
    deviceId: string | undefined,
    element: HTMLVideoElement,
  ): Promise<MediaTestSession> {
    if (!navigator.mediaDevices?.getUserMedia)
      throw new Error("Camera preview is unavailable on this device.");
    const request = {};
    this.cameraRequests.set(element, request);
    const stream = await navigator.mediaDevices.getUserMedia({
      audio: false,
      video: deviceId ? { deviceId: { exact: deviceId } } : true,
    });
    this.notify();
    if (this.cameraRequests.get(element) !== request) {
      stream.getTracks().forEach((track) => track.stop());
      return { kind: "stream", stop: () => undefined };
    }
    try {
      element.srcObject = stream;
      element.muted = true;
      element.playsInline = true;
      await element.play();
    } catch (error) {
      if (element.srcObject === stream) {
        element.pause();
        element.srcObject = null;
      }
      stream.getTracks().forEach((track) => track.stop());
      throw error;
    }
    if (this.cameraRequests.get(element) !== request) {
      if (element.srcObject === stream) {
        element.pause();
        element.srcObject = null;
      }
      stream.getTracks().forEach((track) => track.stop());
      return { kind: "stream", stop: () => undefined };
    }
    let stopped = false;
    return {
      kind: "stream",
      stop: () => {
        if (stopped) return;
        stopped = true;
        if (element.srcObject === stream) {
          element.pause();
          element.srcObject = null;
        }
        stream.getTracks().forEach((track) => track.stop());
      },
    };
  }
}
