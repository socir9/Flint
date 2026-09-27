import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { clearTimeout, setTimeout } from "node:timers";
import { setTimeout as delay } from "node:timers/promises";

export async function startAudioFixture() {
  const runtime = mkdtempSync(join(tmpdir(), "orbitchat-audio-e2e-"));
  const env = {
    ...process.env,
    DISABLE_TELEMETRY: "1",
    XDG_RUNTIME_DIR: runtime,
    PULSE_SERVER: `unix:${join(runtime, "pulse.sock")}`,
    PULSE_CLIENTCONFIG: join(runtime, "client.conf"),
  };
  writeFileSync(env.PULSE_CLIENTCONFIG, "autospawn=no\n");
  const children = [];
  const feederPipes = [];
  const modules = new Map();
  let errors = "";
  const feederExits = [];
  const run = (program, args) => {
    const result = spawnSync(program, args, { env, encoding: "utf8", timeout: 5000 });
    if (result.status !== 0)
      throw new Error(
        `${program} ${args.join(" ")}: ${result.error?.message ?? result.stderr ?? result.status}`,
      );
    return result.stdout.trim();
  };
  const launch = (program, args) => {
    const child = spawn(program, args, { env, stdio: ["ignore", "ignore", "pipe"] });
    children.push(child);
    child.stderr.on("data", (chunk) => {
      errors = (errors + chunk).slice(-2048);
    });
    return child;
  };
  try {
    if (process.getuid?.() === 0) throw new Error("Audio fixture must run unprivileged");
    launch("pulseaudio", [
      "-n",
      "--daemonize=no",
      "--exit-idle-time=-1",
      "--log-target=stderr",
      "-L",
      `module-native-protocol-unix socket=${join(runtime, "pulse.sock")}`,
    ]);
    let ready = false;
    for (let attempt = 0; attempt < 40; attempt++) {
      if (spawnSync("pactl", ["info"], { env, stdio: "ignore", timeout: 1000 }).status === 0) {
        ready = true;
        break;
      }
      await delay(100);
    }
    if (!ready) throw new Error(`Private PulseAudio did not start: ${errors}`);
    for (const name of ["mic_carrier_a", "mic_carrier_b", "output_a", "output_b", "other"])
      modules.set(
        name,
        run("pactl", [
          "load-module",
          "module-null-sink",
          `sink_name=probe_${name}`,
          `sink_properties=device.description=${name.startsWith("output_") ? `ProbeOutput${name.at(-1).toUpperCase()}` : `Probe${name}`}`,
          "rate=48000",
          "channels=1",
        ]),
      );
    for (const side of ["a", "b"])
      modules.set(
        `mic_${side}`,
        run("pactl", [
          "load-module",
          "module-remap-source",
          `master=probe_mic_carrier_${side}.monitor`,
          `source_name=probe_mic_${side}`,
          `source_properties=device.description=ProbeMic${side.toUpperCase()}`,
        ]),
      );
    run("pactl", ["set-default-sink", "probe_other"]);
    run("pactl", ["set-default-source", "probe_mic_a"]);
    for (const [side, frequency] of [
      ["a", 440],
      ["b", 880],
    ]) {
      const tone = spawn(
        "ffmpeg",
        [
          "-hide_banner",
          "-loglevel",
          "error",
          "-re",
          "-f",
          "lavfi",
          "-i",
          `sine=frequency=${frequency}:sample_rate=48000`,
          "-ac",
          "1",
          "-f",
          "s16le",
          "pipe:1",
        ],
        { env, stdio: ["ignore", "pipe", "pipe"] },
      );
      children.push(tone);
      tone.stderr.on("data", (chunk) => {
        errors = (errors + chunk).slice(-2048);
      });
      const playback = spawn(
        "pacat",
        [
          "--playback",
          "--raw",
          "--format=s16le",
          "--rate=48000",
          "--channels=1",
          `--device=probe_mic_carrier_${side}`,
        ],
        { env, stdio: ["pipe", "ignore", "pipe"] },
      );
      children.push(playback);
      playback.stderr.on("data", (chunk) => {
        errors = (errors + chunk).slice(-2048);
      });
      playback.stdin.on("error", (error) => {
        errors = (errors + error.message).slice(-2048);
      });
      tone.stdout.pipe(playback.stdin);
      feederPipes.push({ side, tone, playback });
      for (const child of [tone, playback])
        child.on("exit", (code, signal) => {
          feederExits.push({ side, program: child === tone ? "ffmpeg" : "pacat", code, signal });
        });
    }
    const reference = {};
    for (const [side, frequency] of [
      ["a", 440],
      ["b", 880],
    ]) {
      const recorder = spawn(
        "parec",
        ["--raw", "--format=s16le", "--rate=48000", "--channels=1", `--device=probe_mic_${side}`],
        { env, stdio: ["ignore", "pipe", "pipe"] },
      );
      let recorderErrors = "";
      recorder.stderr.on("data", (chunk) => {
        recorderErrors += chunk.toString();
      });
      let pcm;
      try {
        pcm = await new Promise((resolve, reject) => {
          const chunks = [];
          let bytes = 0;
          const timer = setTimeout(
            () =>
              reject(
                new Error(
                  `Timed out capturing probe_mic_${side}: ${bytes} bytes ${recorderErrors}`,
                ),
              ),
            6000,
          );
          recorder.on("error", (error) => {
            clearTimeout(timer);
            reject(error);
          });
          recorder.on("exit", (code) => {
            if (bytes < 96000) {
              clearTimeout(timer);
              reject(new Error(`parec exited ${code}: ${recorderErrors}`));
            }
          });
          recorder.stdout.on("data", (chunk) => {
            chunks.push(chunk);
            bytes += chunk.length;
            if (bytes >= 96000) {
              clearTimeout(timer);
              resolve(Buffer.concat(chunks).subarray(0, 96000));
            }
          });
        });
      } finally {
        recorder.kill();
      }
      let squareSum = 0;
      const amplitudes = {};
      for (const candidate of [440, 880]) {
        let real = 0;
        let imaginary = 0;
        for (let index = 0; index < 48000; index++) {
          const value = pcm.readInt16LE(index * 2) / 32768;
          if (candidate === 440) squareSum += value * value;
          const angle = (2 * Math.PI * candidate * index) / 48000;
          real += value * Math.cos(angle);
          imaginary -= value * Math.sin(angle);
        }
        amplitudes[candidate] = Number(((2 * Math.hypot(real, imaginary)) / 48000).toFixed(5));
      }
      reference[side] = {
        source: `probe_mic_${side}`,
        bytes: pcm.length,
        rms: Number(Math.sqrt(squareSum / 48000).toFixed(5)),
        amplitudes,
      };
      if (
        reference[side].rms < 0.02 ||
        amplitudes[frequency] < 0.04 ||
        amplitudes[frequency] < amplitudes[frequency === 440 ? 880 : 440] * 6
      )
        throw new Error(
          `No distinct ${frequency} Hz at source: ${JSON.stringify(reference[side])}`,
        );
    }
    if (feederExits.length) throw new Error(`Audio feeder exited: ${JSON.stringify(feederExits)}`);
    async function captureMonitor(side) {
      const source = side === "other" ? "probe_other.monitor" : `probe_output_${side}.monitor`;
      const recorder = spawn(
        "parec",
        ["--raw", "--format=s16le", "--rate=48000", "--channels=1", `--device=${source}`],
        { env, stdio: ["ignore", "pipe", "pipe"] },
      );
      let recorderError = "";
      recorder.stderr.on("data", (chunk) => {
        recorderError = (recorderError + chunk).slice(-1024);
      });
      try {
        const pcm = await new Promise((resolve, reject) => {
          const chunks = [];
          let bytes = 0;
          const timer = setTimeout(
            () =>
              reject(new Error(`Timed out recording ${source}: ${bytes} bytes ${recorderError}`)),
            7000,
          );
          recorder.once("error", (error) => {
            clearTimeout(timer);
            reject(error);
          });
          recorder.once("exit", (code) => {
            if (bytes < 192000) {
              clearTimeout(timer);
              reject(new Error(`${source} exited ${code}: ${recorderError}`));
            }
          });
          recorder.stdout.on("data", (chunk) => {
            chunks.push(chunk);
            bytes += chunk.length;
            if (bytes >= 192000) {
              clearTimeout(timer);
              resolve(Buffer.concat(chunks).subarray(0, 192000));
            }
          });
        });
        const amplitudes = {};
        let squareSum = 0;
        for (const frequency of [440, 880]) {
          let real = 0;
          let imaginary = 0;
          for (let index = 0; index < 48000; index++) {
            const sample = pcm.readInt16LE((index + 24000) * 2) / 32768;
            if (frequency === 440) squareSum += sample * sample;
            const angle = (2 * Math.PI * frequency * index) / 48000;
            real += sample * Math.cos(angle);
            imaginary -= sample * Math.sin(angle);
          }
          amplitudes[frequency] = Number(((2 * Math.hypot(real, imaginary)) / 48000).toFixed(5));
        }
        return {
          source,
          bytes: pcm.length,
          sha256: createHash("sha256").update(pcm).digest("hex"),
          rms: Number(Math.sqrt(squareSum / 48000).toFixed(5)),
          amplitudes,
        };
      } finally {
        recorder.kill();
      }
    }
    return {
      env,
      reference,
      feederExits,
      setMicrophoneGain(side, percent) {
        if (!["a", "b"].includes(side) || ![0, 25, 100].includes(percent))
          throw new Error("Unknown input gain");
        run("pactl", ["set-source-volume", `probe_mic_${side}`, `${percent}%`]);
        return run("pactl", ["get-source-volume", `probe_mic_${side}`]);
      },
      removeDevice(device) {
        const names = device === "microphone-b" ? ["mic_b", "mic_carrier_b"] : ["output_b"];
        if (device !== "microphone-b" && device !== "output-b") throw new Error("Unknown device");
        if (device === "microphone-b") {
          const feeder = feederPipes.find((pipe) => pipe.side === "b");
          feeder.tone.stdout.unpipe(feeder.playback.stdin);
          feeder.tone.kill();
          feeder.playback.kill();
        } else {
          run("pactl", ["set-default-sink", "probe_output_a"]);
        }
        for (const name of names) {
          const moduleId = modules.get(name);
          if (!moduleId) throw new Error(`Device already removed: ${name}`);
          run("pactl", ["unload-module", moduleId]);
          modules.delete(name);
        }
        return run("pactl", ["list", "short", device === "microphone-b" ? "sources" : "sinks"]);
      },
      defaultRoutes() {
        return {
          source: run("pactl", ["get-default-source"]),
          sink: run("pactl", ["get-default-sink"]),
        };
      },
      async captureOutputs() {
        const sinkInputs = run("pactl", ["list", "short", "sink-inputs"]);
        const clients = run("pactl", ["list", "short", "clients"]);
        const sinks = run("pactl", ["list", "short", "sinks"]);
        const [a, b, other] = await Promise.all([
          captureMonitor("a"),
          modules.has("output_b") ? captureMonitor("b") : Promise.resolve(null),
          captureMonitor("other"),
        ]);
        return { a, b, other, sinkInputs, clients, sinks };
      },
      stop() {
        for (const { tone, playback } of feederPipes) tone.stdout.unpipe(playback.stdin);
        for (const child of children.reverse()) child.kill();
        rmSync(runtime, { recursive: true, force: true });
      },
    };
  } catch (error) {
    for (const { tone, playback } of feederPipes) tone.stdout.unpipe(playback.stdin);
    for (const child of children.reverse()) child.kill();
    rmSync(runtime, { recursive: true, force: true });
    throw new Error(`${error.message}: ${errors}`, { cause: error });
  }
}
