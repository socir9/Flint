/* global document, location, navigator, Event, dispatchEvent, setInterval, setTimeout */
import console from "node:console";
import { runInstalled } from "./wayland-installed-share.mjs";
import { existsSync } from "node:fs";
// Runs only inside the existing disposable Arch/native-Wayland test session.
import { _electron as electron, expect } from "@playwright/test";
import { execFileSync, spawn } from "node:child_process";
import { createHash, X509Certificate } from "node:crypto";
import { mkdir, readFile, writeFile, rm } from "node:fs/promises";
import net from "node:net";
import path from "node:path";
if (process.platform !== "linux" || process.env.ORBITCHAT_TEST_DISPLAY !== "isolated-wayland")
  throw new Error("Isolated native Wayland session required");
const runtime = process.env.XDG_RUNTIME_DIR;
const unpackaged = process.env.ORBITCHAT_WAYLAND_UNPACKAGED_TEST === "1";
if (!existsSync("/run/orbitchat-isolated-display") || process.env.DISPLAY)
  throw new Error("Container marker and native Wayland without DISPLAY are required");
const output = path.resolve("artifacts/arch/screen-share");
await mkdir(output, { recursive: true });
for (const name of [
  "evidence.json",
  "installed-decoded-frames.json",
  "installed-failure.png",
  "decoded-frames.json",
])
  await rm(path.join(output, name), { force: true });
const children = [],
  clients = [],
  proxies = [];
