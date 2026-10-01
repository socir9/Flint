import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync } from "node:fs";
import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import {
  _electron as electron,
  expect,
  test,
  type ElectronApplication,
  type Page,
  type TestInfo,
} from "@playwright/test";
import { observeAudio, requireAudioFlow } from "./media-probes";

const root = path.resolve(import.meta.dirname, "../../..");
const password = "Orbit synthetic account password";
type Client = { app: ElectronApplication; page: Page };
test.use({ trace: "off", video: "off" });

async function launch(
  label: string,
  outputPath: (name: string) => string,
  showForFocusedInput = false,
): Promise<Client> {
  if (
    showForFocusedInput &&
    (process.platform !== "linux" ||
      process.env.ORBITCHAT_TEST_DISPLAY !== "isolated-x11" ||
      !existsSync("/run/orbitchat-isolated-display"))
  )
    throw new Error("Focused audio E2E windows require the isolated Xvfb session");
  const app = await electron.launch({
    cwd: root,
    chromiumSandbox: true,
    args: [
      ".",
      ...(process.env.ORBITCHAT_E2E_MEDIA_SPKI
        ? [`--ignore-certificate-errors-spki-list=${process.env.ORBITCHAT_E2E_MEDIA_SPKI}`]
        : []),
      "--use-fake-ui-for-media-stream",
    ],
    env: {
      ...process.env,
      CI: "1",
      ELECTRON_TEST_MODE: "1",
      PLAYWRIGHT_HTML_OPEN: "never",
      ORBITCHAT_TEST_USER_DATA: outputPath(`${label}-user-data`),
      ORBITCHAT_RENDERER_URL: "http://127.0.0.1:5174",
    },
  });
  const page = await app.firstWindow();
  const isVisible = await app.evaluate(({ BrowserWindow }, show) => {
    const window = BrowserWindow.getAllWindows()[0];
    if (show) {
      window?.show();
      window?.focus();
    }
    return window?.isVisible() ?? false;
  }, showForFocusedInput);
  if (isVisible !== showForFocusedInput)
    throw new Error(
      showForFocusedInput ? "Isolated audio window did not show" : "Audio E2E must remain hidden",
    );
  await page.waitForLoadState("domcontentloaded");
  await observeAudio(page);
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

async function inputs(page: Page) {
  return page.evaluate(async () =>
    (await navigator.mediaDevices.enumerateDevices())
      .filter((device) => device.kind === "audioinput")
      .map((device) => ({ id: device.deviceId, label: device.label })),
  );
}

async function outputs(page: Page) {
  return page.evaluate(async () => ({
    supported: typeof HTMLMediaElement.prototype.setSinkId === "function",
    devices: (await navigator.mediaDevices.enumerateDevices())
      .filter((device) => device.kind === "audiooutput")
      .map((device) => ({ id: device.deviceId, label: device.label })),
  }));
}

type AudioMeasurement = {
  source: string;
  bytes: number;
  sha256: string;
  rms: number;
  amplitudes: Record<string, number>;
};

async function captureOutputs() {
  const response = await fetch(process.env.ORBITCHAT_AUDIO_MONITOR_URL!, {
    signal: AbortSignal.timeout(10_000),
  });
  if (!response.ok) throw new Error(`Pulse monitor capture failed: ${await response.text()}`);
  return (await response.json()) as Record<"a" | "other", AudioMeasurement> & {
    b: AudioMeasurement | null;
    sinkInputs: string;
    clients: string;
    sinks: string;
  };
}

async function removeDevice(device: "microphone-b" | "output-b") {
  const response = await fetch(
    `${process.env.ORBITCHAT_AUDIO_MONITOR_URL!.replace(/\/measure$/, "")}/remove/${device}`,
    {
      method: "POST",
      signal: AbortSignal.timeout(10_000),
    },
  );
  if (!response.ok) throw new Error(`Private Pulse removal failed: ${await response.text()}`);
  const { inventory, defaults } = (await response.json()) as {
    inventory: string;
    defaults: { source: string; sink: string };
  };
  expect(inventory).not.toContain(device === "microphone-b" ? "probe_mic_b" : "probe_output_b");
  return { removed: device, absent: true, defaults };
}

async function setInputGain(side: "a" | "b", percent: 0 | 25 | 100) {
  const response = await fetch(
    `${process.env.ORBITCHAT_AUDIO_MONITOR_URL!.replace(/\/measure$/, "")}/gain/microphone-${side}/${percent}`,
    { method: "POST", signal: AbortSignal.timeout(10_000) },
  );
  if (!response.ok) throw new Error(`Private Pulse gain change failed: ${await response.text()}`);
}

function expectSilence(measured: Awaited<ReturnType<typeof captureOutputs>>["a"]) {
  expect(measured.bytes).toBe(192000);
  expect(measured.rms).toBeLessThan(0.0015);
  expect(measured.amplitudes[440]).toBeLessThan(0.0015);
  expect(measured.amplitudes[880]).toBeLessThan(0.0015);
}

function expectOutputTone(
  measured: Awaited<ReturnType<typeof captureOutputs>>["a"],
  frequency: 440 | 880,
) {
  const other = frequency === 440 ? 880 : 440;
  expect(measured.bytes).toBe(192000);
  expect(measured.rms).toBeGreaterThan(0.003);
  expect(measured.amplitudes[frequency]).toBeGreaterThan(0.002);
  expect(measured.amplitudes[frequency]!).toBeGreaterThan(measured.amplitudes[other]! * 4);
}

function expectPulseRoute(measured: Awaited<ReturnType<typeof captureOutputs>>, side: "a" | "b") {
  const sinkIndex = measured.sinks
    .split("\n")
    .map((line) => line.trim().split(/\s+/))
    .find(([, name]) => name === `probe_output_${side}`)?.[0];
  expect(sinkIndex).toBeDefined();
  expect(
    measured.sinkInputs.split("\n").some((line) => line.trim().split(/\s+/)[1] === sinkIndex),
  ).toBe(true);
}

async function captureRoutedOutput(side: "a" | "b", frequency: 440 | 880) {
  const captures = [];
  for (let attempt = 0; attempt < 4; attempt++) {
    const windowStart = new Date().toISOString();
    const measured = await captureOutputs();
    captures.push({ windowStart, windowEnd: new Date().toISOString(), ...measured });
    const selected = measured[side]!;
    const unselected = measured[side === "a" ? "b" : "a"];
    const other = frequency === 440 ? 880 : 440;
    if (
      selected.bytes === 192000 &&
      selected.rms > 0.003 &&
      selected.amplitudes[frequency]! > 0.002 &&
      selected.amplitudes[frequency]! > selected.amplitudes[other]! * 4 &&
      (unselected === null
        ? side === "a"
        : unselected.bytes === 192000 &&
          unselected.rms < 0.0015 &&
          unselected.amplitudes[440]! < 0.0015 &&
          unselected.amplitudes[880]! < 0.0015)
    )
      break;
  }
  return { measured: captures.at(-1)!, captures };
}

async function remoteSink(page: Page) {
  return page
    .getByRole("article", { name: /^Audio Alice, microphone on/ })
    .locator("audio")
    .evaluate((audio: HTMLAudioElement) => ({
      sinkId: audio.sinkId,
      paused: audio.paused,
      muted: audio.muted,
      volume: audio.volume,
      readyState: audio.readyState,
      currentTime: audio.currentTime,
      tracks: (audio.srcObject as MediaStream)?.getAudioTracks().length,
    }));
}

async function audioElements(page: Page) {
  return page.evaluate(() =>
    Array.from(document.querySelectorAll<HTMLAudioElement>("audio"), (audio) => ({
      participant: audio.closest("article")?.getAttribute("aria-label") ?? null,
      sinkId: audio.sinkId,
      paused: audio.paused,
      muted: audio.muted,
      volume: audio.volume,
      readyState: audio.readyState,
      tracks:
        (audio.srcObject as MediaStream | null)?.getAudioTracks().map((track) => ({
          state: track.readyState,
          muted: track.muted,
          enabled: track.enabled,
        })) ?? [],
    })),
  );
}

async function measure(page: Page, target: "local" | "remote", expected: 440 | 880) {
  return page.evaluate(
    async ({ which, expectedFrequency }) => {
      const observed = window as typeof window & { __audioTestTracks?: MediaStreamTrack[] };
      const audio = document.querySelector<HTMLAudioElement>(
        'article[aria-label^="Audio Alice, microphone on"] audio',
      );
      const remoteStream = audio?.srcObject;
      const track =
        which === "local"
          ? observed.__audioTestTracks?.at(-1)
          : remoteStream instanceof MediaStream
            ? remoteStream.getAudioTracks()[0]
            : undefined;
      if (!track || track.readyState !== "live") throw new Error(`No live ${which} audio track`);
      const context = new AudioContext();
      const source = context.createMediaStreamSource(new MediaStream([track]));
      const analyser = context.createAnalyser();
      analyser.fftSize = 8192;
      source.connect(analyser);
      await context.resume();
      const levels = new Float32Array(analyser.frequencyBinCount);
      const samples = new Float32Array(analyser.fftSize);
      let peaks: Record<string, number> = { "440": -120, "880": -120 };
      let rms = 0;
      try {
        for (let attempt = 0; attempt < 100; attempt++) {
          await new Promise((resolve) => setTimeout(resolve, 80));
          analyser.getFloatTimeDomainData(samples);
          rms = Math.sqrt(
            samples.reduce((sum, sample) => sum + sample * sample, 0) / samples.length,
          );
          analyser.getFloatFrequencyData(levels);
          const current: Record<string, number> = { "440": -120, "880": -120 };
          for (const frequency of [440, 880]) {
            const bin = Math.round((frequency * analyser.fftSize) / context.sampleRate);
            for (let offset = -2; offset <= 2; offset++)
              current[frequency] = Math.max(current[frequency]!, levels[bin + offset]!);
          }
          peaks = current;
          const other = expectedFrequency === 440 ? 880 : 440;
          if (peaks[expectedFrequency]! > -75 && peaks[expectedFrequency]! - peaks[other]! > 9)
            break;
        }
        return {
          deviceId: track.getSettings().deviceId ?? null,
          state: track.readyState,
          enabled: track.enabled,
          muted: track.muted,
          contextState: context.state,
          rms,
          sampleRate: context.sampleRate,
          decibels: peaks,
        };
      } finally {
        source.disconnect();
        await context.close();
      }
    },
    { which: target, expectedFrequency: expected },
  );
}

function expectTone(measured: Awaited<ReturnType<typeof measure>>, frequency: 440 | 880) {
  const other = frequency === 440 ? 880 : 440;
  expect(measured.decibels[frequency]).toBeGreaterThan(-75);
  expect(measured.decibels[frequency]! - measured.decibels[other]!).toBeGreaterThan(9);
}

async function senderState(page: Page) {
  return page.evaluate(async () => {
    const peers =
      (window as typeof window & { __orbitPeers?: RTCPeerConnection[] }).__orbitPeers ?? [];
    const connected = peers.flatMap((peer, index) =>
      peer.connectionState === "connected" ? [{ peer, index }] : [],
    );
    let publications = 0;
    let packets = 0;
    for (const { peer } of connected) {
      const stats = await peer.getStats();
      stats.forEach((entry: Record<string, unknown>) => {
        if (entry.type === "outbound-rtp" && (entry.kind ?? entry.mediaType) === "audio") {
          publications++;
          packets += Number(entry.packetsSent ?? 0);
        }
      });
    }
    return {
      connected: connected.length,
      connectedIds: connected.map(({ index }) => index),
      peersCreated: peers.length,
      liveAudioSenders: peers
        .flatMap((peer) => peer.getSenders())
        .filter((sender) => sender.track?.kind === "audio" && sender.track.readyState === "live")
        .length,
      publications,
      packets,
    };
  });
}

async function capturedProcessing(page: Page) {
  return page.evaluate(() => {
    const captured =
      (
        window as typeof window & {
          __audioCapturedTracks?: { track: MediaStreamTrack }[];
        }
      ).__audioCapturedTracks ?? [];
    const track = captured.filter(({ track }) => track.readyState === "live").at(-1)?.track;
    if (!track || track.readyState !== "live") throw new Error("No captured microphone track");
    const { deviceId, noiseSuppression, echoCancellation, autoGainControl } = track.getSettings();
    const capabilities = track.getCapabilities?.();
    return {
      count: captured.length,
      settings: { deviceId, noiseSuppression, echoCancellation, autoGainControl },
      capabilities: {
        noiseSuppression: capabilities?.noiseSuppression,
        echoCancellation: capabilities?.echoCancellation,
        autoGainControl: capabilities?.autoGainControl,
      },
    };
  });
}

async function remoteInputRms(page: Page) {
  return page.evaluate(async () => {
    const audio = document.querySelector<HTMLAudioElement>(
      'article[aria-label^="Audio Alice, microphone on"] audio',
    );
    const stream = audio?.srcObject;
    if (!(stream instanceof MediaStream)) return 0;
    const context = new AudioContext();
    const source = context.createMediaStreamSource(stream);
    const analyser = context.createAnalyser();
    analyser.fftSize = 2048;
    source.connect(analyser);
    try {
      await new Promise((resolve) => setTimeout(resolve, 250));
      const samples = new Float32Array(analyser.fftSize);
      analyser.getFloatTimeDomainData(samples);
      return Math.sqrt(samples.reduce((sum, sample) => sum + sample * sample, 0) / samples.length);
    } finally {
      source.disconnect();
      await context.close();
    }
  });
}

async function capturedTracks(page: Page, deviceId: string) {
  return page.evaluate((id) => {
    const observed = window as typeof window & {
      __audioCapturedTracks?: { track: MediaStreamTrack; deviceId: string }[];
    };
    return (observed.__audioCapturedTracks ?? [])
      .filter((entry) => entry.deviceId === id)
      .map(({ track }) => track.readyState);
  }, deviceId);
}

async function allCapturedTracks(page: Page) {
  return page.evaluate(
    () =>
      (
        window as typeof window & {
          __audioCapturedTracks?: { track: MediaStreamTrack; deviceId: string }[];
        }
      ).__audioCapturedTracks?.map(({ track }) => track.readyState) ?? [],
  );
}

async function observeMicrophoneCaptures(page: Page) {
  await page.evaluate(() => {
    const observed = window as typeof window & {
      __audioTestTracks?: MediaStreamTrack[];
      __audioCapturedTracks?: { track: MediaStreamTrack; deviceId: string }[];
    };
    observed.__audioTestTracks = [];
    observed.__audioCapturedTracks = [];
    const original = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
    navigator.mediaDevices.getUserMedia = async (constraints) => {
      const stream = await original(constraints);
      if (constraints?.audio && !constraints.video) {
        observed.__audioTestTracks!.push(...stream.getAudioTracks());
        observed.__audioCapturedTracks!.push(
          ...stream.getAudioTracks().map((track) => ({
            track,
            deviceId: track.getSettings().deviceId ?? "",
          })),
        );
      }
      return stream;
    };
  });
}

test.describe("stabilization finalized voice storage", () => {
  test("stabilization final storage retry cancel and receiver playback", async ({
    browserName,
  }, info) => {
    expect(browserName).toBe("chromium");
    test.skip(
      process.env.ORBITCHAT_AUDIO_E2E !== "1" ||
        Boolean(process.env.ORBITCHAT_VISUAL_EXISTING_IMAGE),
      "Fresh isolated PulseAudio fixture required",
    );
    test.setTimeout(180_000);
    const clients: Client[] = [];
    const prepares: Array<{ size: number; content_type: string; checksum_sha256: string }> = [];
    const uploaded: Array<{ size: number; checksum: string }> = [];
    const finalized: Array<{ size: number; type: string; checksum: string }> = [];
    const evidence: Record<string, unknown> = {
      result: "FAIL",
      platform: process.platform,
      prepares,
      uploaded,
      finalized,
    };
    try {
      const { alice, bob } = await stabilizationPair(info, clients, "fv");
      await observeMicrophoneCaptures(alice.page);
      await alice.page.evaluate(() => {
        const state = window as typeof window & {
          finalizedVoice?: Promise<{ size: number; type: string; checksum: string }>;
          storageVoices?: Array<Promise<{ size: number; checksum: string }>>;
        };
        state.storageVoices = [];
        const send = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, "send")!
          .value as XMLHttpRequest["send"];
        XMLHttpRequest.prototype.send = function (body) {
          const file = body instanceof FormData ? body.get("file") : null;
          if (file instanceof Blob && file.type.startsWith("audio/")) {
            state.storageVoices!.push(
              (async () => {
                const digest = await crypto.subtle.digest("SHA-256", await file.arrayBuffer());
                return {
                  size: file.size,
                  checksum: Array.from(new Uint8Array(digest), (byte) =>
                    byte.toString(16).padStart(2, "0"),
                  ).join(""),
                };
              })(),
            );
          }
          send.call(this, body);
        };
        const create = URL.createObjectURL.bind(URL);
        URL.createObjectURL = (blob) => {
          if (blob instanceof Blob && blob.type.startsWith("audio/")) {
            state.finalizedVoice = (async () => {
              const digest = await crypto.subtle.digest("SHA-256", await blob.arrayBuffer());
              return {
                size: blob.size,
                type: blob.type.split(";")[0]!,
                checksum: Array.from(new Uint8Array(digest), (byte) =>
                  byte.toString(16).padStart(2, "0"),
                ).join(""),
              };
            })();
          }
          return create(blob);
        };
      });
      let completed = 0;
      alice.page.on("request", (request) => {
        const pathname = new URL(request.url()).pathname;
        if (pathname.endsWith("/uploads/prepare")) {
          const body = request.postDataJSON() as {
            size: number;
            content_type: string;
            checksum_sha256: string;
          };
          prepares.push({
            size: body.size,
            content_type: body.content_type,
            checksum_sha256: body.checksum_sha256,
          });
        }
      });
      alice.page.on("response", (response) => {
        if (new URL(response.url()).pathname.endsWith("/complete") && response.ok()) completed++;
      });
      await alice.page.getByRole("button", { name: "Record voice message", exact: true }).click();
      await alice.page.getByRole("button", { name: "Start recording", exact: true }).click();
      await expect(
        alice.page.getByRole("button", { name: "Cancel recording", exact: true }),
      ).toBeVisible();
      await alice.page.getByRole("button", { name: "Cancel recording", exact: true }).click();
      expect(prepares).toHaveLength(0);
      expect((await allCapturedTracks(alice.page)).every((state) => state === "ended")).toBe(true);
      let failNextMessage = true;
      let messageRequests = 0;
      const messageNonces: string[] = [];
      await alice.page.route("**/api/v1/direct-conversations/*/messages", async (route) => {
        if (route.request().method() !== "POST") {
          await route.continue();
          return;
        }
        messageRequests++;
        const input = route.request().postDataJSON() as { client_nonce: string };
        messageNonces.push(input.client_nonce);
        if (failNextMessage) {
          failNextMessage = false;
          await route.fulfill({
            status: 503,
            contentType: "application/json",
            body: JSON.stringify({
              error: { code: "synthetic_message_failure", message: "Synthetic retry fixture" },
            }),
          });
        } else await route.continue();
      });
      for (const [index, duration] of [2_000, 12_000].entries()) {
        await alice.page.getByRole("button", { name: "Record voice message", exact: true }).click();
        await alice.page.getByRole("button", { name: "Start recording", exact: true }).click();
        const recorder = alice.page.locator(".voice-recorder");
        await expect(recorder.getByRole("button", { name: "Stop", exact: true })).toBeVisible();
        await alice.page.waitForTimeout(duration);
        await recorder.getByRole("button", { name: "Stop", exact: true }).click();
        const preview = alice.page.getByLabel("Voice message preview", { exact: true });
        await expect(preview).toBeVisible();
        const metadata = await alice.page.evaluate(async () => {
          const state = window as typeof window & {
            finalizedVoice?: Promise<{ size: number; type: string; checksum: string }>;
          };
          if (!state.finalizedVoice) throw new Error("Finalized Blob was not observed");
          return state.finalizedVoice;
        });
        finalized.push(metadata);
        await stabilizationScreens(alice, info, `final-voice-${duration}`);
        expect((await allCapturedTracks(alice.page)).every((state) => state === "ended")).toBe(
          true,
        );
        await recorder.getByRole("button", { name: "Send", exact: true }).click();
        if (index === 0) {
          await expect(
            alice.page.getByText("The voice message could not be sent.", { exact: true }),
          ).toBeVisible();
          await expect(bob.page.locator(".audio-attachment")).toHaveCount(0);
          expect(prepares).toHaveLength(1);
          await recorder.getByRole("button", { name: "Try again", exact: true }).click();
        }
        await expect(bob.page.locator(".audio-attachment")).toHaveCount(index + 1);
        await expect(alice.page.locator(".audio-attachment")).toHaveCount(index + 1);
        await expect(alice.page.locator(".delivery-note--failed")).toHaveCount(0);
        expect(prepares).toHaveLength(index + 1);
        expect(prepares[index]).toEqual({
          size: metadata.size,
          content_type: metadata.type,
          checksum_sha256: metadata.checksum,
        });
        const received = bob.page.locator(".audio-attachment").last();
        await received.getByRole("button", { name: /Load .* for playback/ }).click();
        await received.locator("audio").evaluate((audio: HTMLAudioElement) => audio.play());
        await expect
          .poll(() =>
            received.locator("audio").evaluate((audio: HTMLAudioElement) => audio.currentTime),
          )
          .toBeGreaterThan(0.1);
        await received.locator("audio").evaluate((audio: HTMLAudioElement) => audio.pause());
      }
      uploaded.push(
        ...(await alice.page.evaluate(async () => {
          const state = window as typeof window & {
            storageVoices?: Array<Promise<{ size: number; checksum: string }>>;
          };
          return Promise.all(state.storageVoices ?? []);
        })),
      );
      expect(uploaded).toEqual(
        finalized.map((blob) => ({ size: blob.size, checksum: blob.checksum })),
      );
      expect(completed).toBe(2);
      expect(messageRequests).toBe(3);
      expect(messageNonces[0]).toMatch(/^[0-9a-f-]{36}$/);
      expect(messageNonces[1]).toBe(messageNonces[0]);
      expect(messageNonces[2]).not.toBe(messageNonces[0]);
      expect(finalized[1]!.size).toBeGreaterThan(finalized[0]!.size);
      evidence.completed = completed;
      evidence.messageRequests = messageRequests;
      evidence.cancelPrepareCount = 0;
      evidence.tracksEnded = (await allCapturedTracks(alice.page)).every(
        (state) => state === "ended",
      );
      evidence.result = "PASS";
    } finally {
      await writeFile(
        info.outputPath("finalized-voice-evidence.json"),
        JSON.stringify(evidence, null, 2),
      );
      for (const client of clients) await client.app.close();
    }
  });
});

