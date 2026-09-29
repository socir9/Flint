import { execFile, spawn } from "node:child_process";
import { lstat, mkdir, realpath, writeFile } from "node:fs/promises";
import path from "node:path";
import { clearTimeout, setTimeout } from "node:timers";
import { promisify } from "node:util";

import {
  assertStartupSmokeArguments,
  assertStartupSmokeReadiness,
  cleanupStartupSmokeProfile,
  createStartupSmokeEnvironment,
  createStartupSmokeProfile,
  startupSmokeArgument,
  startupSmokeReadyPrefix,
} from "./package-startup-smoke-support.mjs";

const execFileAsync = promisify(execFile);
const readinessTimeoutMs = 30_000;
const shutdownTimeoutMs = 10_000;
const logLimit = 256 * 1024;
const [requestedExecutable, requestedOutput, ...args] = process.argv.slice(2);
if (!requestedExecutable || !requestedOutput)
  throw new Error(
    "Usage: package-startup-smoke.mjs executable output-directory [--ozone-platform=x11|wayland]",
  );
assertStartupSmokeArguments(args);

const executablePath = await realpath(path.resolve(requestedExecutable));
const executableDetails = await lstat(executablePath);
if (!executableDetails.isFile() || executableDetails.isSymbolicLink())
  throw new Error("Startup smoke executable must resolve to a regular file");

const output = path.resolve(requestedOutput);
await mkdir(output, { recursive: true });
let logs = "";
let child;
let profile;
let ready;
let cleanExit = false;
let profileCleaned = false;
let failure;

try {
  profile = await createStartupSmokeProfile();
  child = spawn(executablePath, [...args, startupSmokeArgument], {
    detached: process.platform !== "win32",
    env: createStartupSmokeEnvironment(process.env, profile.path),
    shell: false,
    stdio: ["ignore", "pipe", "pipe"],
    windowsHide: true,
  });
  ready = await waitForReadiness(child, appendLog);
  assertStartupSmokeReadiness(ready);
  if (child.exitCode !== null || child.signalCode !== null)
    throw new Error("Packaged application exited before the clean shutdown request");

  const exit = await waitForExit(child, shutdownTimeoutMs);
  if (exit.code !== 0 || exit.signal !== null)
    throw new Error(`Packaged application shutdown failed with ${exit.code ?? exit.signal}`);
  cleanExit = true;
} catch (error) {
  failure = error;
} finally {
  if (child && child.exitCode === null && child.signalCode === null) {
    try {
      await terminateChild(child);
    } catch (error) {
      failure = combineFailures(failure, error);
    }
  }
  try {
    await writeFile(path.join(output, "startup.log"), sanitizeLogs(logs));
  } catch (error) {
    failure = combineFailures(failure, error);
  }
  if (profile) {
    try {
      await cleanupStartupSmokeProfile(profile.path, profile.identity);
      profileCleaned = true;
    } catch (error) {
      failure = combineFailures(failure, error);
    }
  }
}

if (failure) {
  await writeFile(
    path.join(output, "startup.json"),
    JSON.stringify(
      {
        result: "FAIL",
        processStarted: Boolean(child?.pid),
        cleanExit,
        profileCleaned,
        error: errorSummary(failure),
      },
      null,
      2,
    ),
  );
  throw failure;
}

await writeFile(
  path.join(output, "startup.json"),
  JSON.stringify(
    {
      result: "PASS",
      ...ready,
      cleanExit,
      freshProfile: true,
      profileCleaned,
    },
    null,
    2,
  ),
);

function appendLog(chunk) {
  logs = (logs + String(chunk)).slice(-logLimit);
}

function waitForReadiness(processChild, capture) {
  return new Promise((resolve, reject) => {
    let buffer = "";
    let settled = false;
    const timer = setTimeout(
      () => finish(reject, new Error("Packaged application readiness timeout")),
      readinessTimeoutMs,
    );
    const finish = (callback, value) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      processChild.stdout.off("data", onData);
      processChild.stderr.off("data", onData);
      processChild.off("error", onError);
      processChild.off("exit", onExit);
      callback(value);
    };
    const onData = (chunk) => {
      capture(chunk);
      buffer += String(chunk);
      if (buffer.length > 16 * 1024) buffer = buffer.slice(-8 * 1024);
      const lines = buffer.split(/\r?\n/u);
      buffer = lines.pop() ?? "";
      for (const line of lines) {
        if (!line.startsWith(startupSmokeReadyPrefix)) continue;
        try {
          finish(resolve, JSON.parse(line.slice(startupSmokeReadyPrefix.length)));
        } catch {
          finish(reject, new Error("Packaged application emitted malformed readiness evidence"));
        }
        return;
      }
    };
    const onError = (error) => finish(reject, error);
    const onExit = (code, signal) =>
      finish(
        reject,
        new Error(`Packaged application exited ${code ?? `on signal ${signal}`} before readiness`),
      );
    processChild.stdout.on("data", onData);
    processChild.stderr.on("data", onData);
    processChild.once("error", onError);
    processChild.once("exit", onExit);
  });
}

function waitForExit(processChild, timeoutMs) {
  if (processChild.exitCode !== null || processChild.signalCode !== null)
    return Promise.resolve({ code: processChild.exitCode, signal: processChild.signalCode });
  return new Promise((resolve, reject) => {
    const timer = setTimeout(
      () => finish(reject, new Error("Packaged application shutdown timeout")),
      timeoutMs,
    );
    const finish = (callback, value) => {
      clearTimeout(timer);
      processChild.off("exit", onExit);
      processChild.off("error", onError);
      callback(value);
    };
    const onExit = (code, signal) => finish(resolve, { code, signal });
    const onError = (error) => finish(reject, error);
    processChild.once("exit", onExit);
    processChild.once("error", onError);
  });
}

async function terminateChild(processChild) {
  if (!processChild.pid) return;
  if (process.platform === "win32") {
    const systemRoot = process.env.SystemRoot ?? process.env.WINDIR ?? "C:\\Windows";
    const taskkill = path.join(systemRoot, "System32", "taskkill.exe");
    await execFileAsync(taskkill, ["/PID", String(processChild.pid), "/T", "/F"], {
      windowsHide: true,
    }).catch(() => processChild.kill());
  } else {
    try {
      process.kill(-processChild.pid, "SIGTERM");
    } catch {
      processChild.kill("SIGTERM");
    }
  }

  try {
    await waitForExit(processChild, 5_000);
  } catch {
    if (process.platform === "win32") processChild.kill("SIGKILL");
    else {
      try {
        process.kill(-processChild.pid, "SIGKILL");
      } catch {
        processChild.kill("SIGKILL");
      }
    }
    await waitForExit(processChild, 5_000);
  }
}

function sanitizeLogs(value) {
  return value
    .replace(/\b(Bearer|Basic)\s+[^\s]+/giu, "$1 [redacted]")
    .replace(/https?:\/\/[^\s"'<>]+/giu, "[redacted-url]");
}

function errorSummary(error) {
  if (error instanceof AggregateError)
    return [...error.errors].map(errorSummary).join("; ").slice(0, 1000);
  if (error instanceof Error) return `${error.name}: ${error.message}`.slice(0, 1000);
  return "Unknown startup smoke failure";
}

function combineFailures(primary, next) {
  return primary
    ? new AggregateError([primary, next], "Startup smoke failed and a cleanup step also failed")
    : next;
}
