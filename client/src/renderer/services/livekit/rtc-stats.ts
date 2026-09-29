import type {
  MediaFlowDiagnostics,
  RtcConnectionDiagnostics,
  RtcStatsBaseline,
  RtcStatsMapping,
  VideoFlowDiagnostics,
} from "./media-capabilities";

type StatsRecord = Record<string, unknown>;
type MediaKind = "audio" | "video";

interface IndexedStats {
  records: StatsRecord[];
  byId: Map<string, StatsRecord>;
}

interface RtpStream {
  id: string | null;
  kind: MediaKind;
  stats: StatsRecord;
  type: "inbound-rtp" | "outbound-rtp" | "remote-inbound-rtp";
}

function asRecord(value: unknown): StatsRecord | null {
  return value !== null && typeof value === "object" ? (value as StatsRecord) : null;
}

function numberField(stats: StatsRecord, field: string): number | null {
  const value = stats[field];
  return typeof value === "number" && Number.isFinite(value) && value >= 0 ? value : null;
}

function collectStats(reports: readonly unknown[]): IndexedStats {
  const byId = new Map<string, StatsRecord>();
  const unkeyed: StatsRecord[] = [];
  for (const report of reports) {
    const reportRecord = asRecord(report);
    if (typeof reportRecord?.forEach !== "function") continue;
    try {
      (reportRecord.forEach as (callback: (value: unknown, key: unknown) => void) => void).call(
        report,
        (value, key) => {
          const stats = asRecord(value);
          if (!stats || typeof stats.type !== "string") return;
          const id = typeof stats.id === "string" ? stats.id : typeof key === "string" ? key : null;
          if (id === null) {
            unkeyed.push(stats);
            return;
          }
          const indexed = typeof stats.id === "string" ? stats : { ...stats, id };
          const current = byId.get(id);
          if (
            !current ||
            (numberField(indexed, "timestamp") ?? 0) >= (numberField(current, "timestamp") ?? 0)
          )
            byId.set(id, indexed);
        },
      );
    } catch {
      continue;
    }
  }
  return { records: [...byId.values(), ...unkeyed], byId };
}

function mediaKind(stats: StatsRecord): MediaKind | null {
  const kind = stats.kind ?? stats.mediaType;
  return kind === "audio" || kind === "video" ? kind : null;
}

function getRtpStreams(indexed: IndexedStats): RtpStream[] {
  const outboundKinds = new Map<string, MediaKind>();
  for (const stats of indexed.records) {
    if (stats.type !== "outbound-rtp" || typeof stats.id !== "string") continue;
    const kind = mediaKind(stats);
    if (kind) outboundKinds.set(stats.id, kind);
  }
  const streams: RtpStream[] = [];
  for (const stats of indexed.records) {
    if (
      stats.type !== "inbound-rtp" &&
      stats.type !== "outbound-rtp" &&
      stats.type !== "remote-inbound-rtp"
    )
      continue;
    const kind =
      mediaKind(stats) ??
      (typeof stats.localId === "string" ? outboundKinds.get(stats.localId) : undefined) ??
      null;
    if (!kind) continue;
    streams.push({
      id: typeof stats.id === "string" ? stats.id : null,
      kind,
      stats,
      type: stats.type,
    });
  }
  return streams;
}

function codecName(stats: StatsRecord, byId: Map<string, StatsRecord>): string | null {
  if (typeof stats.codecId !== "string") return null;
  const codec = byId.get(stats.codecId);
  return codec?.type === "codec" && typeof codec.mimeType === "string"
    ? codec.mimeType.slice(0, 80)
    : null;
}

function lossFraction(stats: StatsRecord): number | null {
  const fraction = numberField(stats, "fractionLost");
  if (fraction !== null && fraction <= 1) return fraction;
  const lost = numberField(stats, "packetsLost");
  const received = numberField(stats, "packetsReceived");
  if (lost === null || received === null) return null;
  const denominator = received + lost;
  return Number.isFinite(denominator) && denominator > 0 ? lost / denominator : null;
}

function packetLossPercent(streams: readonly RtpStream[]): number | null {
  if (streams.length === 0) return null;
  const directFractions = streams
    .map(({ stats }) => numberField(stats, "fractionLost"))
    .filter((fraction): fraction is number => fraction !== null && fraction <= 1);
  if (directFractions.length === streams.length) return Math.max(...directFractions) * 100;

  let receivedTotal = 0;
  let lostTotal = 0;
  let hasCounters = false;
  for (const { stats } of streams) {
    const lost = numberField(stats, "packetsLost");
    const received = numberField(stats, "packetsReceived");
    if (lost === null || received === null) continue;
    receivedTotal += received;
    lostTotal += lost;
    hasCounters = true;
  }
  const denominator = receivedTotal + lostTotal;
  if (hasCounters && Number.isFinite(denominator) && denominator > 0)
    return (lostTotal / denominator) * 100;

  const availableFractions = streams
    .map(({ stats }) => lossFraction(stats))
    .filter((fraction): fraction is number => fraction !== null);
  return availableFractions.length > 0 ? Math.max(...availableFractions) * 100 : null;
}

