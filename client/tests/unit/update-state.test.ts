import { describe, expect, it } from "vitest";

import { updateStateSchema, type UpdateState } from "../../src/shared/update";

const state: UpdateState = {
  status: "ready-to-apply",
  currentVersion: "0.1.0-rc.0",
  availableVersion: "0.1.0-rc.1",
  distribution: "windows-nsis",
  lastCheckedAt: "2026-09-29T12:00:00.000Z",
  size: 1200,
  applyAction: "restart-and-install",
  instruction: "OrbitChat will close and install the verified update.",
};

describe("updater state contract", () => {
  it("accepts the explicit ready-to-apply state", () => {
    expect(updateStateSchema.parse(state)).toEqual(state);
  });

  it("rejects contradictory, unbounded, or renderer-supplied command fields", () => {
    expect(() => updateStateSchema.parse({ ...state, status: "downloading" })).toThrow();
    expect(() => updateStateSchema.parse({ ...state, progressPercent: 101 })).toThrow();
    expect(() => updateStateSchema.parse({ ...state, path: "C:\\arbitrary.exe" })).toThrow();
    expect(() => updateStateSchema.parse({ ...state, command: "sudo pacman -U" })).toThrow();
  });
});
