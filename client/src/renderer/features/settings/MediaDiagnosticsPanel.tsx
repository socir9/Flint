import { useEffect, useState } from "react";
import { useServices } from "../../services/context";
import {
  readVideoCapabilities,
  type MediaDiagnostics,
} from "../../services/livekit/media-capabilities";

export function MediaDiagnosticsPanel() {
  const services = useServices();
  const [diagnostics, setDiagnostics] = useState<MediaDiagnostics | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState(false);
  useEffect(() => {
    let disposed = false;
    void services.platform
      .getGpuDiagnostics?.()
      .then((gpu) => {
        if (!disposed)
          setDiagnostics({
            ...readVideoCapabilities(gpu.videoEncode),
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
  async function refresh() {
    setLoading(true);
    setError(false);
    let timer: ReturnType<typeof setTimeout> | undefined;
    try {
      const result = await Promise.race([
        services.calls.getDiagnostics?.() ?? Promise.resolve(null),
        new Promise<never>((_, reject) => {
          timer = setTimeout(() => reject(new Error("Diagnostics timed out")), 3000);
        }),
      ]);
      if (result) setDiagnostics(result);
    } catch {
      setError(true);
    } finally {
      clearTimeout(timer);
      setLoading(false);
    }
  }
  return (
    <section aria-label="Media diagnostics" className="settings-section">
      <h3>Media diagnostics</h3>
      <dl>
        <dt>GPU</dt>
        <dd>{diagnostics?.gpu?.devices.map((device) => device.name).join(", ") || "Unknown"}</dd>
        <dt>GPU video encoding available</dt>
        <dd>{diagnostics?.gpu?.videoEncode ?? "unknown"}</dd>
        <dt>GPU video decoding available</dt>
        <dd>{diagnostics?.gpu?.videoDecode ?? "unknown"}</dd>
        <dt>Runtime codecs</dt>
        <dd>{diagnostics?.supported.join(", ") || "Unknown"}</dd>
        <dt>Preferred codec</dt>
        <dd>{diagnostics?.preferred ?? "LiveKit default"}</dd>
        <dt>Negotiated sending codecs</dt>
        <dd>
          {diagnostics?.negotiated
            .map((track) => `${track.source}: ${track.codec} (${track.encoderImplementation})`)
            .join(", ") || "No active video statistics"}
        </dd>
        <dt>Hardware encoder / decoder confirmed</dt>
        <dd>
          Unknown — feature availability and codec support do not establish the active hardware
          path.
        </dd>
      </dl>
      <p>{diagnostics?.fallbackReason}</p>
      <button
        type="button"
        className="button button--quiet"
        disabled={loading}
        onClick={() => void refresh()}
      >
        {loading ? "Reading…" : "Refresh active call diagnostics"}
      </button>
      {error && (
        <p role="status">
          Media diagnostics are temporarily unavailable. Calls can still use compatible defaults.
        </p>
      )}
    </section>
  );
}