test("stabilization local monitoring device switch and logout cleanup", async ({
  browserName,
}, info) => {
  expect(browserName).toBe("chromium");
  test.skip(
    process.env.ORBITCHAT_AUDIO_E2E !== "1" || Boolean(process.env.ORBITCHAT_VISUAL_EXISTING_IMAGE),
    "Fresh isolated PulseAudio fixture required",
  );
  test.setTimeout(180_000);
  const clients: Client[] = [];
  const evidence: Record<string, unknown> = { result: "FAIL", platform: process.platform };
  try {
    const { alice } = await stabilizationPair(info, clients, "ml");
    await alice.app.evaluate(({ BrowserWindow }) => {
      BrowserWindow.getAllWindows()[0]!.focus();
    });
    await expect(async () => {
      await alice.page.evaluate(() => {
        window.location.hash = "#/app/settings/audio";
      });
      await expect(
        alice.page.getByRole("heading", { name: "Voice & audio", exact: true }),
      ).toBeVisible({ timeout: 1_000 });
    }).toPass({ timeout: 15_000 });
    const availableInputs = await inputs(alice.page);
    const availableOutputs = await outputs(alice.page);
    const micA = availableInputs.find((device) => device.label.includes("ProbeMicA"))!;
    const micB = availableInputs.find((device) => device.label.includes("ProbeMicB"))!;
    const sinkA = availableOutputs.devices.find((device) => device.label.includes("ProbeOutputA"))!;
    const sinkB = availableOutputs.devices.find((device) => device.label.includes("ProbeOutputB"))!;
    await observeMicrophoneCaptures(alice.page);
    const microphone = alice.page.getByRole("combobox", { name: "Microphone", exact: true });
    const speakers = alice.page.getByRole("combobox", {
      name: "Speakers or headphones",
      exact: true,
    });
    await microphone.selectOption(micA.id);
    await speakers.selectOption(sinkA.id);
    await alice.page.getByRole("button", { name: "Test microphone", exact: true }).click();
    for (const [label, key] of [
      ["Echo cancellation", "echoCancellation"],
      ["Noise suppression", "noiseSuppression"],
    ] as const) {
      const toggle = alice.page.getByRole("checkbox", { name: label, exact: true });
      await expect(toggle).toBeEnabled();
      if (await toggle.isChecked()) await toggle.click();
      await expect(async () => {
        expect((await capturedProcessing(alice.page)).settings[key]).toBe(false);
      }).toPass({ timeout: 15_000 });
    }
    const monitor = alice.page.getByRole("checkbox", {
      name: "Monitor microphone locally",
      exact: true,
    });
    await monitor.click();
    await expect(monitor).toBeChecked();
    const first = await captureRoutedOutput("a", 440);
    expectOutputTone(first.measured.a, 440);
    expectSilence(first.measured.b!);
    await speakers.selectOption(sinkB.id);
    const rerouted = await captureRoutedOutput("b", 440);
    expectOutputTone(rerouted.measured.b!, 440);
    expectSilence(rerouted.measured.a);
    await stabilizationScreens(alice, info, "final-microphone");
    await microphone.selectOption(micB.id);
    await expect(monitor).not.toBeChecked();
    await expect(
      alice.page.getByRole("button", { name: "Test microphone", exact: true }),
    ).toBeVisible();
    expect((await allCapturedTracks(alice.page)).every((state) => state === "ended")).toBe(true);
    await alice.page.getByRole("button", { name: "Test microphone", exact: true }).click();
    await expect(async () => {
      expect((await capturedProcessing(alice.page)).settings.deviceId).toBe(micB.id);
    }).toPass({ timeout: 15_000 });
    const capabilities = await capturedProcessing(alice.page);
    await monitor.click();
    const switched = await captureRoutedOutput("b", 880);
    expectOutputTone(switched.measured.b!, 880);
    expectSilence(switched.measured.a);
    expect((await senderState(alice.page)).peersCreated).toBe(0);
    await alice.page.evaluate(() => {
      location.hash = "#/app/settings/account";
    });
    await expect(alice.page.getByRole("button", { name: "Stop test", exact: true })).toHaveCount(0);
    await expect
      .poll(async () => (await allCapturedTracks(alice.page)).every((state) => state === "ended"), {
        timeout: 1_500,
      })
      .toBe(true);
    expectSilence((await captureOutputs()).b!);
    await alice.page.getByRole("button", { name: "Sign out", exact: true }).click();
    await expect(alice.page.getByLabel("Email or username")).toBeVisible();
    expect((await allCapturedTracks(alice.page)).every((state) => state === "ended")).toBe(true);
    expect((await senderState(alice.page)).peersCreated).toBe(0);
    evidence.result = "PASS";
    evidence.outputs = { first, rerouted, switched };
    evidence.capabilitiesAfterInputSwitch = capabilities;
    evidence.tracksEnded = true;
    evidence.peersCreated = 0;
  } finally {
    if (clients[0])
      evidence.navigation = await clients[0].page
        .evaluate(() => ({
          hash: window.location.hash,
          headings: Array.from(document.querySelectorAll("h1")).map(
            (heading) => heading.textContent,
          ),
        }))
        .catch(() => null);
    await writeFile(
      info.outputPath("local-monitoring-evidence.json"),
      JSON.stringify(evidence, null, 2),
    );
    for (const client of clients) await client.app.close();
  }
});

