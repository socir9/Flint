import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const sampleRate = 48000;
const captureBytes = sampleRate * 2 * 2;
const runtime = mkdtempSync(join(tmpdir(), "orbitchat-pulse-"));
const evidence = process.argv[2] ?? "/evidence";
const env = {
  ...process.env,
  DISABLE_TELEMETRY: "1",
  XDG_RUNTIME_DIR: runtime,
  XDG_CONFIG_HOME: runtime,
  PULSE_SERVER: `unix:${join(runtime, "pulse.sock")}`,
  PULSE_CLIENTCONFIG: join(runtime, "client.conf"),
};
writeFileSync(env.PULSE_CLIENTCONFIG, "autospawn=no\n");
const children = new Set();
let pulseLog = "";
const deadline = setTimeout(() => {
  console.error("Audio probe exceeded 30 seconds");
  for (const child of children) child.kill("SIGKILL");
  process.exit(124);
}, 30000);

function command(program, args, timeout = 5000) {
  const result = spawnSync(program, args, { env, encoding: "utf8", timeout });
  if (result.status !== 0) {
    throw new Error(
      `${program} ${args.join(" ")}: ${result.error?.message ?? result.stderr ?? result.status}`,
    );
  }
  return result.stdout.trim();
}

function launch(program, args) {
  const child = spawn(program, args, { env, stdio: ["ignore", "ignore", "pipe"] });
  children.add(child);
  child.on("exit", () => children.delete(child));
  return child;
}

const pause = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

function sinkInput(id) {
  return command("pactl", ["list", "short", "sink-inputs"])
    .split("\n")
    .map((line) => line.split("\t"))
    .find(([index]) => index === id);
}

async function capture(source, filename) {
  const recorder = spawn(
    "parec",
    ["--raw", "--format=s16le", `--rate=${sampleRate}`, "--channels=1", `--device=${source}`],
    { env, stdio: ["ignore", "pipe", "pipe"] },
  );
  children.add(recorder);
  const chunks = [];
  let length = 0;
  let errors = "";
  recorder.stderr.on("data", (chunk) => {
    errors += chunk.toString().slice(0, 1024);
  });
  try {
    await new Promise((resolve, reject) => {
      const timer = setTimeout(
        () =>
          reject(
            new Error(
              `Timed out capturing ${source}: bytes=${length}, sink-inputs=${command("pactl", ["list", "short", "sink-inputs"])}, errors=${errors}`,
            ),
          ),
        7500,
      );
      recorder.on("error", (error) => {
        clearTimeout(timer);
        reject(error);
      });
      recorder.on("exit", (code) => {
        if (length < captureBytes) {
          clearTimeout(timer);
          reject(new Error(`Recorder ${source} exited ${code} after ${length} bytes: ${errors}`));
        }
      });
      recorder.stdout.on("data", (chunk) => {
        chunks.push(chunk);
        length += chunk.length;
        if (length >= captureBytes) {
          clearTimeout(timer);
          resolve();
        }
      });
    });
  } finally {
    recorder.kill();
    children.delete(recorder);
  }
  const pcm = Buffer.concat(chunks).subarray(0, captureBytes);
  writeFileSync(join(evidence, filename), pcm);
  const start = sampleRate / 2;
  const count = sampleRate;
  let squareSum = 0;
  const amplitudes = {};
  for (const frequency of [440, 660, 880]) {
    let real = 0;
    let imaginary = 0;
    for (let index = 0; index < count; index++) {
      const value = pcm.readInt16LE(2 * (start + index)) / 32768;
      if (frequency === 440) squareSum += value * value;
      const angle = (2 * Math.PI * frequency * index) / sampleRate;
      real += value * Math.cos(angle);
      imaginary -= value * Math.sin(angle);
    }
    amplitudes[frequency] = Number(((2 * Math.hypot(real, imaginary)) / count).toFixed(5));
  }
  return {
    source,
    file: filename,
    bytes: pcm.length,
    rms: Number(Math.sqrt(squareSum / count).toFixed(5)),
    amplitudes,
  };
}

