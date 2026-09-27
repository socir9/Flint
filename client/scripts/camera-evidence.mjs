function object(value, keys) {
  if (
    !value ||
    typeof value !== "object" ||
    Array.isArray(value) ||
    Object.keys(value).some((key) => !keys.includes(key))
  )
    throw new Error("Unexpected camera evidence shape");
  return value;
}

function count(value) {
  if (!Number.isSafeInteger(value) || value < 0) throw new Error("Invalid camera metric");
  return value;
}

function rgb(value) {
  if (
    !Array.isArray(value) ||
    value.length !== 3 ||
    value.some((channel) => !Number.isInteger(channel) || channel < 0 || channel > 255)
  )
    throw new Error("Invalid camera color metric");
  return value;
}

export function selectCameraResultPath(list) {
  const paths = list.replace(/\n$/, "").split("\n");
  if (
    paths.length !== 1 ||
    !/^\.\/camera-devices-[a-z0-9-]+-camera-guest\/camera-actual-app\.json$/.test(paths[0])
  )
    throw new Error("Camera evidence path is missing, duplicated or unexpected");
  return paths[0];
}

export function sanitizeCameraEvidence(content, exitCode) {
  let source;
  try {
    source = JSON.parse(content);
  } catch {
    throw new Error("Camera evidence is not JSON");
  }
  object(source, [
    "result",
    "platform",
    "fixture",
    "cameras",
    "red",
    "green",
    "removal",
    "removalDiagnostics",
  ]);
  if (
    !["PASS", "FAIL"].includes(source.result) ||
    source.platform !== "linux" ||
    source.fixture !== "QEMU TCG vivid A/B" ||
    (exitCode === 0 &&
      (source.result !== "PASS" || !source.red || !source.green || !source.removal))
  )
    throw new Error("Camera evidence is inconsistent with test exit");
  const metrics = { platform: "linux", fixture: "QEMU TCG vivid A/B" };
  if (source.cameras !== undefined) {
    if (!Array.isArray(source.cameras) || source.cameras.length > 8)
      throw new Error("Invalid camera list");
    metrics.cameras = source.cameras.map((camera) => {
      object(camera, ["id", "label", "centerRGB", "settingsId"]);
      if (
        typeof camera.id !== "string" ||
        typeof camera.label !== "string" ||
        typeof camera.settingsId !== "string"
      )
        throw new Error("Invalid camera device");
      return { centerRGB: rgb(camera.centerRGB) };
    });
  }
  if (exitCode === 0 && (metrics.cameras?.length ?? 0) < 2)
    throw new Error("Missing camera evidence");
  if (source.removalDiagnostics !== undefined) {
    const diagnostic = object(source.removalDiagnostics, [
      "stage",
      "disconnectSucceeded",
      "nodePresentBefore",
      "driverBoundBefore",
      "nodePresentAfter",
      "driverBoundAfter",
      "cameraAEnumerated",
      "cameraBEnumerated",
      "deviceChangeEvents",
      "uiCameraA",
      "uiCameraB",
      "remoteRGB",
      "remoteTracks",
      "oldTrackStates",
      "activeCameraA",
      "activeCameraB",
      "fallbackPollCount",
      "fallbackMissingFrames",
      "fallbackLastRGB",
      "fallbackLastFrames",
      "fallbackElapsedMs",
      "fallbackFinallyElapsedMs",
    ]);
    if (
      ![
        "disconnect",
        "enumeration",
        "remote-fallback",
        "ui-fallback",
        "post-fallback",
        "complete",
      ].includes(diagnostic.stage) ||
      !["disconnectSucceeded", "nodePresentBefore", "driverBoundBefore"].every(
        (key) => typeof diagnostic[key] === "boolean",
      ) ||
      ![
        "nodePresentAfter",
        "driverBoundAfter",
        "cameraAEnumerated",
        "cameraBEnumerated",
        "uiCameraA",
        "uiCameraB",
        "activeCameraA",
        "activeCameraB",
      ].every((key) => diagnostic[key] === undefined || typeof diagnostic[key] === "boolean") ||
      (diagnostic.deviceChangeEvents !== undefined &&
        (!Number.isSafeInteger(diagnostic.deviceChangeEvents) ||
          diagnostic.deviceChangeEvents < 0 ||
          diagnostic.deviceChangeEvents > 10000)) ||
      [
        "fallbackPollCount",
        "fallbackMissingFrames",
        "fallbackLastFrames",
        "fallbackElapsedMs",
        "fallbackFinallyElapsedMs",
      ].some((key) => diagnostic[key] !== undefined && count(diagnostic[key]) > 1_000_000) ||
      (diagnostic.oldTrackStates !== undefined &&
        (!Array.isArray(diagnostic.oldTrackStates) ||
          diagnostic.oldTrackStates.length > 8 ||
          diagnostic.oldTrackStates.some((state) => !["live", "ended"].includes(state)))) ||
      (diagnostic.remoteTracks !== undefined &&
        (!Array.isArray(diagnostic.remoteTracks) ||
          diagnostic.remoteTracks.length > 8 ||
          diagnostic.remoteTracks.some((track) => {
            object(track, ["state", "muted"]);
            return !["live", "ended"].includes(track.state) || typeof track.muted !== "boolean";
          })))
    )
      throw new Error("Invalid camera removal diagnostics");
    metrics.removalDiagnostics = {
      ...diagnostic,
      ...(diagnostic.remoteRGB === undefined ? {} : { remoteRGB: rgb(diagnostic.remoteRGB) }),
      ...(diagnostic.fallbackLastRGB === undefined
        ? {}
        : { fallbackLastRGB: rgb(diagnostic.fallbackLastRGB) }),
    };
  }
  for (const color of ["red", "green", "removal"]) {
    if (source[color] === undefined) continue;
    const section = object(
      source[color],
      color === "removal"
        ? ["cameraAAvailable", "cameraBAbsent", "remote", "sender"]
        : ["remote", "sender"],
    );
    if (
      color === "removal" &&
      (section.cameraAAvailable !== true || section.cameraBAbsent !== true)
    )
      throw new Error("Camera removal not observed");
    const frame = object(section.remote, [
      "centerRGB",
      "meanRGB",
      "fingerprint",
      "width",
      "height",
      "videoFrames",
      "streamOrdinal",
      "tracks",
    ]);
    const sender = object(section.sender, [
      "connected",
      "publications",
      "packets",
      "liveVideoSenders",
      "tracks",
    ]);
    if (
      !/^[a-f0-9]{64}$/.test(frame.fingerprint) ||
      !Array.isArray(frame.tracks) ||
      frame.tracks.some((track) => {
        object(track, ["state", "muted"]);
        return !["live", "ended"].includes(track.state) || typeof track.muted !== "boolean";
      }) ||
      !Array.isArray(sender.tracks) ||
      sender.tracks.some((track) => {
        object(track, ["state", "deviceId"]);
        return (
          !["live", "ended"].includes(track.state) ||
          (track.deviceId !== null && typeof track.deviceId !== "string")
        );
      })
    )
      throw new Error("Invalid camera track evidence");
    metrics[color] = {
      ...(color === "removal" ? { cameraAAvailable: true, cameraBAbsent: true } : {}),
      centerRGB: rgb(frame.centerRGB),
      meanRGB: rgb(frame.meanRGB),
      width: count(frame.width),
      height: count(frame.height),
      videoFrames: count(frame.videoFrames),
      streamOrdinal: count(frame.streamOrdinal),
      connected: count(sender.connected),
      publications: count(sender.publications),
      packets: count(sender.packets),
      liveVideoSenders: count(sender.liveVideoSenders),
      tracks: frame.tracks.map((track) => ({ state: track.state, muted: track.muted })),
    };
  }
  return metrics;
}
