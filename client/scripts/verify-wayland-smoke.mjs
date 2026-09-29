import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
const [log, out] = process.argv.slice(2);
const text = readFileSync(log, "utf8");
const match = text.match(/ORBITCHAT_PACKAGE_INPUT_READY (\{[^\n]+\})/);
assert.ok(match, "Installed application must reach isolated packaged input readiness");
const ready = JSON.parse(match[1]);
assert.equal(ready.packaged, true);
assert.equal(ready.hidden, false);
assert.equal(ready.sandbox, true);
assert.equal(ready.contextIsolation, true);
assert.equal(ready.nodeIntegration, false);
assert.equal(ready.webSecurity, true);
assert.equal(ready.testMode, false);
// ready-to-show can occur after the diagnostic marker. Mapping is independently
// required by the compositor tree assertion, never inferred from this snapshot.
assert.match(text, /wl_compositor/);
assert.match(text, /xdg_surface/);
writeFileSync(
  `${out}/wayland-startup.json`,
  JSON.stringify(
    { ...ready, backend: "NATIVE WAYLAND", protocol: ["wl_compositor", "xdg_surface"] },
    null,
    2,
  ),
);
