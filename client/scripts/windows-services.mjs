// Real disposable services only. No Windows service installation or host-device access.
import { spawn } from "node:child_process";
import { createHash, X509Certificate } from "node:crypto";
import { mkdir, readFile, writeFile, rm, access, readdir } from "node:fs/promises";
import { createWriteStream } from "node:fs";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import net from "node:net";
import { networkInterfaces } from "node:os";
import path from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { redact } from "../../.github/scripts/test-evidence.mjs";

export function isHostedWindowsRunner(env) {
  return env.GITHUB_ACTIONS === "true" && env.RUNNER_ENVIRONMENT === "github-hosted";
}
export function verifyDigest(bytes, expected) {
  if (
    !/^[a-f0-9]{64}$/.test(expected) ||
    createHash("sha256").update(bytes).digest("hex") !== expected
  )
    throw new Error("Windows service dependency SHA256 mismatch");
}
export function ownedPath(root, candidate) {
  const relative = path.relative(path.resolve(root), path.resolve(candidate));
  if (!relative || relative.startsWith("..") || path.isAbsolute(relative))
    throw new Error("Refusing operation outside the owned service directory");
  return path.resolve(candidate);
}
export function postgresIdentity(contents, directory) {
  const [pidText, dataDirectory] = contents.trim().split(/\r?\n/);
  const pid = Number(pidText);
  if (
    !Number.isSafeInteger(pid) ||
    pid <= 0 ||
    !dataDirectory ||
    path.resolve(dataDirectory) !== path.resolve(directory)
  )
    throw new Error("PostgreSQL PID file does not identify the owned data directory");
  return pid;
}
function processAlive(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    if (error.code === "ESRCH") return false;
    throw error;
  }
}
async function findBinary(directory, name) {
  for (const item of await readdir(directory, { withFileTypes: true })) {
    const candidate = path.join(directory, item.name);
    if (item.isFile() && item.name === name) return candidate;
    if (item.isDirectory()) {
      const found = await findBinary(candidate, name);
      if (found) return found;
    }
  }
}
export async function startWindowsServices({ repository, evidence, env, run, nativeRust = false }) {
  if (process.platform !== "win32") throw new Error("Native Windows services require Windows");
  const cache = path.join(repository, "client/artifacts/native-dependencies");
  const runtime = ownedPath(evidence, path.join(evidence, "native-runtime"));
  await mkdir(runtime, { recursive: true });
  await mkdir(cache, { recursive: true });
  const records = [];
  let stopped = false;
  let failed = false;
  const serviceEnv = {
    ...env,
    UV_CACHE_DIR: path.join(cache, "uv-cache"),
    UV_PROJECT_ENVIRONMENT: path.join(cache, "python"),
    PYTHONUNBUFFERED: "1",
  };
  function start(name, executable, args, cwd = runtime, extra = {}) {
    const child = spawn(executable, args, {
      cwd,
      env: { ...serviceEnv, ...extra },
      windowsHide: true,
      stdio: ["ignore", "pipe", "pipe"],
    });
    const record = { name, child, logs: "", exit: null, error: null };
    records.push(record);
    const consume = (value) => {
      record.logs = (record.logs + redact(String(value), serviceEnv)).slice(-2 * 1024 * 1024);
    };
    child.stdout.on("data", consume);
    child.stderr.on("data", consume);
    child.on("error", (error) => {
      record.error = error.message;
    });
    child.on("exit", (code, signal) => {
      record.exit = { code, signal };
    });
    return record;
  }
  function checkProcesses() {
    const dead = records.find(
      (record) =>
        record.error || record.exit || (record.managed && record.pid && !processAlive(record.pid)),
    );
    if (dead) throw new Error("Native service stopped: " + dead.name + "; see service log");
  }
  async function ready(url) {
    const deadline = Date.now() + 60000;
    while (Date.now() < deadline) {
      checkProcesses();
      try {
        if ((await fetch(url, { signal: AbortSignal.timeout(1500) })).ok) return;
      } catch {
        /* bounded readiness */
      }
      await delay(200);
    }
    throw new Error("Native service readiness timed out: " + url);
  }
  async function stop() {
    if (stopped) return;
    stopped = true;
    const errors = [];
    for (const record of records.toReversed()) {
      if (record.managed) {
        try {
          let identity;
          try {
            identity = await readFile(path.join(record.data, "postmaster.pid"), "utf8");
          } catch (error) {
            if (error.code !== "ENOENT") throw error;
          }
          if (identity) {
            const pid = postgresIdentity(identity, record.data);
            if (record.pid && record.pid !== pid) throw new Error("PostgreSQL PID changed");
            record.pid = pid;
            await run(record.control, ["stop", "-D", record.data, "-m", "fast", "-w", "-t", "30"]);
          }
          if (record.pid && processAlive(record.pid)) throw new Error("PostgreSQL did not stop");
          try {
            await access(path.join(record.data, "postmaster.pid"));
            throw new Error("PostgreSQL PID file remains after stop");
          } catch (error) {
            if (error.code !== "ENOENT") throw error;
          }
          record.stopped = true;
        } catch (error) {
          errors.push(String(error));
        }
        try {
          record.logs = await readFile(record.logFile, "utf8");
        } catch (error) {
          if (error.code !== "ENOENT") errors.push(String(error));
        }
        continue;
      }
      if (!record.child.pid || record.exit || record.error) continue;
      try {
        // PID and descendants belong to this run; never kill by executable name.
        await run("taskkill.exe", ["/PID", String(record.child.pid), "/T", "/F"], {
          allowFailure: true,
        });
        const deadline = Date.now() + 10000;
        while (!record.exit && Date.now() < deadline) await delay(50);
        if (!record.exit) errors.push(record.name + " did not stop");
      } catch (error) {
        errors.push(String(error));
      }
    }
    for (const record of records)
      await writeFile(
        path.join(evidence, "native-" + record.name + ".log"),
        redact(record.logs, serviceEnv),
      );
    if (!errors.length) {
      try {
        await rm(ownedPath(evidence, runtime), {
          recursive: true,
          force: true,
          maxRetries: 8,
          retryDelay: 250,
        });
      } catch (error) {
        errors.push(String(error));
      }
    }
    await writeFile(
      path.join(evidence, "native-services.json"),
      JSON.stringify(
        {
          platform: process.platform,
          result: failed || errors.length ? "FAIL" : "PASS",
          cleaned: errors.length === 0,
          services: records.map((r) => ({
            name: r.name,
            pid: r.managed ? r.pid : r.child.pid,
            control: r.managed ? "pg_ctl" : "child-process",
            stopped: r.managed ? r.stopped : Boolean(r.exit),
            exit: r.exit,
            error: r.error,
          })),
          errors,
        },
        null,
        2,
      ),
    );
    if (errors.length) throw new Error("Native service cleanup failed; see native-services.json");
  }
  try {
    // Refuse collisions before starting anything; never attach to a user's services.
    for (const port of [15432, 16379, 17880, 7881, 18000, 19000, 18443]) {
      await new Promise((resolve, reject) => {
        const server = net.createServer();
        server.once("error", () =>
          reject(new Error("Native test port is already occupied: " + port)),
        );
        server.listen(port, "127.0.0.1", () => server.close(resolve));
      });
    }
    const manifest = JSON.parse(
      await readFile(new URL("./windows-service-dependencies.json", import.meta.url)),
    );
    const binaries = {};
    for (const [name, dependency] of Object.entries(manifest)) {
      const archive = path.join(cache, dependency.archive);
      try {
        await access(archive);
      } catch {
        const response = await fetch(dependency.url, { signal: AbortSignal.timeout(300000) });
        if (!response.ok) throw new Error(name + " download failed: HTTP" + response.status);
        await pipeline(Readable.fromWeb(response.body), createWriteStream(archive));
      }
      verifyDigest(await readFile(archive), dependency.sha256);
      const directory = path.join(cache, name + "-" + dependency.sha256.slice(0, 12));
      await mkdir(directory, { recursive: true });
      if (dependency.archive.endsWith(".zip")) {
        const marker = path.join(directory, "verified.json");
        try {
          await access(marker);
        } catch {
          await run("tar.exe", ["-xf", archive, "-C", directory]);
          await writeFile(marker, JSON.stringify(dependency));
        }
        binaries[name] = await findBinary(directory, path.basename(dependency.binary));
        if (!binaries[name]) throw new Error(name + " binary absent from verified archive");
      } else binaries[name] = archive;
    }
    await writeFile(
      path.join(evidence, "native-dependencies.json"),
      JSON.stringify(manifest, null, 2),
    );
    const pg = path.dirname(binaries.postgres);
    const pgData = path.join(runtime, "postgres");
    const passwordFile = path.join(runtime, "postgres-password");
    await writeFile(passwordFile, env.POSTGRES_PASSWORD);
    serviceEnv.PGPASSWORD = env.POSTGRES_PASSWORD;
    Object.assign(serviceEnv, {
      ORBITCHAT_ENVIRONMENT: "development",
      ORBITCHAT_DATABASE_URL:
        "postgresql+asyncpg://orbitchat_visual:" +
        env.POSTGRES_PASSWORD +
        "@127.0.0.1:15432/orbitchat_visual",
      ORBITCHAT_REDIS_URL: "redis://127.0.0.1:16379/0",
      ORBITCHAT_MINIO_ENDPOINT: "127.0.0.1:19000",
      ORBITCHAT_MINIO_PUBLIC_ENDPOINT: "127.0.0.1:19000",
      ORBITCHAT_MINIO_ACCESS_KEY: env.MINIO_ROOT_USER,
      ORBITCHAT_MINIO_SECRET_KEY: env.MINIO_ROOT_PASSWORD,
      ORBITCHAT_LIVEKIT_URL: "http://127.0.0.1:17880",
      ORBITCHAT_LIVEKIT_PUBLIC_URL: nativeRust
        ? "ws://127.0.0.1:17880"
        : "wss://media.orbitchat.example",
      ORBITCHAT_LIVEKIT_API_KEY: env.LIVEKIT_API_KEY,
      ORBITCHAT_LIVEKIT_API_SECRET: env.LIVEKIT_API_SECRET,
      ORBITCHAT_AUTH_RATE_LIMIT_ATTEMPTS: "100",
      MINIO_BROWSER: "off",
    });
    // run() uses the shared environment; pass non-secret installation config through env.
    Object.assign(env, serviceEnv);
    await run(path.join(pg, "initdb.exe"), [
      "-D",
      pgData,
      "-U",
      "orbitchat_visual",
      "-A",
      "scram-sha-256",
      "--pwfile",
      passwordFile,
      "--encoding=UTF8",
      "--locale=C",
    ]);
    await rm(passwordFile);
    // pg_ctl uses PostgreSQL's restricted-token launch on elevated Windows runners.
    // Track the actual server via its owned data directory, not the short-lived pg_ctl PID.
    const postgres = {
      name: "postgres",
      managed: true,
      pid: null,
      exit: null,
      error: null,
      stopped: false,
      logs: "",
      data: pgData,
      control: path.join(pg, "pg_ctl.exe"),
      logFile: path.join(runtime, "postgres.log"),
    };
    records.push(postgres); // Also clean up a server whose startup only partially succeeds.
    await run(
      postgres.control,
      [
        "start",
        "-D",
        pgData,
        "-l",
        postgres.logFile,
        "-w",
        "-t",
        "60",
        "-o",
        "-h 127.0.0.1 -p 15432",
      ],
      { quiet: true },
    ); // Server logs go to -l; inherited pipes keep Node's close event open.
    postgres.pid = postgresIdentity(
      await readFile(path.join(pgData, "postmaster.pid"), "utf8"),
      pgData,
    );

    const pgDeadline = Date.now() + 60000;
    while (true) {
      checkProcesses();
      try {
        await run(path.join(pg, "createdb.exe"), [
          "-h",
          "127.0.0.1",
          "-p",
          "15432",
          "-U",
          "orbitchat_visual",
          "orbitchat_visual",
        ]);
        break;
      } catch (error) {
        if (Date.now() >= pgDeadline) throw error;
        await delay(200);
      }
    }
    start(
      "redis",
      binaries.redis,
      ["--bind", "127.0.0.1", "--port", "16379", "--save", "", "--appendonly", "no"],
      path.dirname(binaries.redis),
    );
    const data = path.join(runtime, "minio");
    await mkdir(data);
    start("minio", binaries.minio, [
      "server",
      data,
      "--address",
      "127.0.0.1:19000",
      "--console-address",
      "127.0.0.1:19001",
    ]);
    // libwebrtc excludes loopback ICE candidates. Use the disposable runner's
    // private interface for RTC only; HTTP/signaling/storage stay on loopback.
    const rtcAddress = nativeRust
      ? Object.values(networkInterfaces())
          .flat()
          .find(
            (entry) =>
              entry &&
              entry.family === "IPv4" &&
              !entry.internal &&
              /^(10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)/u.test(entry.address),
          )?.address
      : "127.0.0.1";
    if (!rtcAddress) throw new Error("No private runner interface for synthetic RTC");
    start(
      "livekit",
      binaries.livekit,
      [
        "--dev",
        "--bind",
        "127.0.0.1",
        "--port",
        "17880",
        "--node-ip",
        rtcAddress,
        "--udp-port",
        "7882",
      ],
      runtime,
      {
        LIVEKIT_KEYS: env.LIVEKIT_API_KEY + ": " + env.LIVEKIT_API_SECRET,
        ...(nativeRust
          ? {
              LIVEKIT_CONFIG:
                "rtc:\n  use_external_ip: false\n  tcp_port: 7881\n  udp_port: 7882\n",
            }
          : {}),
      },
    );
    await ready("http://127.0.0.1:19000/minio/health/live");
    await ready("http://127.0.0.1:17880/");
    await run("uv", [
      "sync",
      "--project",
      path.join(repository, "server"),
      "--frozen",
      "--python",
      "3.12.13",
      "--no-dev",
      "--no-editable",
      // uv keys local wheels on pyproject.toml only; rebuild so the API matches current sources.
      "--reinstall-package",
      "orbitchat-server",
    ]);
    const python = path.join(cache, "python/Scripts/python.exe");
    await run(python, [
      "-c",
      "import os; from minio import Minio; c=Minio('127.0.0.1:19000',access_key=os.environ['MINIO_ROOT_USER'],secret_key=os.environ['MINIO_ROOT_PASSWORD'],secure=False); c.make_bucket('orbitchat')",
    ]);
    await run(python, ["-m", "alembic", "upgrade", "head"], {
      cwd: path.join(repository, "server"),
    });
    let spki;
    if (!nativeRust) {
      let openssl = "openssl";
      for (const candidate of [
        path.join(process.env.ProgramFiles ?? "C:/Program Files", "Git/usr/bin/openssl.exe"),
        path.join(process.env.ProgramFiles ?? "C:/Program Files", "Git/mingw64/bin/openssl.exe"),
      ]) {
        try {
          await access(candidate);
          openssl = candidate;
          break;
        } catch {
          /* PATH fallback */
        }
      }
      const certificate = path.join(runtime, "media.crt");
      const key = path.join(runtime, "media.key");
      await run(openssl, [
        "req",
        "-x509",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-days",
        "2",
        "-subj",
        "/CN=media.orbitchat.example",
        "-addext",
        "subjectAltName=DNS:media.orbitchat.example",
        "-keyout",
        key,
        "-out",
        certificate,
      ]);
      spki = createHash("sha256")
        .update(
          new X509Certificate(await readFile(certificate)).publicKey.export({
            type: "spki",
            format: "der",
          }),
        )
        .digest("base64");
      start(
        "media-proxy",
        process.execPath,
        [path.join(repository, "client/scripts/integration-media-proxy.mjs")],
        runtime,
        {
          ORBITCHAT_MEDIA_KEY: key,
          ORBITCHAT_MEDIA_CERT: certificate,
          ORBITCHAT_MEDIA_HOST: "127.0.0.1",
          ORBITCHAT_MEDIA_PORT: "17880",
          ORBITCHAT_MEDIA_LISTEN_HOST: "127.0.0.1",
          ORBITCHAT_MEDIA_LISTEN_PORT: "18443",
        },
      );
    }
    start(
      "api",
      python,
      [
        "-m",
        "uvicorn",
        "orbitchat.app:create_app",
        "--factory",
        "--host",
        "127.0.0.1",
        "--port",
        "18000",
      ],
      path.join(repository, "server"),
    );
    await ready("http://127.0.0.1:18000/api/v1/health/ready");
    return { stop, ...(nativeRust ? {} : { spki }) };
  } catch (error) {
    failed = true;
    await stop();
    throw error;
  }
}
