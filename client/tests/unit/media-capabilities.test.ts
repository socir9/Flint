import { afterEach, describe, expect, it, vi } from "vitest";
import {
  readVideoCapabilities,
  readNegotiatedVideo,
  selectVideoCodec,
} from "../../src/renderer/services/livekit/media-capabilities";
import { gpuDiagnosticsSchema } from "../../src/shared/ipc";

afterEach(() => vi.unstubAllGlobals());
describe("runtime codec selection", () => {
  it.each([
    [["video/AV1", "video/VP8"], "available", "av1"],
    [["video/AV1", "video/VP8"], "unknown", "av1"],
    [["video/VP9"], "unknown", "vp9"],
    [["video/VP8"], "unknown", "vp8"],
    [["video/H264"], "available", "h264"],
    [["video/AV1", "video/VP8"], "unavailable", "vp8"],
    [[], "unknown", null],
  ] as const)("selects capabilities %j with acceleration %s", (codecs, acceleration, preferred) => {
    expect(selectVideoCodec(codecs, acceleration).preferred).toBe(preferred);
  });
  it.each(["win32", "linux"] as const)(
    "reports software or blacklisted GPU honestly on %s",
    (platform) => {
      const gpu = gpuDiagnosticsSchema.parse({
        platform,
        devices: [],
        videoEncode: "unavailable",
        videoDecode: "unknown",
        status: "reported",
      });
      const result = selectVideoCodec(["video/AV1", "video/H264"], gpu.videoEncode);
      expect(result.preferred).toBe("h264");
      expect(result.fallbackReason).toContain("unavailable");
    },
  );
  it("survives failed WebRTC capabilities without inventing hardware support", () => {
    vi.stubGlobal("RTCRtpSender", {
      getCapabilities: () => {
        throw new Error("unavailable");
      },
    });
    expect(readVideoCapabilities().preferred).toBeNull();
  });
  it("rejects extra privileged/raw GPU fields crossing IPC", () => {
    expect(
      gpuDiagnosticsSchema.safeParse({
        platform: "linux",
        devices: [],
        videoEncode: "unknown",
        videoDecode: "unknown",
        status: "unavailable",
        rawDriverData: {},
      }).success,
    ).toBe(false);
  });
});

describe("observed codec statistics", () => {
  it("reports outgoing codecs and implementation hints without asserting hardware", () => {
    const report = new Map<string, unknown>([
      ["codec", { type: "codec", mimeType: "video/AV1" }],
      [
        "video",
        {
          type: "outbound-rtp",
          kind: "video",
          codecId: "codec",
          encoderImplementation: "libaom",
          powerEfficientEncoder: false,
        },
      ],
      ["audio", { type: "outbound-rtp", kind: "audio", codecId: "codec" }],
      ["inbound", { type: "inbound-rtp", kind: "video", codecId: "codec" }],
      ["missing", { type: "outbound-rtp", mediaType: "video", codecId: "absent" }],
      ["invalid", null],
    ]);
    expect(readNegotiatedVideo(report, "camera")).toEqual([
      {
        source: "camera",
        codec: "video/AV1",
        encoderImplementation: "libaom",
        powerEfficient: false,
      },
    ]);
  });
});
