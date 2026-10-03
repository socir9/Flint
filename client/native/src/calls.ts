import { LiveKitCallAdapter } from "../../src/renderer/services/livekit/LiveKitCallAdapter";
import type { MediaDevicesService, MediaTokensService } from "../../src/renderer/services/ports";
import type { NativeMediaTarget } from "../../src/renderer/services/livekit/driver";
import type { OrbitChatPlatformApi } from "../../src/shared/ipc";
import { NativeLiveKitDriver, PipeWirePlayback } from "./media";
import { nativeServiceConfig } from "./config";

export async function createNativeCalls(
  tokens: MediaTokensService,
  platform: OrbitChatPlatformApi,
) {
  const rtc = await import("@livekit/rtc-node");
  const devices: MediaDevicesService = {
    listDevices: async () =>
      process.platform === "linux"
        ? [
            { id: "default", kind: "audioinput", label: "System microphone", isDefault: true },
            { id: "default", kind: "audiooutput", label: "System output", isDefault: true },
          ]
        : [],
    supportsOutputSelection: () => false,
    startMicrophoneTest: async () => {
      throw new Error("Native microphone test UI is not implemented yet.");
    },
    startCameraPreview: async () => {
      throw new Error("Native camera preview is not implemented yet.");
    },
  };
  const calls = new LiveKitCallAdapter(
    tokens,
    platform,
    async () => new NativeLiveKitDriver(rtc),
    nativeServiceConfig().mediaOrigins,
    devices,
  );
  const playback = new Map<
    string,
    { target: NativeMediaTarget; stop: () => void; output: PipeWirePlayback }
  >();
  const unsubscribe = calls.subscribe((state) => {
    const active = new Set(
      state.participants
        .filter((person) => !person.isLocal && person.microphone === "on")
        .map((person) => person.id),
    );
    for (const [id, sink] of playback)
      if (!active.has(id) || state.status === "idle") {
        sink.stop();
        sink.output.stop();
        playback.delete(id);
      }
    for (const id of active) {
      const existing = playback.get(id);
      if (existing) {
        existing.target.muted = state.deafened;
        continue;
      }
      const output = new PipeWirePlayback();
      const target: NativeMediaTarget = {
        kind: "native",
        muted: state.deafened,
        audioFrame: (samples) => output.write(samples),
      };
      const stop = calls.attachTrack(id, "microphone", target);
      playback.set(id, { target, stop, output });
    }
  });
  return {
    calls,
    dispose: async () => {
      unsubscribe();
      for (const sink of playback.values()) {
        sink.stop();
        sink.output.stop();
      }
      playback.clear();
      await calls.leave();
      await rtc.dispose();
    },
  };
}
