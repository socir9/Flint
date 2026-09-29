import { useEffect, useState } from "react";
import { useServices } from "../../services/context";
import {
  emptyRtcConnectionDiagnostics,
  readVideoCapabilities,
  type MediaDiagnostics,
} from "../../services/livekit/media-capabilities";

export function MediaDiagnosticsPanel() {
  const services = useServices();
  const [diagnostics, setDiagnostics] = useState<MediaDiagnostics | null>(null);
  const [callSnapshot, setCallSnapshot] = useState(() => services.calls.getSnapshot());
  const [error, setError] = useState(false);

  useEffect(() => {
    return services.calls.subscribe(setCallSnapshot);
  }, [services.calls]);

  useEffect(() => {
    let disposed = false;
    void services.platform
      .getGpuDiagnostics?.()
      .then((gpu) => {
        if (!disposed)
          setDiagnostics({
            ...readVideoCapabilities(gpu.videoEncode),
            ...emptyRtcConnectionDiagnostics(),
            gpu,
            negotiated: [],
            hardwareEncoding: "unknown",
          });
      })
      .catch(() => {
        if (!disposed) setError(true);
      });
    return () => {
      disposed = true;
    };
  }, [services]);

  const callActive = callSnapshot.status === "connected" || callSnapshot.status === "reconnecting";
  const visibleDiagnostics = callActive
    ? diagnostics
    : diagnostics
      ? { ...diagnostics, ...emptyRtcConnectionDiagnostics(), negotiated: [] }
      : null;
  useEffect(() => {
    if (!callActive) return;

    let active = true;
    let reading = false;
    async function refresh() {
      if (!active || reading) return;
      reading = true;
      try {
        const result = await services.calls.getDiagnostics?.();
        if (active && result) {
          setDiagnostics(result);
          setError(false);
        }
      } catch {
        if (active) setError(true);
      } finally {
        reading = false;
      }
    }

    void refresh();
    const interval = window.setInterval(() => void refresh(), 1500);
    return () => {
      active = false;
      window.clearInterval(interval);
    };
  }, [callActive, services.calls]);

  const formatMetric = (value: number | null, unit: string) =>
    value === null
      ? "Unavailable"
      : `${Number.isInteger(value) ? value : value.toFixed(1)} ${unit}`;
  const formatPercent = (value: number | null) =>
    value === null ? "Unavailable" : `${Number.isInteger(value) ? value : value.toFixed(1)}%`;
  const formatBitrate = (value: number | null) =>
    value === null
      ? "Unavailable"
      : value >= 1000
        ? `${(value / 1000).toFixed(1)} Mbps`
        : `${Math.round(value)} kbps`;
  const formatFlow = (flow: { codec: string | null; bitrateKbps: number | null }) =>
    `${flow.codec ?? "Unavailable"} · ${formatBitrate(flow.bitrateKbps)}`;
  const transport = visibleDiagnostics?.network.transport;

  return (
    <section aria-label="Media diagnostics" className="settings-section">
      <h3>Connection quality</h3>
      <p>{callActive ? "Live call diagnostics" : "Join a call to view connection diagnostics."}</p>
      <h4>Connection</h4>
      <dl>
        <dt>Round-trip time</dt>
        <dd>{formatMetric(visibleDiagnostics?.network.rttMs ?? null, "ms")}</dd>
        <dt>Network packet loss</dt>
        <dd>{formatPercent(visibleDiagnostics?.network.packetLossPercent ?? null)}</dd>
      </dl>
      <h4>Audio</h4>
      <dl>
        <dt>Audio send</dt>
        <dd>{visibleDiagnostics ? formatFlow(visibleDiagnostics.audio.sending) : "Unavailable"}</dd>
        <dt>Audio receiving</dt>
        <dd>
          {visibleDiagnostics ? formatFlow(visibleDiagnostics.audio.receiving) : "Unavailable"}
        </dd>
        <dt>Audio send packet loss</dt>
        <dd>{formatPercent(visibleDiagnostics?.audio.sending.packetLossPercent ?? null)}</dd>
        <dt>Audio receiving packet loss</dt>
        <dd>{formatPercent(visibleDiagnostics?.audio.receiving.packetLossPercent ?? null)}</dd>
        <dt>Audio send jitter</dt>
        <dd>{formatMetric(visibleDiagnostics?.audio.sending.jitterMs ?? null, "ms")}</dd>
        <dt>Audio receiving jitter</dt>
        <dd>{formatMetric(visibleDiagnostics?.audio.receiving.jitterMs ?? null, "ms")}</dd>
      </dl>
      <h4>Video</h4>
      <dl>
        <dt>Video send</dt>
        <dd>{visibleDiagnostics ? formatFlow(visibleDiagnostics.video.sending) : "Unavailable"}</dd>
        <dt>Video receiving</dt>
        <dd>
          {visibleDiagnostics ? formatFlow(visibleDiagnostics.video.receiving) : "Unavailable"}
        </dd>
        <dt>Video send packet loss</dt>
        <dd>{formatPercent(visibleDiagnostics?.video.sending.packetLossPercent ?? null)}</dd>
        <dt>Video receiving packet loss</dt>
        <dd>{formatPercent(visibleDiagnostics?.video.receiving.packetLossPercent ?? null)}</dd>
        <dt>Video send jitter</dt>
        <dd>{formatMetric(visibleDiagnostics?.video.sending.jitterMs ?? null, "ms")}</dd>
        <dt>Video receiving jitter</dt>
        <dd>{formatMetric(visibleDiagnostics?.video.receiving.jitterMs ?? null, "ms")}</dd>
        <dt>Video send resolution</dt>
        <dd>
          {visibleDiagnostics &&
          visibleDiagnostics.video.sending.width !== null &&
          visibleDiagnostics.video.sending.height !== null
            ? `${visibleDiagnostics.video.sending.width} × ${visibleDiagnostics.video.sending.height}`
            : "Unavailable"}
        </dd>
        <dt>Video receiving resolution</dt>
        <dd>
          {visibleDiagnostics &&
          visibleDiagnostics.video.receiving.width !== null &&
          visibleDiagnostics.video.receiving.height !== null
            ? `${visibleDiagnostics.video.receiving.width} × ${visibleDiagnostics.video.receiving.height}`
            : "Unavailable"}
        </dd>
        <dt>Video send FPS</dt>
        <dd>{formatMetric(visibleDiagnostics?.video.sending.fps ?? null, "FPS")}</dd>
        <dt>Video receiving FPS</dt>
        <dd>{formatMetric(visibleDiagnostics?.video.receiving.fps ?? null, "FPS")}</dd>
      </dl>
      <h4>Transport</h4>
      <dl>
        <dt>Connection path</dt>
        <dd>
          {transport
            ? [transport.protocol?.toUpperCase(), transport.route].filter(Boolean).join(" · ") ||
              "Unavailable"
            : "Unavailable"}
        </dd>
      </dl>
      <h4>Capabilities</h4>
      <dl>
        <dt>GPU</dt>
        <dd>
          {visibleDiagnostics?.gpu?.devices.map((device) => device.name).join(", ") ||
            "Unavailable"}
        </dd>
        <dt>GPU video encoding</dt>
        <dd>{visibleDiagnostics?.gpu?.videoEncode ?? "Unavailable"}</dd>
        <dt>GPU video decoding</dt>
        <dd>{visibleDiagnostics?.gpu?.videoDecode ?? "Unavailable"}</dd>
        <dt>Runtime codecs</dt>
        <dd>{visibleDiagnostics?.supported.join(", ") || "Unavailable"}</dd>
        <dt>Preferred codec</dt>
        <dd>{visibleDiagnostics?.preferred ?? "Unavailable"}</dd>
        <dt>Negotiated video codecs</dt>
        <dd>
          {visibleDiagnostics?.negotiated
            .map((track) => `${track.source}: ${track.codec}`)
            .join(", ") || "Unavailable"}
        </dd>
        <dt>Hardware encoding confirmation</dt>
        <dd>
          Unavailable. Codec support does not confirm the active hardware encoding or decoding path.
        </dd>
      </dl>
      <p>{visibleDiagnostics?.fallbackReason}</p>
      {error && (
        <p role="status">
          Connection diagnostics are temporarily unavailable. The call can continue.
        </p>
      )}
    </section>
  );
}
