import type { GpuDiagnostics } from "../../../shared/ipc";
export type VideoCodec = "av1" | "vp9" | "vp8" | "h264";
export interface CodecSelection {
  supported: VideoCodec[];
  preferred: VideoCodec | null;
  backup: "vp8" | "h264" | null;
  fallbackReason: string;
}

export interface MediaFlowDiagnostics {
  codec: string | null;
  bitrateKbps: number | null;
  packetLossPercent: number | null;
  jitterMs: number | null;
}

export interface VideoFlowDiagnostics extends MediaFlowDiagnostics {
  width: number | null;
  height: number | null;
  fps: number | null;
}

export interface RtcTransportDiagnostics {
  protocol: "udp" | "tcp" | null;
  route: "direct" | "relay" | null;
}

export interface RtcConnectionDiagnostics {
  network: {
    rttMs: number | null;
    packetLossPercent: number | null;
    transport: RtcTransportDiagnostics | null;
  };
  audio: {
    sending: MediaFlowDiagnostics;
    receiving: MediaFlowDiagnostics;
  };
  video: {
    sending: VideoFlowDiagnostics;
    receiving: VideoFlowDiagnostics;
  };
}

export interface RtcStatsBaseline {
  timestampMs: number;
  bytes: number;
}

export interface RtcStatsMapping {
  diagnostics: RtcConnectionDiagnostics;
  samples: Map<string, RtcStatsBaseline>;
}

export interface MediaDiagnostics extends CodecSelection, RtcConnectionDiagnostics {
  gpu: GpuDiagnostics | null;
  negotiated: Array<{
    source: string;
    codec: string;
    encoderImplementation: string;
    powerEfficient: boolean | null;
  }>;
  hardwareEncoding: "unknown";
}

export function emptyRtcConnectionDiagnostics(): RtcConnectionDiagnostics {
  const emptyFlow = (): MediaFlowDiagnostics => ({
    codec: null,
    bitrateKbps: null,
    packetLossPercent: null,
    jitterMs: null,
  });
  const emptyVideoFlow = (): VideoFlowDiagnostics => ({
    ...emptyFlow(),
    width: null,
    height: null,
    fps: null,
  });
  return {
    network: { rttMs: null, packetLossPercent: null, transport: null },
    audio: { sending: emptyFlow(), receiving: emptyFlow() },
    video: { sending: emptyVideoFlow(), receiving: emptyVideoFlow() },
  };
}

export function selectVideoCodec(
  mimeTypes: readonly string[],
  acceleration: GpuDiagnostics["videoEncode"] = "unknown",
): CodecSelection {
  const offered = new Set(mimeTypes.map((type) => type.toLowerCase().replace(/^video\//, "")));
  const supported = (["av1", "vp9", "vp8", "h264"] as const).filter((codec) => offered.has(codec));
  const backup = supported.includes("vp8") ? "vp8" : supported.includes("h264") ? "h264" : null;
  const preferred = acceleration === "unavailable" && backup ? backup : (supported[0] ?? null);
  return {
    supported,
    preferred,
    backup,
    fallbackReason:
      preferred === null
        ? "Capability API unavailable; using LiveKit negotiation defaults."
        : acceleration === "unavailable"
          ? "GPU video encoding unavailable; compatible codec preferred."
          : preferred !== "av1"
            ? "AV1 is not offered by this runtime."
            : "AV1 offered by WebRTC; hardware encoding is not established by codec support.",
  };
}

export function readVideoCapabilities(
  acceleration: GpuDiagnostics["videoEncode"] = "unknown",
): CodecSelection {
  try {
    return selectVideoCodec(
      RTCRtpSender.getCapabilities("video")?.codecs.map((codec) => codec.mimeType) ?? [],
      acceleration,
    );
  } catch {
    return selectVideoCodec([], acceleration);
  }
}

export function readNegotiatedVideo(
  report: RTCStatsReport,
  source: string,
): MediaDiagnostics["negotiated"] {
  const result: MediaDiagnostics["negotiated"] = [];
  report.forEach((value: unknown) => {
    if (!value || typeof value !== "object") return;
    const stats = value as Record<string, unknown>;
    if (stats.type !== "outbound-rtp" || (stats.kind !== "video" && stats.mediaType !== "video"))
      return;
    if (typeof stats.codecId !== "string") return;
    const rawCodec: unknown = report.get(stats.codecId);
    if (!rawCodec || typeof rawCodec !== "object") return;
    const codec = rawCodec as Record<string, unknown>;
    if (typeof codec?.mimeType !== "string") return;
    result.push({
      source,
      codec: codec.mimeType.slice(0, 80),
      encoderImplementation:
        typeof stats.encoderImplementation === "string"
          ? stats.encoderImplementation.slice(0, 120)
          : "unknown",
      powerEfficient:
        typeof stats.powerEfficientEncoder === "boolean" ? stats.powerEfficientEncoder : null,
    });
  });
  return result;
}
