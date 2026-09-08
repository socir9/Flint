import { expect, type Page, type TestInfo } from "@playwright/test";
import { writeFile } from "node:fs/promises";

// Observes real peer connections; does not replace media, stats or signaling.
export async function observeAudio(page: Page) {
  await page.evaluate(() => {
    const target = window as typeof window & { __orbitPeers?: RTCPeerConnection[] };
    target.__orbitPeers = [];
    const Native = window.RTCPeerConnection;
    window.RTCPeerConnection = class extends Native {
      constructor(configuration?: RTCConfiguration) {
        super(configuration);
        target.__orbitPeers!.push(this);
      }
    };
  });
}
export async function receivedAudio(page: Page) {
  return page.evaluate(async () => {
    const target = window as typeof window & { __orbitPeers?: RTCPeerConnection[] };
    const sum = { packets: 0, bytes: 0, samples: 0, concealed: 0, energy: 0 };
    for (const peer of target.__orbitPeers ?? []) {
      if (peer.connectionState === "closed") continue;
      const report = await peer.getStats();
      report.forEach((entry: Record<string, unknown>) => {
        if (entry.type !== "inbound-rtp" || (entry.kind ?? entry.mediaType) !== "audio") return;
        sum.packets += Number(entry.packetsReceived ?? 0);
        sum.bytes += Number(entry.bytesReceived ?? 0);
        sum.samples += Number(entry.totalSamplesReceived ?? 0);
        sum.concealed += Number(entry.concealedSamples ?? 0);
        sum.energy += Number(entry.totalAudioEnergy ?? 0);
      });
    }
    return sum;
  });
}
export async function requireAudioFlow(page: Page) {
  const before = await receivedAudio(page);
  await expect
    .poll(
      async () => {
        const now = await receivedAudio(page);
        return (
          now.packets > before.packets &&
          now.bytes > before.bytes &&
          now.samples - now.concealed > before.samples - before.concealed + 480 &&
          now.energy > before.energy
        );
      },
      { timeout: 30_000, message: "Remote decoded non-silent microphone samples must increase" },
    )
    .toBe(true);
  return { before, after: await receivedAudio(page) };
}
export async function verifyMicrophone(a: Page, b: Page, info: TestInfo) {
  const flowing = await requireAudioFlow(b);
  await a.getByRole("button", { name: "Mute", exact: true }).click();
  await expect(b.getByRole("article", { name: /^Visual Alice, microphone muted/ })).toBeVisible();
  await expect(
    b.getByRole("article", { name: /^Visual Alice, microphone muted/ }).locator("audio"),
  ).toHaveCount(0);
  const muted = await receivedAudio(b);
  await a.getByRole("button", { name: "Unmute", exact: true }).click();
  await expect(b.getByRole("article", { name: /^Visual Alice, microphone on/ })).toBeVisible();
  const resumed = await requireAudioFlow(b);
  await writeFile(
    info.outputPath("microphone-evidence.json"),
    JSON.stringify(
      {
        result: "PASS",
        source: "deterministic PCM WAV through Chromium fake microphone",
        transport: "real Electron RTCPeerConnection -> LiveKit -> remote inbound-rtp",
        observable:
          "packets, bytes, non-concealed received samples and cumulative audio energy increase",
        mute: "remote publication muted and playback element removed; not a claim of zero RTP/DTX packets",
        flowing,
        muted,
        resumed,
      },
      null,
      2,
    ),
  );
}
export function deterministicMicrophone(): Buffer {
  const samples = 48_000 * 4;
  const wav = Buffer.alloc(44 + samples * 2);
  wav.write("RIFF", 0);
  wav.writeUInt32LE(wav.length - 8, 4);
  wav.write("WAVEfmt ", 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20);
  wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(48_000, 24);
  wav.writeUInt32LE(96_000, 28);
  wav.writeUInt16LE(2, 32);
  wav.writeUInt16LE(16, 34);
  wav.write("data", 36);
  wav.writeUInt32LE(samples * 2, 40);
  for (let i = 0; i < samples; i++)
    wav.writeInt16LE(Math.round(10_000 * Math.sin((2 * Math.PI * 997 * i) / 48_000)), 44 + i * 2);
  return wav;
}
