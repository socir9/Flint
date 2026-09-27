import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { sanitizeCameraEvidence, selectCameraResultPath } from "./camera-evidence.mjs";

const resultPath =
  "./camera-devices-real-camera-a45f8-participant-in-the-same-room-camera-guest/camera-actual-app.json";

function sample() {
  const frame = {
    centerRGB: [221, 34, 21],
    meanRGB: [201, 35, 23],
    fingerprint: "a".repeat(64),
    width: 640,
    height: 480,
    videoFrames: 42,
    streamOrdinal: 2,
    tracks: [{ state: "live", muted: false }],
  };
  const sender = {
    connected: 1,
    publications: 1,
    packets: 42,
    liveVideoSenders: 1,
    tracks: [{ state: "live", deviceId: "secret-device-id" }],
  };
  return {
    result: "PASS",
    platform: "linux",
    fixture: "QEMU TCG vivid A/B",
    cameras: [1, 2].map(() => ({
      id: "secret-device-id",
      label: "secret-label",
      settingsId: "secret-device-id",
      centerRGB: [221, 34, 21],
    })),
    red: { remote: frame, sender },
    green: { remote: frame, sender },
    removal: { cameraAAvailable: true, cameraBAbsent: true, remote: frame, sender },
    removalDiagnostics: {
      stage: "complete",
      disconnectSucceeded: true,
      nodePresentBefore: true,
      driverBoundBefore: true,
      nodePresentAfter: true,
      driverBoundAfter: true,
      cameraAEnumerated: true,
      cameraBEnumerated: false,
      deviceChangeEvents: 1,
      uiCameraA: true,
      uiCameraB: false,
      remoteRGB: [221, 34, 21],
      remoteTracks: [{ state: "live", muted: false }],
      oldTrackStates: ["ended"],
      activeCameraA: true,
      activeCameraB: false,
      fallbackPollCount: 3,
      fallbackMissingFrames: 1,
      fallbackLastRGB: [221, 34, 21],
      fallbackLastFrames: 42,
      fallbackElapsedMs: 2700,
      fallbackFinallyElapsedMs: 2725,
    },
  };
}

test("export accepts only one expected guest camera-result path", () => {
  assert.equal(selectCameraResultPath(`${resultPath}\n`), resultPath);
  for (const paths of [
    "",
    `${resultPath}\n${resultPath}`,
    "./profile/camera-actual-app.json",
    "./camera-devices-../camera-actual-app.json",
    `${resultPath}\n./other/camera-actual-app.json`,
    `${resultPath};cat /etc/passwd`,
    `../${resultPath}`,
  ]) {
    assert.throws(() => selectCameraResultPath(paths), /path is missing, duplicated or unexpected/);
  }
});

test("export retains frame and sender metrics but never serializes opaque device fields", () => {
  const result = sanitizeCameraEvidence(JSON.stringify(sample()), 0);
  assert.equal(result.red.sender, undefined);
  assert.deepEqual(result.red.centerRGB, [221, 34, 21]);
  assert.equal(result.green.packets, 42);
  assert.equal(result.removal.cameraBAbsent, true);
  assert.equal(result.removal.liveVideoSenders, 1);
  assert.equal(result.removal.videoFrames, 42);
  assert.equal(result.removal.streamOrdinal, 2);
  assert.equal(result.cameras.length, 2);
  assert.equal(result.removalDiagnostics.deviceChangeEvents, 1);
  assert.deepEqual(result.removalDiagnostics.oldTrackStates, ["ended"]);
  assert.equal(result.removalDiagnostics.fallbackPollCount, 3);
  assert.equal(result.removalDiagnostics.fallbackMissingFrames, 1);
  assert.doesNotMatch(JSON.stringify(result), /secret-|fingerprint|deviceId|password|cookie/);
});

test("unexpected fields and invalid metrics fail closed", () => {
  for (const change of [
    (value) => {
      value.storageState = { cookies: ["secret"] };
    },
    (value) => {
      value.red.remote.cookies = "secret";
    },
    (value) => {
      value.removal.rawTrace = "secret";
    },
    (value) => {
      value.removalDiagnostics.deviceIds = ["secret-device-id"];
    },
    (value) => {
      value.removalDiagnostics.stage = "secret-stage";
    },
    (value) => {
      value.removalDiagnostics.remoteTracks = [{ state: "live", muted: false, label: "secret" }];
    },
    (value) => {
      value.removalDiagnostics.remoteRGB = [255, -1, 20];
    },
    (value) => {
      value.removalDiagnostics.fallbackLastFrames = -1;
    },
    (value) => {
      value.removal.remote.streamOrdinal = -1;
    },
    (value) => {
      value.removal.cameraBAbsent = false;
    },
    (value) => {
      value.red.sender.packets = -1;
    },
    (value) => {
      value.green.remote.centerRGB = [256, 1, 2];
    },
    (value) => {
      value.result = "FAIL";
    },
    (value) => {
      delete value.green;
    },
    (value) => {
      delete value.removal;
    },
  ]) {
    const value = sample();
    change(value);
    assert.throws(() => sanitizeCameraEvidence(JSON.stringify(value), 0));
  }
  assert.throws(() => sanitizeCameraEvidence('{ "password": "secret",', 0), /not JSON/);
  const failed = sample();
  failed.result = "FAIL";
  delete failed.green;
  assert.equal(sanitizeCameraEvidence(JSON.stringify(failed), 1).red.packets, 42);
});

test("runner cannot archive profiles or persist raw Playwright output", () => {
  const runner = readFileSync(new URL("./run-camera-e2e.mjs", import.meta.url), "utf8");
  assert.doesNotMatch(
    runner,
    /tar -cz -C .*camera-e2e|guest-test\.log|writeFile\([^)]*result\.(stdout|stderr)/,
  );
  assert.match(runner, /ORBITCHAT_CAMERA_OUTPUT_DIR=\$\{guestOutputDir\}/);
  assert.match(runner, /sanitizeCameraEvidence\(content, records\.cameraExitCode\)/);
});