function bitrateKbps(
  streams: readonly RtpStream[],
  byteField: "bytesReceived" | "bytesSent",
  previousSamples: ReadonlyMap<string, RtcStatsBaseline>,
  nextSamples: Map<string, RtcStatsBaseline>,
): number | null {
  let totalKbps = 0;
  let hasRate = false;
  for (const { id, stats, type } of streams) {
    const bytes = numberField(stats, byteField);
    const timestampMs = numberField(stats, "timestamp");
    if (id === null) continue;
    const sampleId = `${type}:${id}`;
    if (bytes === null || timestampMs === null) {
      nextSamples.delete(sampleId);
      continue;
    }
    const previous = previousSamples.get(sampleId);
    nextSamples.set(sampleId, { timestampMs, bytes });
    if (!previous) continue;
    const elapsedMs = timestampMs - previous.timestampMs;
    const deltaBytes = bytes - previous.bytes;
    if (elapsedMs <= 0 || deltaBytes < 0) continue;
    const rate = (deltaBytes * 8) / elapsedMs;
    if (!Number.isFinite(rate) || rate < 0) continue;
    totalKbps += rate;
    hasRate = true;
  }
  return hasRate && Number.isFinite(totalKbps) ? totalKbps : null;
}

function jitterMs(streams: readonly RtpStream[]): number | null {
  const values = streams
    .map(({ stats }) => numberField(stats, "jitter"))
    .filter((seconds): seconds is number => seconds !== null)
    .map((seconds) => seconds * 1000)
    .filter(Number.isFinite);
  return values.length > 0 ? Math.max(...values) : null;
}

function flowDiagnostics(
  primary: readonly RtpStream[],
  lossStreams: readonly RtpStream[],
  jitterStreams: readonly RtpStream[],
  byteField: "bytesReceived" | "bytesSent",
  indexed: IndexedStats,
  previousSamples: ReadonlyMap<string, RtcStatsBaseline>,
  nextSamples: Map<string, RtcStatsBaseline>,
): MediaFlowDiagnostics {
  const codecs = [
    ...new Set(primary.map(({ stats }) => codecName(stats, indexed.byId)).filter(Boolean)),
  ].sort();
  if (codecs.length === 0) {
    codecs.push(
      ...new Set(lossStreams.map(({ stats }) => codecName(stats, indexed.byId)).filter(Boolean)),
    );
  }
  return {
    codec: codecs.length > 0 ? codecs.join(" / ") : null,
    bitrateKbps: bitrateKbps(primary, byteField, previousSamples, nextSamples),
    packetLossPercent: packetLossPercent(lossStreams),
    jitterMs: jitterMs(jitterStreams),
  };
}

function videoFlowDiagnostics(
  primary: readonly RtpStream[],
  lossStreams: readonly RtpStream[],
  jitterStreams: readonly RtpStream[],
  byteField: "bytesReceived" | "bytesSent",
  indexed: IndexedStats,
  previousSamples: ReadonlyMap<string, RtcStatsBaseline>,
  nextSamples: Map<string, RtcStatsBaseline>,
): VideoFlowDiagnostics {
  const flow = flowDiagnostics(
    primary,
    lossStreams,
    jitterStreams,
    byteField,
    indexed,
    previousSamples,
    nextSamples,
  );
  const resolutions = primary
    .map(({ stats }) => ({
      width: numberField(stats, "frameWidth"),
      height: numberField(stats, "frameHeight"),
    }))
    .filter(
      (resolution): resolution is { width: number; height: number } =>
        resolution.width !== null &&
        resolution.height !== null &&
        resolution.width > 0 &&
        resolution.height > 0,
    )
    .sort((left, right) => right.width * right.height - left.width * left.height);
  const frameRates = primary
    .map(({ stats }) => numberField(stats, "framesPerSecond"))
    .filter((fps): fps is number => fps !== null);
  const resolution = resolutions[0];
  return {
    ...flow,
    width: resolution?.width ?? null,
    height: resolution?.height ?? null,
    fps: frameRates.length > 0 ? Math.max(...frameRates) : null,
  };
}

function selectedCandidatePair(indexed: IndexedStats): StatsRecord | null {
  const transports = indexed.records
    .filter(
      (stats) => stats.type === "transport" && typeof stats.selectedCandidatePairId === "string",
    )
    .sort(
      (left, right) =>
        (numberField(right, "timestamp") ?? 0) - (numberField(left, "timestamp") ?? 0),
    );
  for (const transport of transports) {
    const pair = indexed.byId.get(transport.selectedCandidatePairId as string);
    if (pair?.type === "candidate-pair") return pair;
  }
  const pairs = indexed.records.filter((stats) => stats.type === "candidate-pair");
  const explicitlySelected = pairs.find((stats) => stats.selected === true);
  if (explicitlySelected) return explicitlySelected;
  return (
    pairs
      .filter((stats) => stats.state === "succeeded" && stats.nominated === true)
      .sort(
        (left, right) =>
          (numberField(right, "timestamp") ?? 0) - (numberField(left, "timestamp") ?? 0),
      )[0] ?? null
  );
}

