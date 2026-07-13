import type { MediaDevice } from "../../domain/models";
import type { MediaDevicesService, MediaTestSession } from "../ports";

export class BrowserMediaDevicesService implements MediaDevicesService {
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
    onLevel: (level: number) => void,
  ): Promise<MediaTestSession> {
    if (!navigator.mediaDevices?.getUserMedia)
      throw new Error("Microphone testing is unavailable on this device.");
    const stream = await navigator.mediaDevices.getUserMedia({
      audio: deviceId ? { deviceId: { exact: deviceId } } : true,
      video: false,
    });
    const context = new AudioContext();
    const source = context.createMediaStreamSource(stream);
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
    return {
      kind: "stream",
      stop: () => {
        if (stopped) return;
        stopped = true;
        window.clearInterval(interval);
        source.disconnect();
        stream.getTracks().forEach((track) => track.stop());
        void context.close();
        onLevel(0);
      },
    };
  }

  public async startCameraPreview(
    deviceId: string | undefined,
    element: HTMLVideoElement,
  ): Promise<MediaTestSession> {
    if (!navigator.mediaDevices?.getUserMedia)
      throw new Error("Camera preview is unavailable on this device.");
    const stream = await navigator.mediaDevices.getUserMedia({
      audio: false,
      video: deviceId ? { deviceId: { exact: deviceId } } : true,
    });
    element.srcObject = stream;
    element.muted = true;
    element.playsInline = true;
    await element.play();
    let stopped = false;
    return {
      kind: "stream",
      stop: () => {
        if (stopped) return;
        stopped = true;
        element.pause();
        element.srcObject = null;
        stream.getTracks().forEach((track) => track.stop());
      },
    };
  }
}