async function stabilizationPair(info: TestInfo, clients: Client[], prefix: string) {
  const alice = await launch(`${prefix}-alice`, (name) => info.outputPath(name), true);
  clients.push(alice);
  const bob = await launch(`${prefix}-bob`, (name) => info.outputPath(name), true);
  clients.push(bob);
  const suffix = process.env.ORBITCHAT_E2E_RUN_ID!;
  await register(alice.page, `${prefix}a_${suffix}`, "Audio Alice");
  await register(bob.page, `${prefix}b_${suffix}`, "Audio Bob");
  await alice.page.evaluate(() => {
    location.hash = "#/app/friends/add";
  });
  await alice.page.getByLabel("Search people").fill(`${prefix}b_${suffix}`);
  await alice.page.getByRole("button", { name: "Send request", exact: true }).click();
  await bob.page.evaluate(() => {
    location.hash = "#/app/friends/incoming";
  });
  await bob.page.getByRole("button", { name: "Accept Audio Alice's request" }).click();
  await alice.page.evaluate(() => {
    location.hash = "#/app/friends/all";
  });
  await alice.page.getByRole("button", { name: "Message Audio Bob", exact: true }).click();
  await expect(
    alice.page.getByRole("textbox", { name: "Message Audio Bob", exact: true }),
  ).toBeVisible();
  await bob.page.getByRole("link", { name: /Audio Alice/ }).click();
  await expect(
    bob.page.getByRole("textbox", { name: "Message Audio Alice", exact: true }),
  ).toBeVisible();
  return { alice, bob };
}

async function stabilizationScreens(client: Client, info: TestInfo, stage: string) {
  for (const [width, height, zoom] of [
    [800, 600, 1],
    [1280, 800, 1],
    [1280, 800, 1.25],
  ]) {
    await client.app.evaluate(
      ({ BrowserWindow }, dimensions) => {
        const window = BrowserWindow.getAllWindows()[0]!;
        window.setContentSize(dimensions.width!, dimensions.height!);
        window.webContents.setZoomFactor(dimensions.zoom!);
      },
      { width, height, zoom },
    );
    await client.page.evaluate(async () => {
      await document.fonts.ready;
      await new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      );
    });
    if (stage.startsWith("final-voice")) {
      const bounds = await client.page.locator(".voice-recorder--preview").evaluate((preview) => ({
        width: innerWidth,
        height: innerHeight,
        controls: [...preview.querySelectorAll("audio, select, button")].map((control) => {
          const rectangle = control.getBoundingClientRect();
          return {
            left: rectangle.left,
            top: rectangle.top,
            right: rectangle.right,
            bottom: rectangle.bottom,
          };
        }),
      }));
      expect(bounds.controls).toHaveLength(4);
      for (const control of bounds.controls) {
        expect(control.left).toBeGreaterThanOrEqual(0);
        expect(control.top).toBeGreaterThanOrEqual(0);
        expect(control.right).toBeLessThanOrEqual(bounds.width);
        expect(control.bottom).toBeLessThanOrEqual(bounds.height);
      }
    }
    const capture = await client.app.evaluate(async ({ BrowserWindow }) =>
      (await BrowserWindow.getAllWindows()[0]!.webContents.capturePage())
        .toPNG()
        .toString("base64"),
    );
    await writeFile(
      info.outputPath(`${stage}-${width}x${height}-z${zoom}.png`),
      Buffer.from(capture, "base64"),
    );
  }
  await client.app.evaluate(({ BrowserWindow }) => {
    const window = BrowserWindow.getAllWindows()[0]!;
    window.setContentSize(1280, 800);
    window.webContents.setZoomFactor(1);
  });
}

