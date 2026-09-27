import { execFileSync } from "node:child_process";
import { closeSync, existsSync, openSync } from "node:fs";
import { writeFile } from "node:fs/promises";
import path from "node:path";
import {
  _electron as electron,
  expect,
  test,
  type ElectronApplication,
  type Page,
  type TestInfo,
} from "@playwright/test";

const root = path.resolve(import.meta.dirname, "../../..");
const password = "Orbit synthetic account password";
type Client = { app: ElectronApplication; page: Page };

async function launch(label: string, info: TestInfo): Promise<Client> {
  const app = await electron.launch({
    cwd: root,
    chromiumSandbox: true,
    args: [
      ".",
      `--user-data-dir=${info.outputPath(`${label}-user-data`)}`,
      ...(process.env.ORBITCHAT_E2E_MEDIA_SPKI
        ? [`--ignore-certificate-errors-spki-list=${process.env.ORBITCHAT_E2E_MEDIA_SPKI}`]
        : []),
      "--host-resolver-rules=MAP media.orbitchat.example 10.0.2.2",
      "--use-fake-ui-for-media-stream",
    ],
    env: {
      ...process.env,
      CI: "1",
      ELECTRON_TEST_MODE: "0",
      PLAYWRIGHT_HTML_OPEN: "never",
      ORBITCHAT_RENDERER_URL: "http://127.0.0.1:5174",
    },
  });
  const page = await app.firstWindow();
  const profile = await app.evaluate(({ app }) => app.getPath("userData"));
  expect(profile).toBe(info.outputPath(`${label}-user-data`));
  await page.waitForLoadState("domcontentloaded");
  return { app, page };
}

async function register(page: Page, username: string, name: string) {
  await page.getByRole("button", { name: "Create account", exact: true }).click();
  await page.getByLabel("Display name").fill(name);
  await page.getByLabel("Username", { exact: true }).fill(username);
  await page.locator('input[name="password"]').fill(password);
  await page.locator(".auth-submit").click();
  await expect(page.getByRole("heading", { name: /All friends/ })).toBeVisible();
}

async function probeCameras(page: Page) {
  return page.evaluate(async () => {
    const cameras = (await navigator.mediaDevices.enumerateDevices()).filter(
      (device) => device.kind === "videoinput",
    );
    const results = [];
    for (const camera of cameras) {
      const stream = await navigator.mediaDevices.getUserMedia({
        video: { deviceId: { exact: camera.deviceId } },
        audio: false,
      });
      try {
        const video = document.createElement("video");
        video.muted = true;
        video.srcObject = stream;
        await video.play();
        await new Promise<void>((resolve) => video.requestVideoFrameCallback(() => resolve()));
        const canvas = document.createElement("canvas");
        canvas.width = canvas.height = 16;
        const context = canvas.getContext("2d", { willReadFrequently: true });
        if (!context) throw new Error("Camera canvas unavailable");
        context.drawImage(video, 0, 0, 16, 16);
        results.push({
          id: camera.deviceId,
          label: camera.label,
          centerRGB: Array.from(context.getImageData(8, 8, 1, 1).data.slice(0, 3)),
          settingsId: stream.getVideoTracks()[0]?.getSettings().deviceId,
        });
      } finally {
        stream.getTracks().forEach((track) => track.stop());
      }
    }
    return results;
  });
}