function transportDiagnostics(
  pair: StatsRecord | null,
  byId: Map<string, StatsRecord>,
): RtcConnectionDiagnostics["network"]["transport"] {
  if (!pair) return null;
  const local = typeof pair.localCandidateId === "string" ? byId.get(pair.localCandidateId) : null;
  const remote =
    typeof pair.remoteCandidateId === "string" ? byId.get(pair.remoteCandidateId) : null;
  const candidateTypes = [local?.candidateType, remote?.candidateType];
  const route = candidateTypes.includes("relay")
    ? "relay"
    : candidateTypes.some((type) => type === "host" || type === "srflx" || type === "prflx")
      ? "direct"
      : null;
  const normalizeProtocol = (value: unknown): "udp" | "tcp" | null =>
    value === "udp" || value === "tcp" ? value : null;
  const protocol =
    normalizeProtocol(local?.protocol) ??
    normalizeProtocol(remote?.protocol) ??
    (route === "relay"
      ? (normalizeProtocol(local?.relayProtocol) ?? normalizeProtocol(remote?.relayProtocol))
      : null);
  return { protocol, route };
}

function rttMs(indexed: IndexedStats, streams: readonly RtpStream[]): number | null {
  const pair = selectedCandidatePair(indexed);
  const selectedRtt = pair ? numberField(pair, "currentRoundTripTime") : null;
  if (selectedRtt !== null) return selectedRtt * 1000;
  const fallback = streams
    .filter((stream) => stream.type === "remote-inbound-rtp")
    .map(({ id, stats }) => ({
      id,
      timestamp: numberField(stats, "timestamp"),
      rtt: numberField(stats, "roundTripTime"),
    }))
    .filter(
      (entry): entry is { id: string | null; timestamp: number | null; rtt: number } =>
        entry.rtt !== null,
    )
    .sort(
      (left, right) =>
        (right.timestamp ?? 0) - (left.timestamp ?? 0) ||
        (left.id ?? "").localeCompare(right.id ?? ""),
    )[0];
  return fallback ? fallback.rtt * 1000 : null;
}

export function mapRtcStatsReports(
  reports: readonly unknown[],
  previousSamples: ReadonlyMap<string, RtcStatsBaseline> = new Map(),
): RtcStatsMapping {
  const indexed = collectStats(reports);
  const streams = getRtpStreams(indexed);
  const nextSamples = new Map<string, RtcStatsBaseline>();
  const inbound = streams.filter((stream) => stream.type === "inbound-rtp");
  const outbound = streams.filter((stream) => stream.type === "outbound-rtp");
  const remoteInbound = streams.filter((stream) => stream.type === "remote-inbound-rtp");
  const audioInbound = inbound.filter((stream) => stream.kind === "audio");
  const audioOutbound = outbound.filter((stream) => stream.kind === "audio");
  const audioRemoteInbound = remoteInbound.filter((stream) => stream.kind === "audio");
  const videoInbound = inbound.filter((stream) => stream.kind === "video");
  const videoOutbound = outbound.filter((stream) => stream.kind === "video");
  const videoRemoteInbound = remoteInbound.filter((stream) => stream.kind === "video");
  const pair = selectedCandidatePair(indexed);
  const networkLossStreams = [...inbound, ...remoteInbound];
  const diagnostics: RtcConnectionDiagnostics = {
    network: {
      rttMs: rttMs(indexed, streams),
      packetLossPercent: packetLossPercent(networkLossStreams),
      transport: transportDiagnostics(pair, indexed.byId),
    },
    audio: {
      receiving: flowDiagnostics(
        audioInbound,
        audioInbound,
        audioInbound,
        "bytesReceived",
        indexed,
        previousSamples,
        nextSamples,
      ),
      sending: flowDiagnostics(
        audioOutbound,
        audioRemoteInbound,
        audioRemoteInbound,
        "bytesSent",
        indexed,
        previousSamples,
        nextSamples,
      ),
    },
    video: {
      receiving: videoFlowDiagnostics(
        videoInbound,
        videoInbound,
        videoInbound,
        "bytesReceived",
        indexed,
        previousSamples,
        nextSamples,
      ),
      sending: videoFlowDiagnostics(
        videoOutbound,
        videoRemoteInbound,
        videoRemoteInbound,
        "bytesSent",
        indexed,
        previousSamples,
        nextSamples,
      ),
    },
  };
  return { diagnostics, samples: nextSamples };
}