async function uploadSyntheticImage(client: Client, info: TestInfo, type = "image/png") {
  await expect(
    client.page.getByRole("textbox", { name: "Message Audio Bob", exact: true }),
  ).toBeVisible();
  await expect(client.page.locator(".composer-area")).toBeVisible();
  const fixture = info.outputPath(
    `synthetic-${type.split("/")[1]}.${type === "image/jpeg" ? "jpg" : type.split("/")[1]}`,
  );
  const base64 = await client.page.evaluate((mime) => {
    const canvas = document.createElement("canvas");
    canvas.width = 96;
    canvas.height = 192;
    const context = canvas.getContext("2d")!;
    context.fillStyle = "#25845d";
    context.fillRect(0, 0, 96, 192);
    context.fillStyle = "#f7c945";
    context.fillRect(12, 24, 72, 72);
    return canvas.toDataURL(mime).split(",")[1]!;
  }, type);
  await writeFile(fixture, Buffer.from(base64, "base64"));
  await client.page.evaluate(
    ({ encoded, mime, filename }) => {
      const bytes = Uint8Array.from(atob(encoded), (character) => character.charCodeAt(0));
      const transfer = new DataTransfer();
      transfer.items.add(new File([bytes], filename, { type: mime }));
      document
        .querySelector(".composer-area")!
        .dispatchEvent(
          new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: transfer }),
        );
    },
    { encoded: base64, mime: type, filename: path.basename(fixture) },
  );
  await expect(
    client.page.locator(".attachment-preview").filter({ hasText: "Ready" }),
  ).toBeVisible();
  const composer = client.page.getByRole("textbox", { name: "Message Audio Bob", exact: true });
  await composer.fill(`Synthetic ${type}`);
  await composer.press("Enter");
}

test("stabilization image visual bounds and authenticated preview", async ({
  browserName,
}, info) => {
  expect(browserName).toBe("chromium");
  test.skip(
    process.env.ORBITCHAT_AUDIO_E2E !== "1" || Boolean(process.env.ORBITCHAT_VISUAL_EXISTING_IMAGE),
    "Fresh isolated real-audio image required",
  );
  const clients: Client[] = [];
  try {
    const { alice, bob } = await stabilizationPair(info, clients, "iv");
    await uploadSyntheticImage(alice, info);
    await bob.page.getByRole("button", { name: "Preview synthetic-png.png", exact: true }).click();
    await stabilizationScreens(bob, info, "native-image-expanded");
    await expect
      .poll(() =>
        bob.page.evaluate(() => {
          const dialog = document.querySelector(".dialog-panel")!.getBoundingClientRect();
          return (
            dialog.left >= 0 &&
            dialog.top >= 0 &&
            dialog.right <= innerWidth + 1 &&
            dialog.bottom <= innerHeight + 1
          );
        }),
      )
      .toBe(true);
  } finally {
    for (const client of clients) await client.app.close();
  }
});

test("stabilization BEFORE synthetic screenshots from explicit pre-fix image", async ({
  browserName,
}, info) => {
  expect(browserName).toBe("chromium");
  test.skip(!process.env.ORBITCHAT_VISUAL_EXISTING_IMAGE, "Explicit local pre-fix image required");
  test.setTimeout(180_000);
  const clients: Client[] = [];
  try {
    const { alice, bob } = await stabilizationPair(info, clients, "ba");
    await uploadSyntheticImage(alice, info);
    await expect(bob.page.getByText("Synthetic image/png", { exact: true })).toBeVisible();
    await stabilizationScreens(bob, info, "before-image");
    await alice.page.getByRole("button", { name: "Record voice message", exact: true }).click();
    await stabilizationScreens(alice, info, "before-voice");
    await alice.page.getByRole("button", { name: "Close recorder", exact: true }).click();
    await alice.page.getByRole("link", { name: "Settings", exact: true }).click();
    await alice.page.getByRole("link", { name: "Voice & audio" }).click();
    await alice.page.getByRole("button", { name: "Test microphone", exact: true }).click();
    await expect(alice.page.getByRole("button", { name: "Stop test", exact: true })).toBeVisible();
    await stabilizationScreens(alice, info, "before-microphone");
    await alice.page.getByRole("button", { name: "Stop test", exact: true }).click();
  } finally {
    for (const client of clients) await client.app.close();
  }
});

test("stabilization AFTER real storage monitoring RTC and 30-minute realtime", async ({
  browserName,
}, info) => {
  expect(browserName).toBe("chromium");
  test.skip(
    process.env.ORBITCHAT_AUDIO_E2E !== "1" || Boolean(process.env.ORBITCHAT_VISUAL_EXISTING_IMAGE),
    "Fresh isolated real-audio image required",
  );
  test.setTimeout(2_300_000);
  const clients: Client[] = [];
  const evidence: Record<string, unknown> = {
    result: "FAIL",
    platform: process.platform,
    clock: "real wall clock",
  };
  try {
    const { alice, bob } = await stabilizationPair(info, clients, "sa");
    const started = Date.now();
    const counts: Record<string, number> = {};
    const mediaOrigins: string[] = [];
    const prepares: Array<{
      size: number;
      content_type: string;
      checksum_sha256: string;
      purpose: string;
    }> = [];
    for (const [name, client] of [
      ["alice", alice],
      ["bob", bob],
    ] as const) {
      client.page.on("request", (request) => {
        const pathname = new URL(request.url()).pathname;
        if (!pathname.startsWith("/api/v1/")) return;
        const key = `${name}:${request.method()}:${pathname}`;
        counts[key] = (counts[key] ?? 0) + 1;
        if (pathname.endsWith("/uploads/prepare")) {
          const input = request.postDataJSON() as (typeof prepares)[number];
          prepares.push({
            size: input.size,
            content_type: input.content_type,
            checksum_sha256: input.checksum_sha256,
            purpose: input.purpose,
          });
        }
      });
    }
    evidence.requests = counts;
    evidence.mediaOrigins = mediaOrigins;
    alice.page.on("response", async (response) => {
      if (new URL(response.url()).pathname === "/api/v1/media/token" && response.ok()) {
        const payload = (await response.json()) as { server_url: string };
        mediaOrigins.push(new URL(payload.server_url).origin);
      }
    });
    evidence.prepares = prepares;
    for (const type of ["image/png", "image/jpeg", "image/webp"]) {
      await uploadSyntheticImage(alice, info, type);
      const preview = bob.page.getByRole("button", {
        name: `Preview synthetic-${type.split("/")[1]}.${type === "image/jpeg" ? "jpg" : type.split("/")[1]}`,
        exact: true,
      });
      await expect(preview).toBeVisible();
      const image = preview.locator("img");
      await expect
        .poll(() => image.evaluate((node: HTMLImageElement) => node.naturalWidth))
        .toBe(96);
      await expect
        .poll(() => image.evaluate((node: HTMLImageElement) => node.naturalHeight))
        .toBe(192);
    }
    await stabilizationScreens(bob, info, "after-image");
    const contentBefore = Object.entries(counts).filter(
      ([key]) => key.startsWith("bob:") && key.endsWith("/content"),
    );
    await bob.page.getByRole("button", { name: "Preview synthetic-png.png", exact: true }).click();
    await expect(
      bob.page.getByRole("dialog", { name: "synthetic-png.png", exact: true }),
    ).toBeVisible();
    await stabilizationScreens(bob, info, "after-image-expanded");
    await bob.page.keyboard.press("Escape");
    expect(
      Object.entries(counts).filter(([key]) => key.startsWith("bob:") && key.endsWith("/content")),
    ).toEqual(contentBefore);
    expect(contentBefore.map(([, count]) => count)).toEqual([1, 1, 1]);
    evidence.stage = "images-complete";
    for (const duration of [2_000, 12_000]) {
      await alice.page.getByRole("button", { name: "Record voice message", exact: true }).click();
      await alice.page.getByRole("button", { name: "Start recording", exact: true }).click();
      await expect(
        alice.page.locator(".voice-recorder").getByRole("button", { name: "Stop", exact: true }),
      ).toBeVisible();
      await alice.page.waitForTimeout(duration);
      await alice.page
        .locator(".voice-recorder")
        .getByRole("button", { name: "Stop", exact: true })
        .click();
      await expect(alice.page.getByLabel("Voice message preview", { exact: true })).toBeVisible();
      await stabilizationScreens(alice, info, `after-voice-${duration}`);
      await alice.page.getByRole("button", { name: "Send", exact: true }).click();
      const received = bob.page.locator(".audio-attachment");
      await expect(received).toHaveCount(duration === 2_000 ? 1 : 2);
      await received
        .last()
        .getByRole("button", { name: /Load .* for playback/ })
        .click();
      await received
        .last()
        .locator("audio")
        .evaluate((audio: HTMLAudioElement) => audio.play());
      await expect
        .poll(() =>
          received
            .last()
            .locator("audio")
            .evaluate((audio: HTMLAudioElement) => audio.currentTime),
        )
        .toBeGreaterThan(0.1);
      await received
        .last()
        .locator("audio")
        .evaluate((audio: HTMLAudioElement) => audio.pause());
    }
    const voiceSizes = prepares
      .filter((entry) => entry.purpose === "voice_message")
      .map((entry) => entry.size);
    expect(voiceSizes).toHaveLength(2);
    expect(voiceSizes[1]).toBeGreaterThan(voiceSizes[0]!);
    evidence.voiceSizes = voiceSizes;
    evidence.stage = "voice-complete";
    const conversationHash = new URL(alice.page.url()).hash;
    await alice.page.getByRole("link", { name: "Settings", exact: true }).click();
    await alice.page.getByRole("link", { name: "Voice & audio" }).click();
    const availableInputs = await inputs(alice.page);
    const micA = availableInputs.find((device) => device.label.includes("ProbeMicA"))!;
    const availableOutputs = await outputs(alice.page);
    const outputA = availableOutputs.devices.find((device) =>
      device.label.includes("ProbeOutputA"),
    )!;
    await alice.page
      .getByRole("combobox", { name: "Microphone", exact: true })
      .selectOption(micA.id);
    await alice.page
      .getByRole("combobox", { name: "Speakers or headphones", exact: true })
      .selectOption(outputA.id);
    await observeMicrophoneCaptures(alice.page);
    await alice.page.getByRole("button", { name: "Test microphone", exact: true }).click();
    await expect
      .poll(async () =>
        Number(
          await alice.page
            .getByRole("meter", { name: "Microphone input level" })
            .getAttribute("aria-valuenow"),
        ),
      )
      .toBeGreaterThan(0);
    const monitor = alice.page.getByRole("checkbox", {
      name: "Monitor microphone locally",
      exact: true,
    });
    const initialProcessing = await capturedProcessing(alice.page);
    for (const [label, key] of [
      ["Echo cancellation", "echoCancellation"],
      ["Noise suppression", "noiseSuppression"],
    ] as const) {
      const toggle = alice.page.getByRole("checkbox", { name: label, exact: true });
      await expect(toggle).toBeEnabled();
      if (await toggle.isChecked()) await toggle.click();
      await expect(toggle).not.toBeChecked();
      await expect(async () => {
        expect((await capturedProcessing(alice.page)).settings[key]).toBe(false);
      }).toPass({ timeout: 15_000 });
    }
    evidence.processing = {
      initial: initialProcessing,
      routed: await capturedProcessing(alice.page),
    };
    await expect(monitor).not.toBeChecked();
    expectSilence((await captureOutputs()).a);
    await monitor.click();
    await expect(monitor).toBeChecked();
    const monitored = await captureRoutedOutput("a", 440);
    expectOutputTone(monitored.measured.a, 440);
    expectSilence(monitored.measured.b!);
    evidence.monitoring = {
      measured: monitored,
      processing: await capturedProcessing(alice.page),
      realtimeSenders: await senderState(alice.page),
    };
    expect((await senderState(alice.page)).peersCreated).toBe(0);
    await stabilizationScreens(alice, info, "after-microphone");
    await alice.page.getByRole("button", { name: "Stop test", exact: true }).click();
    await expect(monitor).not.toBeChecked();
    expect((await allCapturedTracks(alice.page)).every((state) => state === "ended")).toBe(true);
    expectSilence((await captureOutputs()).a);
    await alice.page.evaluate((hash) => {
      location.hash = hash;
    }, conversationHash);
    evidence.stage = "monitoring-complete";
    for (let cycle = 0; cycle < 3; cycle++) {
      await alice.page
        .getByRole("button", { name: "Start a call with Audio Bob", exact: true })
        .click();
      await expect(
        alice.page.getByRole("button", { name: "Hang up", exact: true }).first(),
      ).toBeVisible();
      await expect(
        bob.page.getByRole("dialog", { name: "Audio Alice is calling", exact: true }),
      ).toBeVisible();
      await bob.page.getByRole("button", { name: "Accept", exact: true }).click();
      await expect(alice.page.getByText("2 in room", { exact: true })).toBeVisible({
        timeout: 30_000,
      });
      await expect(bob.page.getByText("2 in room", { exact: true })).toBeVisible();
      await requireAudioFlow(bob.page);
      if (cycle === 0) {
        const callStarted = Date.now();
        await expect
          .poll(
            async () => {
              expect((await senderState(alice.page)).connected).toBeGreaterThan(0);
              expect((await senderState(bob.page)).connected).toBeGreaterThan(0);
              return Date.now() - callStarted;
            },
            { timeout: 330_000, intervals: [30_000] },
          )
          .toBeGreaterThanOrEqual(300_000);
        evidence.callDurationMs = Date.now() - callStarted;
        evidence.remoteTone = await measure(bob.page, "remote", 440);
        expectTone(evidence.remoteTone as Awaited<ReturnType<typeof measure>>, 440);
        await stabilizationScreens(alice, info, "after-call");
      }
      await alice.page.getByRole("button", { name: "Hang up", exact: true }).click();
      await expect(
        bob.page.getByRole("button", { name: "Hang up", exact: true }),
      ).not.toBeVisible();
    }
    let refreshed = false;
    evidence.stage = "rtc-complete";
    let round = 0;
    await expect
      .poll(
        async () => {
          if (!refreshed && Date.now() - started > 16 * 60_000) {
            await alice.page.context().setOffline(true);
            await alice.page.evaluate(() => window.dispatchEvent(new Event("offline")));
            await alice.page.waitForTimeout(2_000);
            await alice.page.context().setOffline(false);
            await alice.page.evaluate(() => window.dispatchEvent(new Event("online")));
            refreshed = true;
          }
          const message = `Synthetic stability round ${round++}`;
          const composer = alice.page.getByRole("textbox", {
            name: "Message Audio Bob",
            exact: true,
          });
          await composer.fill(message);
          await composer.press("Enter");
          await expect(bob.page.getByText(message, { exact: true })).toHaveCount(1, {
            timeout: 30_000,
          });
          return Date.now() - started;
        },
        { timeout: 1_900_000, intervals: [60_000] },
      )
      .toBeGreaterThanOrEqual(30 * 60_000 + 5_000);
    evidence.elapsedMs = Date.now() - started;
    evidence.rounds = round;
    evidence.refreshedAfterExpiry = refreshed;
    expect(counts["alice:POST:/api/v1/auth/refresh"]).toBeGreaterThanOrEqual(1);
    evidence.result = "PASS";
  } finally {
    await writeFile(
      info.outputPath("stabilization-evidence.json"),
      JSON.stringify(evidence, null, 2),
    );
    for (const [index, client] of clients.entries()) {
      await client.page
        .screenshot({ path: info.outputPath(`final-synthetic-client-${index}.png`) })
        .catch(() => undefined);
      await client.app.close();
    }
  }
});