async function cameraFrame(page: Page, name: string) {
  return page.evaluate(async (participantName) => {
    const video = Array.from(
      document.querySelectorAll<HTMLVideoElement>(".participant-tile video"),
    ).find((element) =>
      element.closest("article")?.getAttribute("aria-label")?.startsWith(participantName),
    );
    if (!video || !video.videoWidth || !video.videoHeight)
      throw new Error("Remote camera has no frame");
    const stream = video.srcObject;
    if (!(stream instanceof MediaStream)) throw new Error("Remote camera has no stream");
    const observed = window as typeof window & {
      __cameraRemoteStreams?: WeakMap<MediaStream, number>;
      __cameraRemoteStreamCount?: number;
    };
    observed.__cameraRemoteStreams ??= new WeakMap();
    let streamOrdinal = observed.__cameraRemoteStreams.get(stream);
    if (!streamOrdinal) {
      streamOrdinal = (observed.__cameraRemoteStreamCount ?? 0) + 1;
      observed.__cameraRemoteStreamCount = streamOrdinal;
      observed.__cameraRemoteStreams.set(stream, streamOrdinal);
    }
    const tracks = stream.getVideoTracks();
    const canvas = document.createElement("canvas");
    canvas.width = 64;
    canvas.height = 48;
    const context = canvas.getContext("2d", { willReadFrequently: true });
    if (!context) throw new Error("Canvas unavailable");
    context.drawImage(video, 0, 0, canvas.width, canvas.height);
    const pixels = context.getImageData(0, 0, canvas.width, canvas.height).data;
    const totals = [0, 0, 0];
    for (let offset = 0; offset < pixels.length; offset += 4)
      for (let channel = 0; channel < 3; channel++) totals[channel]! += pixels[offset + channel]!;
    const digest = await crypto.subtle.digest("SHA-256", pixels);
    return {
      centerRGB: Array.from(
        pixels.slice((24 * canvas.width + 32) * 4, (24 * canvas.width + 32) * 4 + 3),
      ),
      meanRGB: totals.map((total) => Math.round(total / (canvas.width * canvas.height))),
      fingerprint: Array.from(new Uint8Array(digest), (byte) =>
        byte.toString(16).padStart(2, "0"),
      ).join(""),
      width: video.videoWidth,
      height: video.videoHeight,
      videoFrames: video.getVideoPlaybackQuality().totalVideoFrames,
      streamOrdinal,
      tracks: tracks.map((track) => ({ state: track.readyState, muted: track.muted })),
    };
  }, name);
}

async function senderState(page: Page) {
  return page.evaluate(async () => {
    const peers =
      (window as typeof window & { __cameraPeers?: RTCPeerConnection[] }).__cameraPeers ?? [];
    const connected = peers.filter((peer) => peer.connectionState === "connected");
    let publications = 0;
    let packets = 0;
    for (const peer of connected) {
      for (const sender of peer.getSenders()) {
        if (sender.track?.kind !== "video" || sender.track.readyState !== "live") continue;
        let hasVideoRtp = false;
        const stats = await sender.getStats();
        stats.forEach((entry: Record<string, unknown>) => {
          if (entry.type === "outbound-rtp" && (entry.kind ?? entry.mediaType) === "video") {
            hasVideoRtp = true;
            packets += Number(entry.packetsSent ?? 0);
          }
        });
        if (hasVideoRtp) publications++;
      }
    }
    return {
      connected: connected.length,
      publications,
      packets,
      liveVideoSenders: peers
        .flatMap((peer) => peer.getSenders())
        .filter((sender) => sender.track?.kind === "video" && sender.track.readyState === "live")
        .length,
      tracks:
        (window as typeof window & { __cameraTracks?: MediaStreamTrack[] }).__cameraTracks?.map(
          (track) => ({ state: track.readyState, deviceId: track.getSettings().deviceId ?? null }),
        ) ?? [],
    };
  });
}

