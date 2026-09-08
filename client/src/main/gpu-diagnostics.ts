import type { App } from "electron";
import { gpuDiagnosticsSchema, type GpuDiagnostics } from "../shared/ipc.js";

const availability = (value: unknown): GpuDiagnostics["videoEncode"] =>
  typeof value !== "string" ? "unknown" : value.startsWith("enabled") ? "available" : "unavailable";

/** One coalesced, bounded query per application lifetime; no raw driver data crosses IPC. */
export function createGpuDiagnosticsReader(
  provider: {
    getGPUInfo: App["getGPUInfo"];
    getGPUFeatureStatus: () => Pick<
      ReturnType<App["getGPUFeatureStatus"]>,
      "video_encode" | "video_decode"
    >;
  },
  platform: GpuDiagnostics["platform"],
) {
  let cached: Promise<GpuDiagnostics> | undefined;
  return (): Promise<GpuDiagnostics> => {
    if (cached) return cached;
    cached = new Promise<GpuDiagnostics>((resolve) => {
      const unavailable: GpuDiagnostics = {
        platform,
        devices: [],
        videoEncode: "unknown",
        videoDecode: "unknown",
        status: "unavailable",
      };
      const timer = setTimeout(() => resolve(unavailable), 3000);
      void Promise.resolve()
        .then(() => provider.getGPUInfo("basic"))
        .then((info) => {
          const value = info as {
            gpuDevice?: Array<{ vendorId?: number; deviceId?: number; deviceString?: string }>;
          } | null;
          const features = provider.getGPUFeatureStatus();
          const devices = Array.isArray(value?.gpuDevice)
            ? value.gpuDevice.slice(0, 8).map((device) => ({
                vendorId:
                  Number.isInteger(device.vendorId) && device.vendorId! >= 0 ? device.vendorId! : 0,
                deviceId:
                  Number.isInteger(device.deviceId) && device.deviceId! >= 0 ? device.deviceId! : 0,
                name:
                  typeof device.deviceString === "string"
                    ? [...device.deviceString]
                        .filter((character) => character.charCodeAt(0) >= 32)
                        .join("")
                        .slice(0, 120)
                    : "Unknown GPU",
              }))
            : [];
          resolve(
            gpuDiagnosticsSchema.parse({
              platform,
              devices,
              videoEncode: availability(features.video_encode),
              videoDecode: availability(features.video_decode),
              status: "reported",
            }),
          );
        })
        .catch(() => resolve(unavailable))
        .finally(() => clearTimeout(timer));
    });
    return cached;
  };
}