test("real PulseAudio A/B microphones and receiver outputs switch during one LiveKit call", async ({
  browserName,
}, info) => {
  expect(browserName).toBe("chromium");
  if (process.env.ORBITCHAT_AUDIO_E2E !== "1")
    test.skip(true, "Private PulseAudio fixture required");
  test.setTimeout(360_000);
  const clients: Client[] = [];
  const evidence: Record<string, unknown> = {
    result: "FAIL",
    platform: process.platform,
    referencePCM: JSON.parse(process.env.ORBITCHAT_AUDIO_REFERENCE ?? "null"),
  };
  try {
    let alice = await launch("alice", (name) => info.outputPath(name));
    clients.push(alice);
    const bob = await launch("bob", (name) => info.outputPath(name));
    clients.push(bob);
    const launchState = await bob.app.evaluate(({ app, BrowserWindow }) => ({
      muted: app.commandLine.hasSwitch("mute-audio"),
      disableAudioOutput: app.commandLine.hasSwitch("disable-audio-output"),
      disableAudioInput: app.commandLine.hasSwitch("disable-audio-input"),
      fakeAudioDevice: app.commandLine.hasSwitch("use-fake-device-for-media-stream"),
      fakeAudioFile: app.commandLine.hasSwitch("use-file-for-fake-audio-capture"),
      webContentsMuted: BrowserWindow.getAllWindows()[0]?.webContents.isAudioMuted(),
    }));
    evidence.launch = launchState;
    expect(launchState.muted).toBe(false);
    expect(launchState.webContentsMuted).toBe(false);
    expect(launchState.fakeAudioDevice).toBe(false);
    expect(launchState.fakeAudioFile).toBe(false);
    const suffix = process.env.ORBITCHAT_E2E_RUN_ID!;
    await register(alice.page, `aa_${suffix}`, "Audio Alice");
    await register(bob.page, `ab_${suffix}`, "Audio Bob");
    await alice.page.getByRole("link", { name: "Settings", exact: true }).click();
    await alice.page.getByRole("link", { name: "Voice & audio" }).click();
    await expect
      .poll(
        async () =>
          (await inputs(alice.page)).filter((device) => /ProbeMic[AB]/.test(device.label)).length,
      )
      .toBe(2);
    const devices = await inputs(alice.page);
    const micA = devices.find((device) => device.label.includes("ProbeMicA"))!;
    const micB = devices.find((device) => device.label.includes("ProbeMicB"))!;
    expect(micA.id).toBeTruthy();
    expect(micB.id).toBeTruthy();
    expect(micA.id).not.toBe(micB.id);
    const select = alice.page.getByRole("combobox", { name: "Microphone" });
    await select.selectOption(micA.id);
    await expect(select).toHaveValue(micA.id);
    await observeMicrophoneCaptures(alice.page);
    await alice.page.getByRole("button", { name: "Test microphone" }).click();
    await expect(alice.page.getByRole("button", { name: "Stop test" })).toBeVisible();
    const meter = alice.page.getByRole("meter", { name: "Microphone input level" });
    await expect
      .poll(async () => Number(await meter.getAttribute("aria-valuenow")))
      .toBeGreaterThan(0);
    const fullLevel = Number(await meter.getAttribute("aria-valuenow"));
    await setInputGain("a", 0);
    await expect(alice.page.getByText("No input signal", { exact: true })).toBeVisible();
    await setInputGain("a", 25);
    await expect
      .poll(async () => Number(await meter.getAttribute("aria-valuenow")))
      .toBeGreaterThan(0);
    const quietLevel = Number(await meter.getAttribute("aria-valuenow"));
    expect(quietLevel).toBeLessThan(fullLevel);
    await setInputGain("a", 100);
    await expect
      .poll(async () => Number(await meter.getAttribute("aria-valuenow")))
      .toBeGreaterThan(quietLevel);
    evidence.meter = { fullLevel, quietLevel, silence: 0 };
    const localA = await measure(alice.page, "local", 440);
    evidence.local = { A: localA };
    expect(localA.deviceId).toBe(micA.id);
    expectTone(localA, 440);
    await alice.page.getByRole("button", { name: "Stop test" }).click();
    await expect
      .poll(() =>
        alice.page.evaluate(() =>
          (
            window as typeof window & { __audioTestTracks?: MediaStreamTrack[] }
          ).__audioTestTracks?.every((track) => track.readyState === "ended"),
        ),
      )
      .toBe(true);
    await select.selectOption(micB.id);
    await alice.page.getByRole("button", { name: "Test microphone" }).click();
    await expect(alice.page.getByRole("button", { name: "Stop test" })).toBeVisible();
    await expect
      .poll(async () => Number(await meter.getAttribute("aria-valuenow")))
      .toBeGreaterThan(0);
    const localB = await measure(alice.page, "local", 880);
    evidence.local = { A: localA, B: localB };
    expect(localB.deviceId).toBe(micB.id);
    expectTone(localB, 880);
    await alice.page.getByRole("button", { name: "Stop test" }).click();
    await expect
      .poll(() =>
        alice.page.evaluate(() =>
          (
            window as typeof window & { __audioTestTracks?: MediaStreamTrack[] }
          ).__audioTestTracks?.every((track) => track.readyState === "ended"),
        ),
      )
      .toBe(true);
    evidence.local = { A: localA, B: localB, stopped: true, devices };

    const aliceOutputDevices = await outputs(alice.page);
    expect(aliceOutputDevices.supported).toBe(true);
    const preferredOutput = aliceOutputDevices.devices.find((device) =>
      device.label.includes("ProbeOutputB"),
    );
    expect(preferredOutput?.id).toBeTruthy();
    const settingsOutput = alice.page.getByRole("combobox", { name: "Speakers or headphones" });
    await settingsOutput.selectOption(preferredOutput!.id);
    await expect(settingsOutput).toHaveValue(preferredOutput!.id);
    const profileBefore = await alice.app.evaluate(({ app }) => app.getPath("userData"));
    expect(profileBefore).toBe(info.outputPath("alice-user-data"));
    expect((await senderState(alice.page)).connected).toBe(0);
    await alice.app.close();
    clients.splice(clients.indexOf(alice), 1);
    alice = await launch("alice", (name) => info.outputPath(name));
    clients.push(alice);
    const profileAfter = await alice.app.evaluate(({ app }) => app.getPath("userData"));
    expect(profileAfter).toBe(profileBefore);
    let authentication = "restored";
    if (await alice.page.getByLabel("Email or username").isVisible()) {
      authentication = "signed in again";
      await alice.page.getByLabel("Email or username").fill(`aa_${suffix}`);
      await alice.page.getByLabel("Password").fill(password);
      await alice.page.locator(".auth-submit").click();
    }
    await expect(alice.page.getByRole("heading", { name: /All friends/ })).toBeVisible();
    await alice.page.getByRole("link", { name: "Settings", exact: true }).click();
    await alice.page.getByRole("link", { name: "Voice & audio" }).click();
    await expect
      .poll(async () => (await inputs(alice.page)).some((device) => device.id === micB.id))
      .toBe(true);
    const persistedSelect = alice.page.getByRole("combobox", { name: "Microphone" });
    await expect(persistedSelect).toHaveValue(micB.id);
    await expect(alice.page.getByRole("combobox", { name: "Speakers or headphones" })).toHaveValue(
      preferredOutput!.id,
    );
    await observeMicrophoneCaptures(alice.page);
    const repeatedMeasurements = [];
    for (let attempt = 0; attempt < 3; attempt++) {
      await alice.page.getByRole("button", { name: "Test microphone" }).click();
      await expect(alice.page.getByRole("button", { name: "Stop test" })).toBeVisible();
      const live = await measure(alice.page, "local", 880);
      expect(live.deviceId).toBe(micB.id);
      expectTone(live, 880);
      repeatedMeasurements.push(live);
      await alice.page.getByRole("button", { name: "Stop test" }).click();
      await expect.poll(async () => (await allCapturedTracks(alice.page)).length).toBe(attempt + 1);
      await expect
        .poll(async () => (await allCapturedTracks(alice.page)).every((state) => state === "ended"))
        .toBe(true);
    }
    const idleSenders = await senderState(alice.page);
    expect(idleSenders).toMatchObject({ connected: 0, publications: 0, liveAudioSenders: 0 });
    await alice.page.getByRole("button", { name: "Test microphone" }).click();
    await expect(alice.page.getByRole("button", { name: "Stop test" })).toBeVisible();
    const activeOnClose = await measure(alice.page, "local", 880);
    expectTone(activeOnClose, 880);
    expect((await allCapturedTracks(alice.page)).at(-1)).toBe("live");
    await alice.page.getByRole("link", { name: "Home and direct messages" }).click();
    await expect
      .poll(async () => (await allCapturedTracks(alice.page)).every((state) => state === "ended"))
      .toBe(true);
    const afterSettingsClose = await senderState(alice.page);
    expect(afterSettingsClose).toMatchObject({
      connected: 0,
      publications: 0,
      liveAudioSenders: 0,
    });
    evidence.restart = {
      launches: 2,
      sameProfile: profileBefore === profileAfter,
      authentication,
      selectedMicrophoneB: true,
      selectedOutputB: true,
      repeatedStarts: repeatedMeasurements.length,
      repeatedStops: repeatedMeasurements.length,
      repeatedMeasurements,
      activeOnClose,
      capturedStatesAfterClose: await allCapturedTracks(alice.page),
      idleSenders,
      afterSettingsClose,
      callJoins: 0,
    };

    const idleOutputs = await captureOutputs();
    evidence.output = { idle: idleOutputs };
    expectSilence(idleOutputs.a);
    expectSilence(idleOutputs.b!);

    await alice.page.getByRole("link", { name: "Settings", exact: true }).click();
    await alice.page.getByRole("link", { name: "Voice & audio" }).click();
    await persistedSelect.selectOption(micA.id);
    await alice.page.getByRole("button", { name: "Add a community" }).click();
    await alice.page.getByRole("button", { name: /Create a community/ }).click();
    await alice.page.getByLabel("Community name").fill("Audio Lab");
    await alice.page.getByRole("button", { name: "Create community", exact: true }).click();
    await alice.page.getByRole("button", { name: "Create channel", exact: true }).click();
    await alice.page.getByLabel("Channel name").fill("probe-room");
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
    await alice.page.getByRole("link", { name: "probe-room", exact: true }).click();
    await bob.page.getByRole("link", { name: "probe-room", exact: true }).click();
    await expect(bob.page).toHaveURL(alice.page.url());
    evidence.room = { channel: "probe-room", sameRoom: true, membership: "invitation" };
    await alice.page.getByRole("button", { name: "Join room", exact: true }).click();
    await bob.page.getByRole("button", { name: "Join room", exact: true }).click();
    await bob.page.getByRole("button", { name: "Mute", exact: true }).click();
    await expect(bob.page.getByRole("button", { name: "Unmute", exact: true })).toBeVisible();
    await expect(alice.page.getByText("2 in room", { exact: true })).toBeAttached({
      timeout: 30_000,
    });
    await expect(
      bob.page.getByRole("article", { name: /^Audio Alice, microphone on/ }),
    ).toBeVisible();
    await requireAudioFlow(bob.page);
    const before = await senderState(alice.page);
    expect(before.connected).toBeGreaterThan(0);
    expect(before.publications).toBe(1);
    const remoteA = await measure(bob.page, "remote", 440);
    evidence.call = { remoteA, before };
    expectTone(remoteA, 440);
    await alice.page.getByRole("button", { name: "Call device settings" }).click();
    const processingDialog = alice.page.getByRole("dialog", { name: "Call devices" });
    await expect
      .poll(async () =>
        Number(
          await alice.page
            .getByRole("meter", { name: "Microphone input level" })
            .getAttribute("aria-valuenow"),
        ),
      )
      .toBeGreaterThan(0);
    const processingEvidence: Record<string, unknown> = {
      initial: await capturedProcessing(alice.page),
    };
    evidence.processing = processingEvidence;
    const noise = processingDialog.getByRole("checkbox", { name: "Noise suppression" });
    await noise.click();
    await expect(noise).toBeChecked();
    await expect(
      alice.page.getByText("Microphone processing is unavailable on this device."),
    ).toBeVisible();
    processingEvidence.unsupportedCombination = await capturedProcessing(alice.page);
    for (const [label, key] of [
      ["Echo cancellation", "echoCancellation"],
      ["Noise suppression", "noiseSuppression"],
    ] as const) {
      const toggle = processingDialog.getByRole("checkbox", { name: label });
      await expect(toggle).toBeEnabled();
      await expect(toggle).toBeChecked();
      await toggle.click();
      await expect(toggle).not.toBeChecked();
      await expect
        .poll(async () => (await capturedProcessing(alice.page)).settings[key])
        .toBe(false);
      processingEvidence[`${key}Off`] = await capturedProcessing(alice.page);
    }
    for (const [label, key] of [
      ["Noise suppression", "noiseSuppression"],
      ["Echo cancellation", "echoCancellation"],
    ] as const) {
      const toggle = processingDialog.getByRole("checkbox", { name: label });
      await toggle.click();
      await expect(toggle).toBeChecked();
      await expect
        .poll(async () => (await capturedProcessing(alice.page)).settings[key])
        .toBe(true);
      processingEvidence[`${key}On`] = await capturedProcessing(alice.page);
    }
    evidence.processing = processingEvidence;
    await processingDialog
      .getByRole("combobox", { name: "Sensitivity mode" })
      .selectOption("manual");
    const threshold = processingDialog.getByRole("slider", { name: "Activation threshold" });
    await threshold.fill("50");
    await expect(alice.page.getByText("Transmission inactive", { exact: true })).toBeVisible();
    await expect.poll(async () => (await senderState(alice.page)).liveAudioSenders).toBe(0);
    await expect.poll(() => remoteInputRms(bob.page)).toBeLessThan(0.005);
    const closed = {
      threshold: 50,
      sender: await senderState(alice.page),
      remoteRms: await remoteInputRms(bob.page),
    };
    await threshold.fill("1");
    await expect(alice.page.getByText("Transmission active", { exact: true })).toBeVisible();
    await expect.poll(async () => (await senderState(alice.page)).liveAudioSenders).toBe(1);
    let openRemoteRms = 0;
    await expect
      .poll(async () => {
        openRemoteRms = await remoteInputRms(bob.page);
        return openRemoteRms;
      })
      .toBeGreaterThan(0.005);
    evidence.sensitivity = {
      closed,
      open: { threshold: 1, sender: await senderState(alice.page), remoteRms: openRemoteRms },
    };
    await processingDialog.getByRole("button", { name: "Done" }).click();
    const availableOutputs = await outputs(bob.page);
    evidence.output = { idle: idleOutputs, available: availableOutputs };
    expect(availableOutputs.supported).toBe(true);
    const outputA = availableOutputs.devices.find((device) =>
      device.label.includes("ProbeOutputA"),
    );
    const outputB = availableOutputs.devices.find((device) =>
      device.label.includes("ProbeOutputB"),
    );
    expect(outputA?.id).toBeTruthy();
    expect(outputB?.id).toBeTruthy();
    expect(outputA!.id).not.toBe(outputB!.id);
    await alice.page.getByRole("button", { name: "Call device settings" }).click();
    const callDevices = alice.page.getByRole("dialog", { name: "Call devices" });
    await callDevices.getByRole("combobox", { name: "Microphone" }).selectOption(micB.id);
    await expect(callDevices.getByRole("combobox", { name: "Microphone" })).toHaveValue(micB.id);
    await callDevices.getByRole("button", { name: "Done" }).click();
    await requireAudioFlow(bob.page);
    const remoteB = await measure(bob.page, "remote", 880);
    evidence.call = { remoteA, remoteB, before };
    expectTone(remoteB, 880);
    await bob.page.getByRole("button", { name: "Call device settings" }).click();
    const receiverDevices = bob.page.getByRole("dialog", { name: "Call devices" });
    const receiverOutput = receiverDevices.getByRole("combobox", { name: "Output" });
    await expect(receiverOutput).toBeEnabled();
    await receiverOutput.selectOption(outputA!.id);
    await expect(receiverOutput).toHaveValue(outputA!.id);
    await expect.poll(async () => (await remoteSink(bob.page)).sinkId).toBe(outputA!.id);
    await receiverDevices.getByRole("button", { name: "Done" }).click();
    const playbackAStart = await remoteSink(bob.page);
    const routedA = await captureRoutedOutput("a", 880);
    const renderedA = routedA.measured;
    const playbackAEnd = await remoteSink(bob.page);
    evidence.output = {
      idle: idleOutputs,
      available: availableOutputs,
      before: renderedA,
      capturesA: routedA.captures,
      playbackAStart,
      sinkBefore: playbackAEnd,
    };
    await bob.page.getByRole("button", { name: "Call device settings" }).click();
    await receiverOutput.selectOption(outputB!.id);
    await expect(receiverOutput).toHaveValue(outputB!.id);
    await expect.poll(async () => (await remoteSink(bob.page)).sinkId).toBe(outputB!.id);
    await receiverDevices.getByRole("button", { name: "Done" }).click();
    const playbackBStart = await remoteSink(bob.page);
    const routedB = await captureRoutedOutput("b", 880);
    const renderedB = routedB.measured;
    const playbackBEnd = await remoteSink(bob.page);
    evidence.output = {
      idle: idleOutputs,
      available: availableOutputs,
      before: renderedA,
      after: renderedB,
      capturesA: routedA.captures,
      capturesB: routedB.captures,
      playbackAStart,
      sinkBefore: playbackAEnd,
      playbackBStart,
      sinkAfter: playbackBEnd,
      aliceAudio: await audioElements(alice.page),
      bobAudio: await audioElements(bob.page),
      rejoined: false,
    };
    expect(playbackAEnd).toMatchObject({
      sinkId: outputA!.id,
      paused: false,
      muted: false,
      tracks: 1,
    });
    expect(playbackAEnd.currentTime).toBeGreaterThan(playbackAStart.currentTime);
    expect(playbackBEnd).toMatchObject({
      sinkId: outputB!.id,
      paused: false,
      muted: false,
      tracks: 1,
    });
    expect(playbackBEnd.currentTime).toBeGreaterThan(playbackBStart.currentTime);
    expectPulseRoute(renderedA, "a");
    expectPulseRoute(renderedB, "b");
    expectOutputTone(renderedA.a, 880);
    expectSilence(renderedA.b!);
    expectSilence(renderedB.a);
    expectOutputTone(renderedB.b!, 880);
    const after = await senderState(alice.page);
    expect(after.connected).toBe(before.connected);
    expect(after.connectedIds).toEqual(before.connectedIds);
    expect(after.peersCreated).toBe(before.peersCreated);
    expect(after.publications).toBe(before.publications);
    expect(after.packets).toBeGreaterThan(before.packets);
    const bTracksBeforeRemoval = await capturedTracks(alice.page, micB.id);
    expect(bTracksBeforeRemoval.length).toBeGreaterThan(0);
    const microphoneRemoval = await removeDevice("microphone-b");
    evidence.removal = { microphone: microphoneRemoval };
    expect(microphoneRemoval.defaults.source).toBe("probe_mic_a");
    await expect
      .poll(async () =>
        (await inputs(alice.page)).some((device) => device.label.includes("ProbeMicB")),
      )
      .toBe(false);
    await expect
      .poll(async () =>
        (await capturedTracks(alice.page, micB.id)).every((state) => state === "ended"),
      )
      .toBe(true);
    const fallbackTrack = await alice.page.evaluate(async () => {
      const peers = (window as typeof window & { __orbitPeers?: RTCPeerConnection[] }).__orbitPeers;
      const track = peers
        ?.filter((peer) => peer.connectionState === "connected")
        .flatMap((peer) => peer.getSenders())
        .find((sender) => sender.track?.kind === "audio")?.track;
      const available = (await navigator.mediaDevices.enumerateDevices()).filter(
        (device) => device.kind === "audioinput",
      );
      const defaultInput = available.find((device) => device.label === "Default");
      const inputA = available.find((device) => device.label === "ProbeMicA");
      const settings = track?.getSettings();
      return {
        state: track?.readyState,
        enabled: track?.enabled,
        muted: track?.muted,
        deviceId: settings?.deviceId,
        sampleRate: settings?.sampleRate,
        channelCount: settings?.channelCount,
        defaultId: defaultInput?.deviceId,
        aId: inputA?.deviceId,
      };
    });
    await requireAudioFlow(bob.page);
    const remoteAfterMicRemoval = await measure(bob.page, "remote", 440);
    const afterMicRemoval = await senderState(alice.page);
    evidence.removal = {
      microphone: {
        ...microphoneRemoval,
        fallbackTrack,
        oldTrackStates: await capturedTracks(alice.page, micB.id),
        remote: remoteAfterMicRemoval,
        sender: afterMicRemoval,
      },
    };
    expect(fallbackTrack.state).toBe("live");
    expect(fallbackTrack.enabled).toBe(true);
    expect(fallbackTrack.muted).toBe(false);
    expect(fallbackTrack.deviceId).toBeTruthy();
    expect(fallbackTrack.deviceId).not.toBe(micB.id);
    expect(fallbackTrack.aId).toBe(micA.id);
    expect(fallbackTrack.defaultId).toBeTruthy();
    expect([micA.id, fallbackTrack.defaultId]).toContain(fallbackTrack.deviceId);
    expectTone(remoteAfterMicRemoval, 440);
    expect(afterMicRemoval.connectedIds).toEqual(before.connectedIds);
    expect(afterMicRemoval.peersCreated).toBe(before.peersCreated);
    expect(afterMicRemoval.publications).toBe(1);
    expect(afterMicRemoval.liveAudioSenders).toBe(1);
    expect(afterMicRemoval.packets).toBeGreaterThan(after.packets);
    await alice.page.getByRole("button", { name: "Call device settings" }).click();
    const fallbackMic = alice.page.getByRole("dialog", { name: "Call devices" });
    const fallbackMicSelect = fallbackMic.getByRole("combobox", { name: "Microphone" });
    await expect
      .poll(async () =>
        [micA.id, fallbackTrack.defaultId].includes(await fallbackMicSelect.inputValue()),
      )
      .toBe(true);
    await expect(fallbackMicSelect.locator('option:has-text("ProbeMicB")')).toHaveCount(0);
    await expect(
      fallbackMic.getByText("Preferred device unavailable; using an available device.").first(),
    ).toBeVisible();
    await fallbackMic.getByRole("button", { name: "Done" }).click();
    const outputRemoval = await removeDevice("output-b");
    expect(outputRemoval.defaults.sink).toBe("probe_output_a");
    const defaultOutput = availableOutputs.devices.find((device) => device.label === "Default");
    expect(defaultOutput?.id).toBeTruthy();
    await expect
      .poll(async () =>
        (await outputs(bob.page)).devices.some((device) => device.label.includes("ProbeOutputB")),
      )
      .toBe(false);
    await bob.page.getByRole("button", { name: "Call device settings" }).click();
    const fallbackOutput = bob.page.getByRole("dialog", { name: "Call devices" });
    const fallbackOutputSelect = fallbackOutput.getByRole("combobox", { name: "Output" });
    await expect
      .poll(async () =>
        [outputA!.id, defaultOutput!.id].includes(await fallbackOutputSelect.inputValue()),
      )
      .toBe(true);
    await expect(fallbackOutputSelect.locator('option:has-text("ProbeOutputB")')).toHaveCount(0);
    await expect(
      fallbackOutput.getByText("Preferred device unavailable; using an available device.").first(),
    ).toBeVisible();
    await fallbackOutput.getByRole("button", { name: "Done" }).click();
    await expect
      .poll(async () =>
        [outputA!.id, defaultOutput!.id].includes((await remoteSink(bob.page)).sinkId),
      )
      .toBe(true);
    const fallbackPlaybackStart = await remoteSink(bob.page);
    const fallbackCapture = await captureRoutedOutput("a", 440);
    const routedFallback = fallbackCapture.measured;
    const fallbackPlaybackEnd = await remoteSink(bob.page);
    const afterOutputRemoval = await senderState(alice.page);
    evidence.removal = {
      ...(evidence.removal as object),
      output: outputRemoval,
      routedFallback,
      capturesFallback: fallbackCapture.captures,
      fallbackPlaybackStart,
      fallbackPlaybackEnd,
      afterOutputRemoval,
    };
    expect(routedFallback.b).toBeNull();
    expectPulseRoute(routedFallback, "a");
    expectOutputTone(routedFallback.a, 440);
    expectSilence(routedFallback.other);
    expect(fallbackPlaybackEnd).toMatchObject({ paused: false, muted: false, tracks: 1 });
    expect(fallbackPlaybackEnd.currentTime).toBeGreaterThan(fallbackPlaybackStart.currentTime);
    expect(afterOutputRemoval.connectedIds).toEqual(before.connectedIds);
    expect(afterOutputRemoval.peersCreated).toBe(before.peersCreated);
    expect(afterOutputRemoval.publications).toBe(1);
    expect(afterOutputRemoval.packets).toBeGreaterThan(afterMicRemoval.packets);
    await expect(alice.page.getByText("2 in room", { exact: true })).toBeAttached();
    await expect(
      bob.page.getByRole("article", { name: /^Audio Alice, microphone on/ }),
    ).toBeVisible();
    evidence.call = { remoteA, remoteB, remoteAfterMicRemoval, before, after, rejoined: false };
    await alice.page.getByRole("button", { name: "Leave", exact: true }).click();
    const ended = await senderState(alice.page);
    evidence.call = { remoteA, remoteB, before, after, ended, rejoined: false };
    expect(ended.connected).toBe(0);
    expect(ended.publications).toBe(0);
    expect(ended.liveAudioSenders).toBe(0);
    await bob.page.getByRole("button", { name: "Leave", exact: true }).click();
    await expect(bob.page.getByRole("button", { name: "Join room" })).toBeVisible();
    const stoppedOutputs = await captureOutputs();
    evidence.output = { ...(evidence.output as object), stopped: stoppedOutputs };
    expectSilence(stoppedOutputs.a);
    expect(stoppedOutputs.b).toBeNull();
    expectSilence(stoppedOutputs.other);
    evidence.result = "PASS";
  } finally {
    const fingerprint = {} as Record<string, string>;
    for (const file of [
      "src/renderer/services/livekit/LiveKitCallAdapter.ts",
      "src/renderer/services/livekit/BrowserMediaDevicesService.ts",
      "src/renderer/services/livekit/browser-driver.ts",
      "tests/e2e/visual/audio-devices.spec.ts",
      "testinfra/virtual-devices/audio-fixture.mjs",
      "scripts/run-audio-e2e.mjs",
    ])
      fingerprint[file] = createHash("sha256")
        .update(await readFile(path.join(root, file)))
        .digest("hex");
    evidence.sourceSha256 = fingerprint;
    await writeFile(
      info.outputPath("audio-e2e-evidence.json"),
      JSON.stringify(
        evidence,
        (key, value: unknown) =>
          ["id", "deviceId", "sinkId", "aId", "defaultId"].includes(key) &&
          typeof value === "string"
            ? `sha256:${createHash("sha256").update(value).digest("hex").slice(0, 16)}`
            : value,
        2,
      ),
    );
    for (const client of clients.reverse()) await client.app.close();
  }
});

