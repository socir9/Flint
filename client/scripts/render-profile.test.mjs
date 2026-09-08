import { test } from "node:test";
import assert from "node:assert/strict";
import { renderArguments, assertRenderProfile } from "./render-profile.mjs";
test("packaged software launch explicitly disables GPU and verifies runtime status", () => {
  assert.deepEqual(renderArguments("software"), ["--disable-gpu"]);
  assert.doesNotThrow(() =>
    assertRenderProfile("software", {
      gpuDisabled: true,
      features: { gpu_compositing: "disabled_software" },
    }),
  );
  assert.throws(() =>
    assertRenderProfile("software", {
      gpuDisabled: false,
      features: { gpu_compositing: "enabled" },
    }),
  );
});
test("GPU gate rejects software fallback, missing diagnostics and vendor-only claims", () => {
  for (const diagnostics of [
    undefined,
    { renderer: "NVIDIA" },
    {
      gpuDisabled: false,
      features: { gpu_compositing: "enabled", webgl: "enabled" },
      renderer: "ANGLE SwiftShader",
    },
  ])
    assert.throws(() => assertRenderProfile("gpu", diagnostics));
});
test("GPU gate accepts only explicit runtime hardware capabilities (fixture, not GPU execution)", () => {
  assert.doesNotThrow(() =>
    assertRenderProfile("gpu", {
      gpuDisabled: false,
      features: { gpu_compositing: "enabled", webgl: "enabled" },
      renderer: "ANGLE hardware driver",
    }),
  );
});
test("unknown rendering profile is rejected", () =>
  assert.throws(() => renderArguments("imaginary")));
