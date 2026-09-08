import { afterEach, describe, expect, it, vi } from "vitest";
import { createGpuDiagnosticsReader } from "../../src/main/gpu-diagnostics";
import { isAllowedRendererPermission } from "../../src/main/security";

afterEach(() => vi.useRealTimers());
describe("bounded GPU diagnostics", () => {
  it.each(["win32", "linux"] as const)(
    "coalesces and sanitizes device metadata on %s",
    async (platform) => {
      const provider = {
        getGPUInfo: vi.fn(async () => ({
          gpuDevice: [
            { vendorId: 32902, deviceId: 1, deviceString: "Adapter", privateDriverPath: "secret" },
          ],
        })),
        getGPUFeatureStatus: vi.fn(() => ({
          video_encode: "enabled",
          video_decode: "disabled_software",
          gpu_compositing: "enabled",
          multiple_raster_threads: "enabled",
          opengl: "enabled",
          rasterization: "enabled",
          raw_draw: "disabled_off",
          skia_graphite: "disabled_off",
          trees_in_viz: "disabled_off",
          vulkan: "disabled_off",
          webgl: "enabled",
          webgl2: "enabled",
          webgpu: "enabled",
          webnn: "disabled_off",
        })),
      };
      const read = createGpuDiagnosticsReader(provider, platform);
      const first = read();
      expect(read()).toBe(first);
      const value = await first;
      expect(value.videoEncode).toBe("available");
      expect(value.videoDecode).toBe("unavailable");
      expect(JSON.stringify(value)).not.toContain("secret");
      expect(provider.getGPUInfo).toHaveBeenCalledTimes(1);
    },
  );
  it("returns unknown on API failure", async () => {
    const provider = {
      getGPUInfo: vi.fn().mockRejectedValue(new Error("Driver unavailable")),
      getGPUFeatureStatus: vi.fn(),
    };
    expect((await createGpuDiagnosticsReader(provider, "linux")()).status).toBe("unavailable");
  });
  it("bounds a hung GPU query without accumulating concurrent probes", async () => {
    vi.useFakeTimers();
    const provider = {
      getGPUInfo: vi.fn(() => new Promise<unknown>(() => undefined)),
      getGPUFeatureStatus: vi.fn(),
    };
    const read = createGpuDiagnosticsReader(provider, "win32");
    const pending = read();
    await vi.advanceTimersByTimeAsync(3000);
    expect((await pending).videoEncode).toBe("unknown");
    await read();
    expect(provider.getGPUInfo).toHaveBeenCalledTimes(1);
  });
  it("allows only explicitly synthetic trusted main-frame media in test mode", () => {
    const input = {
      permission: "media",
      requestingUrl: "http://127.0.0.1:5174",
      isMainFrame: true,
      testMode: true,
      trustedEntries: new Set(["http://127.0.0.1:5174"]),
    };
    expect(isAllowedRendererPermission(input)).toBe(false);
    expect(isAllowedRendererPermission({ ...input, syntheticMedia: true })).toBe(true);
    expect(
      isAllowedRendererPermission({ ...input, syntheticMedia: true, isMainFrame: false }),
    ).toBe(false);
    expect(
      isAllowedRendererPermission({
        ...input,
        syntheticMedia: true,
        permission: "display-capture",
      }),
    ).toBe(false);
  });
});