test("push-to-talk sends the synthetic microphone tone only while held", async ({
  browserName,
}, info) => {
  expect(browserName).toBe("chromium");
  if (process.env.ORBITCHAT_AUDIO_E2E !== "1")
    test.skip(true, "Private PulseAudio fixture required");
  test.setTimeout(360_000);
  const clients: Client[] = [];
  const evidence: Record<string, unknown> = {
    result: "FAIL",
    platform: process.platform,
    display: process.env.ORBITCHAT_TEST_DISPLAY ?? "unavailable",
    referencePCM: JSON.parse(process.env.ORBITCHAT_AUDIO_REFERENCE ?? "null"),
  };
  try {
    const alice = await launch("ptt-alice", (name) => info.outputPath(name), true);
    clients.push(alice);
    const bob = await launch("ptt-bob", (name) => info.outputPath(name), true);
    clients.push(bob);
    const suffix = process.env.ORBITCHAT_E2E_RUN_ID!;
    await register(alice.page, `pa_${suffix}`, "Audio Alice");
    await register(bob.page, `pb_${suffix}`, "Audio Bob");

    await alice.page.getByRole("link", { name: "Settings", exact: true }).click();
    await alice.page.getByRole("link", { name: "Voice & audio" }).click();
    const pushToTalk = alice.page.getByRole("checkbox", { name: "Enable push to talk" });
    await expect(pushToTalk).not.toBeChecked();
    await pushToTalk.check();
    await expect(pushToTalk).toBeChecked();
    await alice.page.getByRole("link", { name: "Home and direct messages" }).click();

    await alice.page.getByRole("button", { name: "Add a community", exact: true }).click();
    await alice.page.getByRole("button", { name: /Create a community/ }).click();
    await alice.page.getByLabel("Community name").fill("PTT Lab");
    await alice.page.getByRole("button", { name: "Create community", exact: true }).click();
    await alice.page.getByRole("button", { name: "Create channel", exact: true }).click();
    await alice.page.getByLabel("Channel name").fill("ptt-room");
    await alice.page.getByLabel("Channel type").selectOption("voice");
    await alice.page.getByRole("button", { name: "Create", exact: true }).click();
    await expect(alice.page.getByText("Channel created.")).toBeVisible();
    await alice.page.keyboard.press("Escape");
    await alice.page.getByRole("button", { name: "Invitations", exact: true }).click();
    await alice.page.getByLabel("Invitation expiry").selectOption("never");
    await alice.page.getByRole("button", { name: "Create invitation", exact: true }).click();
    const code = await alice.page.getByLabel("Invitation code").inputValue();
    await alice.page.keyboard.press("Escape");
    await bob.page.getByRole("button", { name: "Add a community", exact: true }).click();
    await bob.page.getByRole("button", { name: /Join with an invitation/ }).click();
    await bob.page.getByLabel("Invitation code").fill(code);
    await bob.page.getByRole("button", { name: "Join community", exact: true }).click();
    await alice.page.getByRole("link", { name: "ptt-room", exact: true }).click();
    await bob.page.getByRole("link", { name: "ptt-room", exact: true }).click();
    await expect(bob.page).toHaveURL(alice.page.url());
    await alice.page.getByRole("button", { name: "Join room", exact: true }).click();
    await bob.page.getByRole("button", { name: "Join room", exact: true }).click();
    await bob.page.getByRole("button", { name: "Mute", exact: true }).click();
    await expect(bob.page.getByRole("button", { name: "Unmute", exact: true })).toBeVisible();
    await expect(alice.page.getByText("2 in room", { exact: true })).toBeAttached({
      timeout: 30_000,
    });
    const pttOutputDevices = await outputs(bob.page);
    expect(pttOutputDevices.supported).toBe(true);
    const pttOutput = pttOutputDevices.devices.find((device) =>
      device.label.toLowerCase().includes("probeother"),
    );
    expect(pttOutput?.id).toBeTruthy();
    await bob.page.getByRole("button", { name: "Call device settings" }).click();
    const receiverDevices = bob.page.getByRole("dialog", { name: "Call devices" });
    const receiverOutput = receiverDevices.getByRole("combobox", { name: "Output" });
    await expect(receiverOutput).toBeEnabled();
    await receiverOutput.selectOption(pttOutput!.id);
    await expect(receiverOutput).toHaveValue(pttOutput!.id);
    await receiverDevices.getByRole("button", { name: "Done" }).click();
    await alice.page.bringToFront();
    await expect.poll(() => alice.page.evaluate(() => document.hasFocus())).toBe(true);
    await expect(alice.page.getByText("Hold V", { exact: true })).toBeVisible();

    const closedBefore = {
      sender: await senderState(alice.page),
      remoteRms: await remoteInputRms(bob.page),
      output: await captureOutputs(),
    };
    expect(closedBefore.sender.liveAudioSenders).toBe(0);
    expect(closedBefore.remoteRms).toBeLessThan(0.005);
    expectSilence(closedBefore.output.other);

    await alice.page.keyboard.down("v");
    await expect(alice.page.getByText("Transmitting", { exact: true })).toBeVisible();
    const activeFlow = await requireAudioFlow(bob.page);
    const heldTone = await measure(bob.page, "remote", 440);
    expectTone(heldTone, 440);
    const heldOutput = await captureOutputs();
    evidence.heldToneCheck = { remote: heldTone, output: heldOutput };
    expectOutputTone(heldOutput.other, 440);

    await alice.page.keyboard.up("v");
    await expect(alice.page.getByText("Hold V", { exact: true })).toBeVisible();
    await expect.poll(() => remoteInputRms(bob.page)).toBeLessThan(0.005);
    const keyUpOutput = await captureOutputs();
    expectSilence(keyUpOutput.other);

    await alice.page.keyboard.down("v");
    await expect(alice.page.getByText("Transmitting", { exact: true })).toBeVisible();
    await requireAudioFlow(bob.page);
    const beforeMuteTone = await measure(bob.page, "remote", 440);
    expectTone(beforeMuteTone, 440);
    await alice.page.getByRole("button", { name: "Mute", exact: true }).click();
    await expect(alice.page.getByRole("button", { name: "Unmute", exact: true })).toBeVisible();
    await expect.poll(() => remoteInputRms(bob.page)).toBeLessThan(0.005);
    const mutedOutput = await captureOutputs();
    expectSilence(mutedOutput.other);
    await alice.page.keyboard.up("v");
    await alice.page.getByRole("button", { name: "Unmute", exact: true }).click();
    await expect(alice.page.getByText("Hold V", { exact: true })).toBeVisible();

    await alice.page.keyboard.down("v");
    await expect(alice.page.getByText("Transmitting", { exact: true })).toBeVisible();
    await requireAudioFlow(bob.page);
    const afterUnmuteTone = await measure(bob.page, "remote", 440);
    expectTone(afterUnmuteTone, 440);
    await alice.page.keyboard.up("v");
    await expect(alice.page.getByText("Hold V", { exact: true })).toBeVisible();
    await expect.poll(() => remoteInputRms(bob.page)).toBeLessThan(0.005);

    await alice.page.keyboard.down("v");
    await expect(alice.page.getByText("Transmitting", { exact: true })).toBeVisible();
    await requireAudioFlow(bob.page);
    const beforeBlurTone = await measure(bob.page, "remote", 440);
    expectTone(beforeBlurTone, 440);
    const bobWindowId = await bob.app.evaluate(({ BrowserWindow }) => {
      const nativeWindowHandle = BrowserWindow.getAllWindows()[0]?.getNativeWindowHandle();
      return nativeWindowHandle?.readUInt32LE(0);
    });
    if (bobWindowId === undefined) throw new Error("Bob Electron window has no native window ID");
    execFileSync("xdotool", ["windowactivate", "--sync", String(bobWindowId)], {
      stdio: "ignore",
      timeout: 5_000,
    });
    const activeWindowId = execFileSync("xdotool", ["getactivewindow"], {
      encoding: "utf8",
      timeout: 5_000,
    }).trim();
    evidence.focusHandoff = {
      bobWindowId,
      activeWindowId,
      activeWindowPid: execFileSync("xdotool", ["getwindowpid", activeWindowId], {
        encoding: "utf8",
        timeout: 5_000,
      }).trim(),
      activeWindowName: execFileSync("xdotool", ["getwindowname", activeWindowId], {
        encoding: "utf8",
        timeout: 5_000,
      }).trim(),
      aliceFocused: await alice.app.evaluate(
        ({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]?.isFocused() ?? false,
      ),
      bobFocused: await bob.app.evaluate(
        ({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]?.isFocused() ?? false,
      ),
      aliceDocumentHasFocus: await alice.page.evaluate(() => document.hasFocus()),
    };
    console.log(`PTT focus handoff: ${JSON.stringify(evidence.focusHandoff)}`);
    await expect
      .poll(() =>
        alice.app.evaluate(
          ({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]?.isFocused() ?? false,
        ),
      )
      .toBe(false);
    await expect(alice.page.getByText("Hold V", { exact: true })).toBeVisible();
    await expect.poll(() => remoteInputRms(bob.page)).toBeLessThan(0.005);
    const blurOutput = await captureOutputs();
    expectSilence(blurOutput.other);

    await alice.page.getByRole("button", { name: "Leave", exact: true }).click();
    await bob.page.getByRole("button", { name: "Leave", exact: true }).click();
    const stoppedOutput = await captureOutputs();
    expectSilence(stoppedOutput.other);
    evidence.result = "PASS";
    evidence.ptt = {
      shortcut: "KeyV",
      closedBefore,
      held: { activeFlow, tone: heldTone, output: heldOutput.other },
      keyUp: { remoteRms: await remoteInputRms(bob.page), output: keyUpOutput.other },
      mute: { precedingTone: beforeMuteTone, output: mutedOutput.other },
      unmuteTone: afterUnmuteTone,
      blur: { precedingTone: beforeBlurTone, output: blurOutput.other },
      stopped: stoppedOutput.other,
    };
  } finally {
    const sourceSha256: Record<string, string> = {};
    for (const file of [
      "src/renderer/features/calls/CallView.tsx",
      "src/renderer/features/calls/push-to-talk.ts",
      "src/renderer/services/livekit/LiveKitCallAdapter.ts",
      "tests/e2e/visual/audio-devices.spec.ts",
      "testinfra/virtual-devices/audio-fixture.mjs",
      "scripts/run-audio-e2e.mjs",
    ])
      sourceSha256[file] = createHash("sha256")
        .update(await readFile(path.join(root, file)))
        .digest("hex");
    evidence.sourceSha256 = sourceSha256;
    await writeFile(
      info.outputPath("ptt-e2e-evidence.json"),
      JSON.stringify(
        evidence,
        (key, value: unknown) =>
          key === "deviceId" && typeof value === "string"
            ? `sha256:${createHash("sha256").update(value).digest("hex").slice(0, 16)}`
            : value,
        2,
      ),
    );
    for (const client of clients.reverse()) await client.app.close();
  }
});