test("real camera A to B reaches a remote OrbitChat participant in the same room", async ({
  browserName,
}, info) => {
  expect(browserName).toBe("chromium");
  if (process.env.ORBITCHAT_CAMERA_E2E !== "1")
    test.skip(true, "Private dual-camera QEMU fixture required");
  test.setTimeout(600_000);
  const clients: Client[] = [];
  const evidence: Record<string, unknown> = {
    result: "FAIL",
    platform: process.platform,
    fixture: "QEMU TCG vivid A/B",
  };
  try {
    const alice = await launch("alice", info);
    clients.push(alice);
    const bob = await launch("bob", info);
    clients.push(bob);
    const suffix = process.env.ORBITCHAT_E2E_RUN_ID!;
    await register(alice.page, `ca_${suffix}`, "Camera Alice");
    await register(bob.page, `cb_${suffix}`, "Camera Bob");
    await alice.page.getByRole("link", { name: "Settings", exact: true }).click();
    await alice.page.getByRole("link", { name: "Video", exact: true }).click();
    const cameras = await probeCameras(alice.page);
    evidence.cameras = cameras;
    const cameraA = cameras.find(
      (device) => device.centerRGB[0]! > 180 && device.centerRGB[1]! < 90,
    );
    const cameraB = cameras.find(
      (device) => device.centerRGB[1]! > 180 && device.centerRGB[0]! < 90,
    );
    expect(cameraA?.id).toBeTruthy();
    expect(cameraB?.id).toBeTruthy();
    expect(cameraA!.id).not.toBe(cameraB!.id);
    expect(cameraA!.settingsId).toBe(cameraA!.id);
    expect(cameraB!.settingsId).toBe(cameraB!.id);
    await alice.page.getByRole("combobox", { name: "Camera" }).selectOption(cameraA!.id);
    await alice.page.evaluate(() => {
      const observed = window as typeof window & {
        __cameraPeers?: RTCPeerConnection[];
        __cameraTracks?: MediaStreamTrack[];
      };
      observed.__cameraPeers = [];
      observed.__cameraTracks = [];
      const OriginalPeer = RTCPeerConnection;
      window.RTCPeerConnection = class extends OriginalPeer {
        constructor(configuration?: RTCConfiguration) {
          super(configuration);
          observed.__cameraPeers!.push(this);
        }
      };
      const originalMedia = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
      navigator.mediaDevices.getUserMedia = async (constraints) => {
        const stream = await originalMedia(constraints);
        if (constraints?.video) observed.__cameraTracks!.push(...stream.getVideoTracks());
        return stream;
      };
    });

    await alice.page.getByRole("button", { name: "Add a community" }).click();
    await alice.page.getByRole("button", { name: /Create a community/ }).click();
    await alice.page.getByLabel("Community name").fill("Camera Lab");
    await alice.page.getByRole("button", { name: "Create community", exact: true }).click();
    await alice.page.getByRole("button", { name: "Create channel", exact: true }).click();
    await alice.page.getByLabel("Channel name").fill("camera-room");
    await alice.page.getByLabel("Channel type").selectOption("voice");
    await alice.page.getByRole("button", { name: "Create", exact: true }).click();
    await expect(alice.page.getByText("Channel created.")).toBeVisible();
    await alice.page.keyboard.press("Escape");
    await alice.page.getByRole("button", { name: "Invitations", exact: true }).click();
    await alice.page.getByLabel("Invitation expiry").selectOption("never");
    await alice.page.getByRole("button", { name: "Create invitation", exact: true }).click();
    const code = await alice.page.getByLabel("Invitation code").inputValue();
    await alice.page.keyboard.press("Escape");
    await bob.page.getByRole("button", { name: "Add a community" }).click();
    await bob.page.getByRole("button", { name: /Join with an invitation/ }).click();
    await bob.page.getByLabel("Invitation code").fill(code);
    await bob.page.getByRole("button", { name: "Join community", exact: true }).click();
    await alice.page.getByRole("link", { name: "camera-room", exact: true }).click();
    await bob.page.getByRole("link", { name: "camera-room", exact: true }).click();
    expect(bob.page.url()).toBe(alice.page.url());
    const roomUrl = alice.page.url();
    await alice.page.getByRole("button", { name: "Join room", exact: true }).click();
    await bob.page.getByRole("button", { name: "Join room", exact: true }).click();
    await expect(alice.page.getByText("2 in room", { exact: true })).toBeAttached({
      timeout: 90_000,
    });
    await alice.page.getByRole("button", { name: "Camera on", exact: true }).click();
    const remote = bob.page.getByRole("article", {
      name: /^Camera Alice, microphone .* camera on/,
    });
    await expect(remote.locator("video")).toBeAttached({ timeout: 90_000 });
    await expect
      .poll(async () => (await cameraFrame(bob.page, "Camera Alice")).centerRGB[0], {
        timeout: 90_000,
      })
      .toBeGreaterThan(180);
    const red = await cameraFrame(bob.page, "Camera Alice");
    const before = await senderState(alice.page);
    evidence.red = { remote: red, sender: before };
    expect(red.centerRGB[1]).toBeLessThan(90);
    expect(red.centerRGB[2]).toBeLessThan(90);
    expect(red.tracks).toEqual([{ state: "live", muted: false }]);
    expect(before.publications).toBeGreaterThan(0);
    expect(before.liveVideoSenders).toBe(1);
    expect(before.tracks.at(-1)?.deviceId).toBe(cameraA!.id);

    await alice.page.getByRole("button", { name: "Call device settings" }).click();
    const selector = alice.page
      .getByRole("dialog", { name: "Call devices" })
      .getByRole("combobox", { name: "Camera" });
    await selector.selectOption(cameraB!.id);
    await expect(selector).toHaveValue(cameraB!.id);
    await expect
      .poll(async () => (await cameraFrame(bob.page, "Camera Alice")).centerRGB[1], {
        timeout: 90_000,
      })
      .toBeGreaterThan(180);
    const green = await cameraFrame(bob.page, "Camera Alice");
    const after = await senderState(alice.page);
    evidence.green = { remote: green, sender: after };
    expect(green.centerRGB[0]).toBeLessThan(90);
    expect(green.centerRGB[2]).toBeLessThan(90);
    expect(green.fingerprint).not.toBe(red.fingerprint);
    expect(green.tracks).toEqual([{ state: "live", muted: false }]);
    expect(after.publications).toBeGreaterThan(0);
    expect(after.liveVideoSenders).toBe(1);
    expect(after.tracks.at(-1)?.deviceId).toBe(cameraB!.id);
    expect(after.tracks.slice(0, -1).every((track) => track.state === "ended")).toBe(true);
    expect(alice.page.url()).toBe(roomUrl);
    expect(bob.page.url()).toBe(roomUrl);

    expect(
      execFileSync("v4l2-ctl", ["-d", "/dev/video0", "--get-ctrl=test_pattern"], {
        encoding: "utf8",
      }),
    ).toMatch(/test_pattern: 7 \(100% Red\)/);
    expect(
      execFileSync("v4l2-ctl", ["-d", "/dev/video1", "--get-ctrl=test_pattern"], {
        encoding: "utf8",
      }),
    ).toMatch(/test_pattern: 8 \(100% Green\)/);
    const diagnostics: Record<string, unknown> = {
      stage: "disconnect",
      disconnectSucceeded: false,
      nodePresentBefore: existsSync("/dev/video1"),
      driverBoundBefore: existsSync("/sys/class/video4linux/video1/device/driver"),
    };
    evidence.removalDiagnostics = diagnostics;
    let fallbackStarted: number | undefined;
    await alice.page.evaluate(() => {
      const observed = window as typeof window & { __cameraDeviceChanges?: number };
      observed.__cameraDeviceChanges = 0;
      navigator.mediaDevices.addEventListener(
        "devicechange",
        () => observed.__cameraDeviceChanges!++,
      );
    });
    const heldCamera = openSync("/dev/video1", "r");
    try {
      execFileSync("sudo", ["-n", "v4l2-ctl", "-d", "/dev/video1", "--set-ctrl=disconnect=1"], {
        timeout: 15_000,
      });
      diagnostics.disconnectSucceeded = true;
      diagnostics.stage = "enumeration";
      await expect
        .poll(
          async () => {
            const ids = await alice.page.evaluate(async () =>
              (await navigator.mediaDevices.enumerateDevices())
                .filter((device) => device.kind === "videoinput")
                .map((device) => device.deviceId),
            );
            diagnostics.cameraAEnumerated = ids.includes(cameraA!.id);
            diagnostics.cameraBEnumerated = ids.includes(cameraB!.id);
            return {
              cameraA: diagnostics.cameraAEnumerated,
              cameraB: diagnostics.cameraBEnumerated,
            };
          },
          { timeout: 30_000 },
        )
        .toEqual({ cameraA: true, cameraB: false });
      diagnostics.stage = "remote-fallback";
      fallbackStarted = Date.now();
      let previousRed: { streamOrdinal: number; videoFrames: number } | undefined;
      await expect
        .poll(
          async () => {
            diagnostics.fallbackPollCount = Number(diagnostics.fallbackPollCount ?? 0) + 1;
            diagnostics.fallbackElapsedMs = Date.now() - fallbackStarted!;
            try {
              const frame = await cameraFrame(bob.page, "Camera Alice");
              diagnostics.fallbackLastRGB = frame.centerRGB;
              diagnostics.fallbackLastFrames = frame.videoFrames;
              const red =
                frame.centerRGB[0]! > 180 &&
                frame.centerRGB[1]! < 90 &&
                frame.centerRGB[2]! < 90 &&
                frame.tracks.length === 1 &&
                frame.tracks[0]?.state === "live" &&
                !frame.tracks[0].muted;
              if (!red) {
                previousRed = undefined;
                return false;
              }
              if (
                previousRed?.streamOrdinal === frame.streamOrdinal &&
                frame.videoFrames > previousRed.videoFrames
              )
                return true;
              previousRed = { streamOrdinal: frame.streamOrdinal, videoFrames: frame.videoFrames };
              return false;
            } catch (error) {
              if (
                error instanceof Error &&
                /Remote camera has no (?:frame|stream)/u.test(error.message)
              ) {
                diagnostics.fallbackMissingFrames =
                  Number(diagnostics.fallbackMissingFrames ?? 0) + 1;
                previousRed = undefined;
                return false;
              }
              throw error;
            }
          },
          { timeout: 90_000 },
        )
        .toBe(true);
      diagnostics.stage = "ui-fallback";
      await expect(selector).toHaveValue(cameraA!.id);
      diagnostics.stage = "post-fallback";
      const fallbackFrame = await cameraFrame(bob.page, "Camera Alice");
      const fallbackSender = await senderState(alice.page);
      evidence.removal = {
        cameraAAvailable: true,
        cameraBAbsent: true,
        remote: fallbackFrame,
        sender: fallbackSender,
      };
      expect(fallbackFrame.centerRGB[1]).toBeLessThan(90);
      expect(fallbackFrame.centerRGB[2]).toBeLessThan(90);
      expect(fallbackFrame.tracks).toEqual([{ state: "live", muted: false }]);
      expect(fallbackSender.publications).toBe(1);
      expect(fallbackSender.liveVideoSenders).toBe(1);
      expect(fallbackSender.packets).toBeGreaterThan(after.packets);
      expect(fallbackSender.tracks.at(-1)?.deviceId).toBe(cameraA!.id);
      expect(
        fallbackSender.tracks.some(
          (track) => track.deviceId === cameraB!.id && track.state === "ended",
        ),
      ).toBe(true);
      expect(alice.page.url()).toBe(roomUrl);
      expect(bob.page.url()).toBe(roomUrl);
      diagnostics.stage = "complete";
    } finally {
      if (fallbackStarted !== undefined)
        diagnostics.fallbackFinallyElapsedMs = Date.now() - fallbackStarted;
      diagnostics.nodePresentAfter = existsSync("/dev/video1");
      diagnostics.driverBoundAfter = existsSync("/sys/class/video4linux/video1/device/driver");
      try {
        const ids = await alice.page.evaluate(async () =>
          (await navigator.mediaDevices.enumerateDevices())
            .filter((device) => device.kind === "videoinput")
            .map((device) => device.deviceId),
        );
        diagnostics.cameraAEnumerated = ids.includes(cameraA!.id);
        diagnostics.cameraBEnumerated = ids.includes(cameraB!.id);
        diagnostics.deviceChangeEvents = await alice.page.evaluate(
          () =>
            (window as typeof window & { __cameraDeviceChanges?: number }).__cameraDeviceChanges ??
            0,
        );
        const selected = await selector.inputValue();
        diagnostics.uiCameraA = selected === cameraA!.id;
        diagnostics.uiCameraB = selected === cameraB!.id;
      } catch {
        // Preserve the last bounded observations if the renderer is unavailable.
      }
      try {
        const frame = await cameraFrame(bob.page, "Camera Alice");
        diagnostics.remoteRGB = frame.centerRGB;
        diagnostics.remoteTracks = frame.tracks;
      } catch {
        // A missing frame is reported by the stage and absent remote metrics.
      }
      try {
        const sender = await senderState(alice.page);
        diagnostics.oldTrackStates = sender.tracks
          .filter((track) => track.deviceId === cameraB!.id)
          .map((track) => track.state);
        diagnostics.activeCameraA = sender.tracks.at(-1)?.deviceId === cameraA!.id;
        diagnostics.activeCameraB = sender.tracks.at(-1)?.deviceId === cameraB!.id;
      } catch {
        // A missing sender is reported by absent track metrics.
      }
      closeSync(heldCamera);
    }
    evidence.result = "PASS";
  } finally {
    await writeFile(info.outputPath("camera-actual-app.json"), JSON.stringify(evidence, null, 2));
    for (const client of clients.reverse()) await client.app.close();
  }
});