function assertTone(recording, frequency) {
  if (recording.rms < 0.02 || recording.amplitudes[frequency] < 0.04) {
    throw new Error(
      `${recording.source} does not carry ${frequency} Hz: ${JSON.stringify(recording)}`,
    );
  }
  for (const other of [440, 660, 880].filter((value) => value !== frequency)) {
    if (recording.amplitudes[frequency] < recording.amplitudes[other] * 6) {
      throw new Error(`${recording.source} leaks ${other} Hz: ${JSON.stringify(recording)}`);
    }
  }
}

function assertSilent(recording) {
  if (recording.rms > 0.01)
    throw new Error(`${recording.source} is not silent: ${JSON.stringify(recording)}`);
}

async function main() {
  if (process.getuid?.() === 0) throw new Error("Run the audio probe as an unprivileged user");
  mkdirSync(evidence, { recursive: true });
  const pulse = launch("pulseaudio", [
    "-n",
    "--daemonize=no",
    "--exit-idle-time=-1",
    "--log-target=stderr",
    "-L",
    `module-native-protocol-unix socket=${join(runtime, "pulse.sock")}`,
  ]);
  pulse.stderr.on("data", (chunk) => {
    pulseLog = (pulseLog + chunk.toString()).slice(-8192);
  });
  let ready = false;
  for (let attempt = 0; attempt < 40; attempt++) {
    if (spawnSync("pactl", ["info"], { env, stdio: "ignore", timeout: 1000 }).status === 0) {
      ready = true;
      break;
    }
    await pause(100);
  }
  if (!ready) throw new Error(`Private PulseAudio did not start: ${pulseLog}`);

  for (const name of ["mic_carrier_a", "mic_carrier_b", "output_a", "output_b"]) {
    command("pactl", [
      "load-module",
      "module-null-sink",
      `sink_name=probe_${name}`,
      "rate=48000",
      "channels=1",
    ]);
  }
  for (const side of ["a", "b"]) {
    command("pactl", [
      "load-module",
      "module-remap-source",
      `master=probe_mic_carrier_${side}.monitor`,
      `source_name=probe_mic_${side}`,
      `source_properties=device.description=ProbeMic${side.toUpperCase()}`,
    ]);
  }
  const modules = command("pactl", ["list", "short", "modules"])
    .split("\n")
    .map((line) => line.split("\t").slice(1, 3));
  if (
    modules.filter(([name]) => name === "module-null-sink").length !== 4 ||
    modules.filter(([name]) => name === "module-remap-source").length !== 2
  ) {
    throw new Error(`Unexpected private PulseAudio topology: ${JSON.stringify(modules)}`);
  }
  command("pactl", ["set-default-sink", "probe_output_a"]);
  command("pactl", ["set-default-source", "probe_mic_a"]);
  const sinks = command("pactl", ["list", "short", "sinks"]);
  const sources = command("pactl", ["list", "short", "sources"]);
  for (const name of [
    "probe_mic_a",
    "probe_mic_b",
    "probe_output_a.monitor",
    "probe_output_b.monitor",
  ]) {
    if (!sources.split("\n").some((line) => line.split("\t")[1] === name))
      throw new Error(`Missing source ${name}`);
  }
  for (const name of ["probe_output_a", "probe_output_b"]) {
    if (!sinks.split("\n").some((line) => line.split("\t")[1] === name))
      throw new Error(`Missing sink ${name}`);
  }

  for (const [side, frequency] of [
    ["a", 440],
    ["b", 880],
  ]) {
    command("ffmpeg", [
      "-hide_banner",
      "-loglevel",
      "error",
      "-f",
      "lavfi",
      "-i",
      `sine=frequency=${frequency}:sample_rate=${sampleRate}:duration=12`,
      "-ac",
      "1",
      "-f",
      "s16le",
      "-y",
      join(runtime, `mic_${side}.pcm`),
    ]);
    launch("pacat", [
      "--playback",
      "--raw",
      "--format=s16le",
      `--rate=${sampleRate}`,
      "--channels=1",
      `--device=probe_mic_carrier_${side}`,
      join(runtime, `mic_${side}.pcm`),
    ]);
  }
  await pause(250);
  const [micA, micB] = await Promise.all([
    capture("probe_mic_a", "mic-a.pcm"),
    capture("probe_mic_b", "mic-b.pcm"),
  ]);
  assertTone(micA, 440);
  assertTone(micB, 880);

  command("ffmpeg", [
    "-hide_banner",
    "-loglevel",
    "error",
    "-f",
    "lavfi",
    "-i",
    `sine=frequency=660:sample_rate=${sampleRate}:duration=10`,
    "-ac",
    "1",
    "-f",
    "s16le",
    "-y",
    join(runtime, "output.pcm"),
  ]);
  launch("pacat", [
    "--playback",
    "--raw",
    "--format=s16le",
    `--rate=${sampleRate}`,
    "--channels=1",
    "--device=probe_output_a",
    join(runtime, "output.pcm"),
  ]);
  const outputAIndex = sinks
    .split("\n")
    .find((line) => line.split("\t")[1] === "probe_output_a")
    .split("\t")[0];
  const outputBIndex = sinks
    .split("\n")
    .find((line) => line.split("\t")[1] === "probe_output_b")
    .split("\t")[0];
  let stream;
  for (let attempt = 0; attempt < 30; attempt++) {
    stream = command("pactl", ["list", "short", "sink-inputs"])
      .split("\n")
      .map((line) => line.split("\t"))
      .find((fields) => fields[1] === outputAIndex);
    if (stream) break;
    await pause(100);
  }
  if (!stream) throw new Error("Output probe playback stream not found");
  const [beforeA, beforeB] = await Promise.all([
    capture("probe_output_a.monitor", "output-a-before.pcm"),
    capture("probe_output_b.monitor", "output-b-before.pcm"),
  ]);
  assertTone(beforeA, 660);
  assertSilent(beforeB);
  if (sinkInput(stream[0])?.[1] !== outputAIndex)
    throw new Error("Output stream moved unexpectedly before probe");
  command("pactl", ["move-sink-input", stream[0], "probe_output_b"]);
  if (sinkInput(stream[0])?.[1] !== outputBIndex)
    throw new Error("Output stream did not move to probe_output_b");
  await pause(250);
  const [afterA, afterB] = await Promise.all([
    capture("probe_output_a.monitor", "output-a-after.pcm"),
    capture("probe_output_b.monitor", "output-b-after.pcm"),
  ]);
  assertSilent(afterA);
  assertTone(afterB, 660);

  const result = {
    scope: "PulseAudio synthetic capability only; not OrbitChat output or LiveKit acceptance",
    sampleRate,
    durationSeconds: 2,
    pulseServer: "private Unix socket in container tmpfs",
    modules,
    sources: sources.split("\n").map((line) => line.split("\t")[1]),
    sinks: sinks.split("\n").map((line) => line.split("\t")[1]),
    sinkInput: { id: stream[0], from: "probe_output_a", to: "probe_output_b" },
    recordings: { micA, micB, beforeA, beforeB, afterA, afterB },
    result: "PASS",
  };
  writeFileSync(join(evidence, "measurements.json"), `${JSON.stringify(result, null, 2)}\n`);
  writeFileSync(
    join(evidence, "probe.log"),
    [
      "PASS: private PulseAudio; four null sinks; two remapped microphone sources",
      `MIC A: 440 Hz, RMS ${micA.rms}; MIC B: 880 Hz, RMS ${micB.rms}`,
      `OUTPUT A -> B via pactl move-sink-input ${stream[0]}: before RMS ${beforeA.rms}/${beforeB.rms}; after RMS ${afterA.rms}/${afterB.rms}`,
      "Capability probe only; OrbitChat playback and LiveKit not exercised",
      "",
    ].join("\n"),
  );
  console.log(JSON.stringify(result, null, 2));
}

try {
  await main();
} catch (error) {
  console.error(error);
  console.error(pulseLog);
  process.exitCode = 1;
} finally {
  clearTimeout(deadline);
  for (const child of children) child.kill();
  rmSync(runtime, { recursive: true, force: true });
}