const report = {
  installedPackage: false,
  nativeWayland: false,
  portal: false,
  pipewire: false,
  reactions: false,
  replies: false,
  reconnect: false,
  remoteChangingFrames: false,
  stopCleanup: false,
  cancelled: false,
};
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
function start(command, args, env = {}) {
  const child = spawn(command, args, { env: { ...process.env, ...env }, stdio: "ignore" });
  children.push(child);
  return child;
}
async function api(route, token, body, method = "POST") {
  const response = await fetch("http://127.0.0.1:18000/api/v1/" + route, {
    method,
    headers: {
      "Content-Type": "application/json",
      ...(token ? { Authorization: "Bearer " + token } : {}),
    },
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  });
  if (!response.ok) throw new Error(`API ${route} returned ${response.status}`);
  return response.status === 204 ? undefined : response.json();
}
async function pipewireNodes() {
  const items = JSON.parse(execFileSync("pw-dump", { encoding: "utf8" }));
  return items
    .filter(
      (item) =>
        item.type === "PipeWire:Interface:Node" &&
        /video|screen/i.test(JSON.stringify(item.info?.props ?? {})),
    )
    .map((item) => item.id);
}
async function enter(client, server, channel) {
  await client.page.evaluate((hash) => {
    location.hash = hash;
  }, `#/app/server/${server}/${channel}`);
}
async function launch(label, username, password, spki) {
  const app = await electron.launch({
    ...(unpackaged ? { cwd: process.cwd() } : { executablePath: "/usr/bin/orbitchat" }),
    chromiumSandbox: true,
    args: [
      ...(unpackaged ? [".", `--user-data-dir=${path.join(runtime, label)}`] : []),
      "--ozone-platform=wayland",
      "--host-resolver-rules=MAP media.orbitchat.example 127.0.0.1:18443",
      "--ignore-certificate-errors-spki-list=" + spki,
    ],
    env: {
      ...process.env,
      CI: "1",
      // Production permission behavior, confined to the container compositor.
      ELECTRON_TEST_MODE: unpackaged ? "0" : "1",
      PLAYWRIGHT_HTML_OPEN: "never",
      ORBITCHAT_PACKAGE_INPUT: "1",
      ORBITCHAT_TEST_USER_DATA: path.join(runtime, label),
      WAYLAND_DEBUG: "client",
    },
  });
  let protocol = false;
  let startupLog = "";
  app.process().stderr?.on("data", (chunk) => {
    startupLog = (startupLog + String(chunk)).slice(-6000);
    if (/wl_display|wl_registry|xdg_wm_base/.test(String(chunk))) protocol = true;
  });
  const page = await app.firstWindow().catch(async (error) => {
    console.error(startupLog);
    console.error(
      await app.evaluate(({ BrowserWindow }) =>
        BrowserWindow.getAllWindows().map((window) => ({
          url: window.webContents.getURL(),
          visible: window.isVisible(),
        })),
      ),
    );
    await app.close().catch(() => {});
    throw error;
  });
  clients.push({ app, page, logs: () => startupLog });

  if (unpackaged)
    await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].show());
  await page.getByLabel("Email or username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(password);
  await page.locator(".auth-submit").click();
  await expect(page.getByRole("heading", { name: /All friends/ })).toBeVisible({ timeout: 30000 });
  const security = await app.evaluate(({ app, BrowserWindow }) => ({
    packaged: app.isPackaged,
    preferences: BrowserWindow.getAllWindows()[0].webContents.getLastWebPreferences(),
  }));
  if (
    security.packaged === unpackaged ||
    !security.preferences.sandbox ||
    !security.preferences.contextIsolation ||
    security.preferences.nodeIntegration
  )
    throw new Error("Installed sandbox boundary failed");
  execFileSync("swaymsg", [
    `[pid=${app.process().pid}] floating enable, resize set 1000 700, move position ${label.endsWith("a") ? "20 25" : "220 85"}`,
  ]);
  const tree = JSON.parse(execFileSync("swaymsg", ["-t", "get_tree"], { encoding: "utf8" }));
  const walk = (node) => [
    node,
    ...(node.nodes ?? []).flatMap(walk),
    ...(node.floating_nodes ?? []).flatMap(walk),
  ];
  const surface = walk(tree).find((node) => node.pid === app.process().pid);
  if (surface?.shell !== "xdg_shell") throw new Error("Native Wayland surface not proven");
  report.installedPackage = security.packaged;
  report.nativeWayland = protocol;
  return { app, page };
}
try {
  for (const [port, host, target] of [
    [18000, "api-test", 8000],
    [19000, "minio-test", 9000],
  ]) {
    const server = net.createServer((socket) => {
      const upstream = net.connect(target, host, () => {
        socket.pipe(upstream);
        upstream.pipe(socket);
      });
      socket.on("error", () => upstream.destroy());
      upstream.on("error", () => socket.destroy());
      socket.on("close", () => upstream.destroy());
    });
    await new Promise((resolve, reject) => {
      server.once("error", reject);
      server.listen(port, "127.0.0.1", resolve);
    });
    proxies.push(server);
  }
  execFileSync(
    "openssl",
    [
      "req",
      "-x509",
      "-newkey",
      "rsa:2048",
      "-nodes",
      "-days",
      "1",
      "-subj",
      "/CN=media.orbitchat.example",
      "-addext",
      "subjectAltName=DNS:media.orbitchat.example",
      "-keyout",
      path.join(runtime, "media.key"),
      "-out",
      path.join(runtime, "media.crt"),
    ],
    { stdio: "ignore" },
  );
  const certificate = new X509Certificate(await readFile(path.join(runtime, "media.crt")));
  const spki = createHash("sha256")
    .update(certificate.publicKey.export({ type: "spki", format: "der" }))
    .digest("base64");
  start("node", ["scripts/integration-media-proxy.mjs"], {
    ORBITCHAT_MEDIA_HOST: "livekit-test",
    ORBITCHAT_MEDIA_LISTEN_PORT: "18443",
    ORBITCHAT_MEDIA_KEY: path.join(runtime, "media.key"),
    ORBITCHAT_MEDIA_CERT: path.join(runtime, "media.crt"),
  });
  await expect
    .poll(
      async () => {
        try {
          return (await fetch("http://127.0.0.1:18000/api/v1/health/ready")).status;
        } catch {
          return 0;
        }
      },
      { timeout: 30000 },
    )
    .toBe(200);
  const password = "Disposable portal test password";
  const suffix = Date.now().toString(36);
  const aName = "portal_a_" + suffix,
    bName = "portal_b_" + suffix;
  const register = (username) =>
    api("auth/register", undefined, {
      username,
      display_name: username,
      password,
      device_name: "isolated-test",
    });
  const aAuth = await register(aName),
    bAuth = await register(bName);
  const server = await api("servers", aAuth.access_token, { name: "Portal verification" });
  const textChannel = await api(`servers/${server.id}/channels`, aAuth.access_token, {
    type: "text",
    name: "interactions",
  });
  const voice = await api(`servers/${server.id}/channels`, aAuth.access_token, {
    type: "voice",
    name: "portal-room",
  });
  const invitation = await api(`servers/${server.id}/invites`, aAuth.access_token, {});
  await api(`invites/${invitation.code}/join`, bAuth.access_token, {});
  if (!unpackaged) {
    const installed = await runInstalled({
      aName,
      bName,
      password,
      spki,
      runtime,
      output,
      pipewireNodes,
    });
    for (const key of Object.keys(report)) delete report[key];
    Object.assign(report, installed);
  } else {
    const a = await launch("participant-a", aName, password, spki);
    const b = await launch("participant-b", bName, password, spki);
    await enter(a, server.id, textChannel.id);
    await enter(b, server.id, textChannel.id);
    await a.page
      .getByRole("textbox", { name: "Message #interactions" })
      .fill("A real two-client message");
    await a.page.getByRole("button", { name: "Send message", exact: true }).click();
    const originalA = a.page
      .locator("article.message")
      .filter({ hasText: "A real two-client message" });
    const originalB = b.page
      .locator("article.message")
      .filter({ hasText: "A real two-client message" });
    await expect(originalB).toBeVisible();
    await originalA.getByRole("button", { name: /Actions for message/ }).click();
    await a.page.getByRole("menuitem", { name: "React 👍", exact: true }).click();
    await expect(originalB.getByRole("button", { name: "👍, 1 reaction" })).toBeVisible();
    await originalB.getByRole("button", { name: "👍, 1 reaction" }).click();
    await expect(originalA.getByRole("button", { name: "👍, 2 reactions" })).toBeVisible();
    await originalA.getByRole("button", { name: "Who reacted with 👍" }).click();
    await expect(
      a.page.getByRole("dialog", { name: "People who reacted with 👍" }).getByText(bName),
    ).toBeVisible();
    await a.page.keyboard.press("Escape");
    await originalA.getByRole("button", { name: "👍, 2 reactions" }).click();
    await expect(originalB.getByRole("button", { name: "👍, 1 reaction" })).toBeVisible();
    report.reactions = true;
    await originalA.getByRole("button", { name: /Actions for message/ }).click();
    await a.page.getByRole("menuitem", { name: "Reply", exact: true }).click();
    await a.page.getByRole("textbox", { name: "Message #interactions" }).fill("A real reply");
    await a.page.getByRole("button", { name: "Send message", exact: true }).click();
    await expect(
      b.page
        .locator("article.message")
        .filter({ hasText: "A real reply" })
        .locator(".reply-reference"),
    ).toContainText("A real two-client message");
    report.replies = true;
    await b.app.context().setOffline(true);
    await b.page.evaluate(() => dispatchEvent(new Event("offline")));
    await originalA.getByRole("button", { name: "👍, 1 reaction" }).click();
    await b.app.context().setOffline(false);
    await b.page.evaluate(() => dispatchEvent(new Event("online")));
    await expect(originalB.getByRole("button", { name: "👍, 2 reactions" })).toBeVisible({
      timeout: 30000,
    });
    report.reconnect = true;
    await enter(a, server.id, voice.id);
    await enter(b, server.id, voice.id);
    await a.page.getByRole("button", { name: "Join room", exact: true }).click();
    await b.page.getByRole("button", { name: "Join room", exact: true }).click();
    await expect(a.page.getByText("2 in room", { exact: true })).toBeAttached({ timeout: 30000 });
    await a.page.evaluate(() => {
      const marker = document.createElement("div");
      marker.id = "capture-content";
      Object.assign(marker.style, {
        position: "fixed",
        top: "10px",
        left: "10px",
        width: "240px",
        height: "240px",
        zIndex: "99999",
        pointerEvents: "none",
      });
      document.body.append(marker);
      let i = 0;
      setInterval(() => {
        marker.style.background = i++ % 2 ? "red" : "blue";
      }, 250);
    });
    await a.page.evaluate(() => {
      const original = navigator.mediaDevices.getDisplayMedia.bind(navigator.mediaDevices);
      navigator.mediaDevices.getDisplayMedia = (...args) => {
        globalThis.__orbitCaptureProbe = {
          started: true,
          focused: document.hasFocus(),
          active: navigator.userActivation.isActive,
        };
        return original(...args).then(
          (stream) => {
            globalThis.__orbitCaptureProbe.resolved = true;
            return stream;
          },
          (error) => {
            globalThis.__orbitCaptureProbe.error = error.name + ": " + error.message;
            throw error;
          },
        );
      };
    });
    const nodesBefore = await pipewireNodes();
    execFileSync("swaymsg", [`[pid=${a.app.process().pid}] focus`]);
    await a.page.getByRole("button", { name: "Share screen", exact: true }).click();
    await a.page.getByRole("radio").first().click();
    await a.page.getByRole("button", { name: "Start sharing", exact: true }).click();
    await expect
      .poll(
        () => {
          try {
            return execFileSync("pgrep", ["-x", "slurp"]).length > 0;
          } catch {
            return false;
          }
        },
        { timeout: 30000 },
      )
      .toBe(true);
    report.portal = true;
    await delay(1000); // Wait for the layer-shell chooser to map after its process starts.
    await writeFile(path.join(runtime, "pointer"), "500 350\n");
    await delay(1000);
    try {
      // Retry only while the native chooser is still running.
      execFileSync("pgrep", ["-x", "slurp"], { stdio: "ignore" });
      await writeFile(path.join(runtime, "pointer"), "500 350\n");
    } catch {
      /* Chooser already completed. */
    }
    const video = b.page.locator(".screen-share-stage video").first();
    await expect(video).toBeVisible({ timeout: 30000 });
    const hashes = new Set();
    const decoded = [];
    for (let i = 0; i < 12; i++) {
      await delay(300);
      const sample = await video.evaluate((element) => {
        const canvas = document.createElement("canvas");
        canvas.width = 64;
        canvas.height = 64;
        const ctx = canvas.getContext("2d");
        ctx.drawImage(element, 0, 0, 64, 64);
        const pixels = ctx.getImageData(0, 0, 64, 64).data;
        let hash = 0;
        for (const value of pixels) hash = (Math.imul(hash, 31) + value) | 0;
        return {
          hash,
          frames: element.getVideoPlaybackQuality().totalVideoFrames,
          width: element.videoWidth,
        };
      });
      if (sample.width > 0) hashes.add(sample.hash);
      decoded.push(sample.frames);
    }
    const nodesActive = await pipewireNodes();
    report.pipewire = nodesActive.some((id) => !nodesBefore.includes(id));
    report.remoteChangingFrames = hashes.size > 1 && decoded.at(-1) > decoded[0];
    if (!report.remoteChangingFrames || !report.pipewire)
      throw new Error("Real changing PipeWire remote frames not proven");
    await a.page.getByRole("button", { name: "Stop sharing", exact: true }).click();
    await expect(b.page.locator(".screen-share-stage video")).toHaveCount(0);
    await expect
      .poll(async () => (await pipewireNodes()).filter((id) => !nodesBefore.includes(id)).length)
      .toBe(0);
    report.stopCleanup = true;
    execFileSync("swaymsg", [`[pid=${a.app.process().pid}] focus`]);
    await a.page.getByRole("button", { name: "Share screen", exact: true }).click();
    await a.page.getByRole("radio").first().click();
    await a.page.getByRole("button", { name: "Start sharing", exact: true }).click();
    await expect
      .poll(
        () => {
          try {
            return execFileSync("pgrep", ["-x", "slurp"]).length > 0;
          } catch {
            return false;
          }
        },
        { timeout: 30000 },
      )
      .toBe(true);
    await delay(1000);
    execFileSync("wtype", ["-s", "500", "-k", "Escape", "-s", "500"]);
    await expect(a.page.getByText(/cancelled or denied|could not start/).first()).toBeVisible();
    await expect(b.page.locator(".screen-share-stage video")).toHaveCount(0);
    report.cancelled = true;
    await writeFile(
      path.join(output, "decoded-frames.json"),
      JSON.stringify({ distinctHashes: hashes.size, decoded }),
    );
  }
} finally {
  await writeFile(path.join(output, "evidence.json"), JSON.stringify(report, null, 2));
  for (const client of clients) {
    if (!report.remoteChangingFrames) {
      console.error(
        (
          await client.page.getByText(/could not start|cancelled or denied/i).allTextContents()
        ).join("\n"),
      );
      console.error(await client.page.evaluate(() => globalThis.__orbitCaptureProbe ?? null));
      console.error(
        client
          .logs()
          .replace(/Bearer\s+\S+/gi, "Bearer [redacted]")
          .slice(-2500),
      );
    }
    await client.app.close().catch(() => {});
  }
  for (const child of children) child.kill();
  for (const proxy of proxies) proxy.close();
}
if (
  Object.entries(report).some(
    ([key, value]) => !(unpackaged && key === "installedPackage") && !value,
  )
)
  throw new Error("Some native Wayland acceptance evidence is missing");
