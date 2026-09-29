import { describe, expect, it } from "vitest";
import { mapRtcStatsReports } from "../../src/renderer/services/livekit/rtc-stats";
import type { RtcStatsBaseline } from "../../src/renderer/services/livekit/media-capabilities";

function rtcReport(entries: Array<[string, Record<string, unknown>]>): RTCStatsReport {
  return new Map(entries.map(([id, stats]) => [id, { id, ...stats }]));
}

function map(
  entries: Array<[string, Record<string, unknown>]>,
  samples?: Map<string, RtcStatsBaseline>,
) {
  return mapRtcStatsReports([rtcReport(entries)], samples);
}

describe("RTCStats mapping", () => {
  it("maps selected candidate-pair RTT to milliseconds and exposes only safe UDP route fields", () => {
    const result = map([
      ["transport", { type: "transport", selectedCandidatePairId: "pair" }],
      [
        "pair",
        {
          type: "candidate-pair",
          currentRoundTripTime: 0.042,
          localCandidateId: "local",
          remoteCandidateId: "remote",
        },
      ],
      [
        "local",
        { type: "local-candidate", candidateType: "host", protocol: "udp", address: "10.0.0.4" },
      ],
      ["remote", { type: "remote-candidate", candidateType: "srflx", protocol: "udp", port: 4567 }],
    ]);
    expect(result.diagnostics.network).toEqual({
      rttMs: 42,
      packetLossPercent: null,
      transport: { protocol: "udp", route: "direct" },
    });
    expect(JSON.stringify(result.diagnostics)).not.toMatch(/10\.0\.0\.4|4567/);
  });

  it("uses remote-inbound RTT only as a fallback and leaves absent RTT unavailable", () => {
    expect(
      map([["remote", { type: "remote-inbound-rtp", kind: "audio", roundTripTime: 0.08 }]])
        .diagnostics.network.rttMs,
    ).toBe(80);
    expect(map([]).diagnostics.network.rttMs).toBeNull();
  });

  it("preserves zero jitter and distinguishes it from an unavailable field", () => {
    expect(
      map([["audio", { type: "inbound-rtp", kind: "audio", jitter: 0 }]]).diagnostics.audio
        .receiving.jitterMs,
    ).toBe(0);
    expect(
      map([["audio", { type: "inbound-rtp", kind: "audio" }]]).diagnostics.audio.receiving.jitterMs,
    ).toBeNull();
  });

  it("computes packet loss from valid counters and preserves real zero loss", () => {
    expect(
      map([["audio", { type: "inbound-rtp", kind: "audio", packetsReceived: 100, packetsLost: 0 }]])
        .diagnostics.audio.receiving.packetLossPercent,
    ).toBe(0);
    expect(
      map([["audio", { type: "inbound-rtp", kind: "audio", packetsReceived: 98, packetsLost: 2 }]])
        .diagnostics.audio.receiving.packetLossPercent,
    ).toBe(2);
    expect(
      map([["audio", { type: "inbound-rtp", kind: "audio", packetsReceived: 0, packetsLost: 0 }]])
        .diagnostics.audio.receiving.packetLossPercent,
    ).toBeNull();
  });

  it("uses a valid direct loss fraction and rejects malformed or negative counters", () => {
    expect(
      map([["remote", { type: "remote-inbound-rtp", kind: "video", fractionLost: 0.005 }]])
        .diagnostics.video.sending.packetLossPercent,
    ).toBe(0.5);
    expect(
      map([
        ["audio", { type: "inbound-rtp", kind: "audio", packetsReceived: "100", packetsLost: -1 }],
      ]).diagnostics.audio.receiving.packetLossPercent,
    ).toBeNull();
  });

  it("resolves audio and video codecs through codecId and leaves missing codecs unknown", () => {
    const result = map([
      ["audio-codec", { type: "codec", mimeType: "audio/opus" }],
      ["video-codec", { type: "codec", mimeType: "video/VP9" }],
      ["audio-send", { type: "outbound-rtp", kind: "audio", codecId: "audio-codec" }],
      ["video-receive", { type: "inbound-rtp", kind: "video", codecId: "video-codec" }],
      ["missing-codec", { type: "outbound-rtp", kind: "video", codecId: "missing" }],
    ]);
    expect(result.diagnostics.audio.sending.codec).toBe("audio/opus");
    expect(result.diagnostics.video.receiving.codec).toBe("video/VP9");
    expect(result.diagnostics.video.sending.codec).toBeNull();
  });

  it("reports bitrate as unknown for a first sample, then calculates a finite delta rate", () => {
    const first = map([
      ["send", { type: "outbound-rtp", kind: "audio", bytesSent: 100, timestamp: 1000 }],
    ]);
    expect(first.diagnostics.audio.sending.bitrateKbps).toBeNull();
    const second = map(
      [["send", { type: "outbound-rtp", kind: "audio", bytesSent: 1100, timestamp: 2000 }]],
      first.samples,
    );
    expect(second.diagnostics.audio.sending.bitrateKbps).toBe(8);
    expect(Number.isFinite(second.diagnostics.audio.sending.bitrateKbps)).toBe(true);
  });

  it("resets bitrate baselines when counters reset", () => {
    const previous = new Map<string, RtcStatsBaseline>([
      ["outbound-rtp:send", { timestampMs: 1000, bytes: 500 }],
    ]);
    const reset = map(
      [["send", { type: "outbound-rtp", kind: "audio", bytesSent: 50, timestamp: 2000 }]],
      previous,
    );
    expect(reset.diagnostics.audio.sending.bitrateKbps).toBeNull();
    expect(reset.samples.get("outbound-rtp:send")).toEqual({ timestampMs: 2000, bytes: 50 });
  });

  it("maps video resolution and FPS without turning missing values into zero", () => {
    const result = map([
      [
        "video",
        {
          type: "outbound-rtp",
          kind: "video",
          frameWidth: 1920,
          frameHeight: 1080,
          framesPerSecond: 30,
        },
      ],
    ]);
    expect(result.diagnostics.video.sending).toMatchObject({ width: 1920, height: 1080, fps: 30 });
    expect(
      map([["video", { type: "outbound-rtp", kind: "video" }]]).diagnostics.video.sending,
    ).toMatchObject({ width: null, height: null, fps: null });
    expect(
      map([["video", { type: "outbound-rtp", kind: "video", framesPerSecond: 0 }]]).diagnostics
        .video.sending.fps,
    ).toBe(0);
  });

  it.each([
    ["tcp", { type: "local-candidate", candidateType: "host", protocol: "tcp" }, "direct"],
    ["relay", { type: "local-candidate", candidateType: "relay", protocol: "udp" }, "relay"],
  ] as const)("maps %s transport without returning candidate addresses", (name, local, route) => {
    const result = map([
      ["transport", { type: "transport", selectedCandidatePairId: "pair" }],
      ["pair", { type: "candidate-pair", localCandidateId: "local", remoteCandidateId: "remote" }],
      ["local", { ...local, address: "192.168.1.25", port: 5000 }],
      [
        "remote",
        {
          type: "remote-candidate",
          candidateType: "host",
          protocol: "udp",
          address: "203.0.113.8",
        },
      ],
    ]);
    expect(result.diagnostics.network.transport).toEqual({
      protocol: name === "tcp" ? "tcp" : "udp",
      route,
    });
    expect(JSON.stringify(result.diagnostics)).not.toMatch(/192\.168\.1\.25|203\.0\.113\.8|5000/);
  });

  it("ignores malformed RTCStats entries safely", () => {
    expect(() =>
      mapRtcStatsReports([
        null,
        { forEach: "not callable" },
        new Map([
          ["null", null],
          ["invalid", { type: "inbound-rtp", kind: "audio", packetsReceived: Number.NaN }],
        ]),
      ]),
    ).not.toThrow();
    expect(
      mapRtcStatsReports([
        null,
        { forEach: "not callable" },
        new Map([
          ["null", null],
          ["invalid", { type: "inbound-rtp", kind: "audio", packetsReceived: Number.NaN }],
        ]),
      ]).diagnostics.audio.receiving.packetLossPercent,
    ).toBeNull();
  });

  it("handles unkeyed stats, duplicate IDs by timestamp, and a report whose iterator throws", () => {
    const unkeyed = new Map<unknown, unknown>([
      [1, { type: "inbound-rtp", kind: "audio", jitter: 0.007 }],
    ]);
    expect(mapRtcStatsReports([unkeyed]).diagnostics.audio.receiving.jitterMs).toBe(7);

    const newer = rtcReport([
      [
        "stream",
        { id: "stream", type: "inbound-rtp", kind: "audio", jitter: 0.002, timestamp: 2000 },
      ],
    ]);
    const older = rtcReport([
      [
        "stream",
        { id: "stream", type: "inbound-rtp", kind: "audio", jitter: 0.009, timestamp: 1000 },
      ],
    ]);
    expect(mapRtcStatsReports([newer, older]).diagnostics.audio.receiving.jitterMs).toBe(2);
    expect(
      mapRtcStatsReports([
        {
          forEach: () => {
            throw new Error("malformed report");
          },
        },
      ]).diagnostics.network.rttMs,
    ).toBeNull();
  });

  it("resolves remote-inbound kind through localId and mediaType when kind is absent", () => {
    const result = map([
      ["codec", { type: "codec", mimeType: "video/VP8" }],
      [
        "send",
        {
          type: "outbound-rtp",
          mediaType: "video",
          codecId: "codec",
          bytesSent: 100,
          timestamp: 1000,
        },
      ],
      [
        "remote",
        {
          type: "remote-inbound-rtp",
          localId: "send",
          roundTripTime: 0.06,
          fractionLost: 0.2,
          jitter: 0.01,
        },
      ],
    ]);
    expect(result.diagnostics.network.rttMs).toBe(60);
    expect(result.diagnostics.video.sending).toMatchObject({
      codec: "video/VP8",
      packetLossPercent: 20,
      jitterMs: 10,
    });
  });

  it("falls back from mixed direct loss fractions to counters and then valid per-stream fractions", () => {
    const counters = map([
      [
        "one",
        {
          type: "inbound-rtp",
          kind: "audio",
          fractionLost: 0.2,
          packetsReceived: 98,
          packetsLost: 2,
        },
      ],
      ["two", { type: "inbound-rtp", kind: "audio", packetsReceived: 99, packetsLost: 1 }],
    ]);
    expect(counters.diagnostics.audio.receiving.packetLossPercent).toBe(1.5);

    const fractions = map([
      ["one", { type: "inbound-rtp", kind: "audio", fractionLost: 0.25 }],
      ["two", { type: "inbound-rtp", kind: "audio" }],
    ]);
    expect(fractions.diagnostics.audio.receiving.packetLossPercent).toBe(25);

    const overflow = map([
      [
        "large",
        {
          type: "inbound-rtp",
          kind: "audio",
          packetsReceived: Number.MAX_VALUE,
          packetsLost: Number.MAX_VALUE,
        },
      ],
    ]);
    expect(overflow.diagnostics.audio.receiving.packetLossPercent).toBeNull();
  });

  it.each([
    [
      "non-increasing timestamps",
      { timestamp: 999, bytesSent: 200 },
      { timestampMs: 1000, bytes: 100 },
    ],
    ["reset counters", { timestamp: 2000, bytesSent: 50 }, { timestampMs: 1000, bytes: 100 }],
    [
      "overflowing rate",
      { timestamp: 2, bytesSent: Number.MAX_VALUE },
      { timestampMs: 1, bytes: 0 },
    ],
  ] as const)("keeps bitrate unavailable for %s", (_name, current, baseline) => {
    const result = map(
      [["send", { type: "outbound-rtp", kind: "audio", ...current }]],
      new Map([["outbound-rtp:send", baseline]]),
    );
    expect(result.diagnostics.audio.sending.bitrateKbps).toBeNull();
  });

  it("selects explicit/nominated candidate-pair fallbacks and keeps transport unknown safely", () => {
    const explicitlySelected = map([
      ["pair", { type: "candidate-pair", selected: true, currentRoundTripTime: 0 }],
    ]);
    expect(explicitlySelected.diagnostics.network).toEqual({
      rttMs: 0,
      packetLossPercent: null,
      transport: { protocol: null, route: null },
    });

    const nominatedRelay = map([
      ["transport", { type: "transport", selectedCandidatePairId: "missing" }],
      [
        "pair",
        {
          type: "candidate-pair",
          state: "succeeded",
          nominated: true,
          currentRoundTripTime: 0.03,
          localCandidateId: "local",
        },
      ],
      ["local", { type: "local-candidate", candidateType: "relay", relayProtocol: "tcp" }],
    ]);
    expect(nominatedRelay.diagnostics.network).toMatchObject({
      rttMs: 30,
      transport: { protocol: "tcp", route: "relay" },
    });
  });
});
