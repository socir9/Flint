import { act, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { MediaDiagnosticsPanel } from "../../src/renderer/features/settings/MediaDiagnosticsPanel";
import type { CallSnapshot } from "../../src/renderer/domain/models";
import {
  emptyRtcConnectionDiagnostics,
  selectVideoCodec,
  type MediaDiagnostics,
} from "../../src/renderer/services/livekit/media-capabilities";
import { createMockServices, ServiceProvider } from "../../src/renderer/services/context";

function diagnostics(): MediaDiagnostics {
  return {
    ...selectVideoCodec([]),
    ...emptyRtcConnectionDiagnostics(),
    gpu: null,
    negotiated: [],
    hardwareEncoding: "unknown",
  };
}

afterEach(() => vi.useRealTimers());

describe("media diagnostics panel", () => {
  it("renders unavailable metrics differently from genuine zero values", async () => {
    const services = createMockServices();
    const sample = diagnostics();
    sample.network.rttMs = null;
    sample.audio.receiving.jitterMs = 0;
    sample.audio.receiving.packetLossPercent = 0;
    const getDiagnostics = vi.fn(async () => sample);
    Object.assign(services.calls, { getDiagnostics });
    await services.calls.join("synthetic-room");

    render(
      <ServiceProvider value={services}>
        <MediaDiagnosticsPanel />
      </ServiceProvider>,
    );
    await act(async () => undefined);

    expect(screen.getByText("Round-trip time").nextElementSibling?.textContent).toBe("Unavailable");
    expect(screen.getByText("Audio receiving").nextElementSibling?.textContent).toBe(
      "Unavailable · Unavailable",
    );
    expect(screen.getByText("0 ms")).toBeVisible();
    expect(screen.getByText("0%")).toBeVisible();
  });

  it("polls only during an active call, prevents overlap, and cleans up on unmount or leave", async () => {
    vi.useFakeTimers();
    const services = createMockServices();
    const sample = diagnostics();
    let resolveFirst: (value: MediaDiagnostics) => void = () => undefined;
    const first = new Promise<MediaDiagnostics>((resolve) => {
      resolveFirst = resolve;
    });
    const getDiagnostics = vi.fn().mockReturnValueOnce(first).mockResolvedValue(sample);
    Object.assign(services.calls, { getDiagnostics });
    let snapshot = services.calls.getSnapshot();
    const listeners = new Set<(value: CallSnapshot) => void>();
    Object.assign(services.calls, {
      getSnapshot: () => snapshot,
      subscribe: (listener: (value: CallSnapshot) => void) => {
        listeners.add(listener);
        listener(snapshot);
        return () => listeners.delete(listener);
      },
    });
    const setCallStatus = (status: CallSnapshot["status"]) => {
      snapshot = { ...snapshot, status };
      listeners.forEach((listener) => listener(snapshot));
    };

    const inactive = render(
      <ServiceProvider value={services}>
        <MediaDiagnosticsPanel />
      </ServiceProvider>,
    );
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3000);
    });
    expect(getDiagnostics).not.toHaveBeenCalled();
    inactive.unmount();

    act(() => setCallStatus("connected"));
    const active = render(
      <ServiceProvider value={services}>
        <MediaDiagnosticsPanel />
      </ServiceProvider>,
    );
    expect(getDiagnostics).toHaveBeenCalledOnce();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3000);
    });
    expect(getDiagnostics).toHaveBeenCalledOnce();

    await act(async () => {
      resolveFirst(sample);
      await first;
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1500);
    });
    expect(getDiagnostics).toHaveBeenCalledTimes(2);

    act(() => setCallStatus("idle"));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3000);
    });
    expect(getDiagnostics).toHaveBeenCalledTimes(2);
    active.unmount();
  });
});
