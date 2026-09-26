import process from "node:process";
import console from "node:console";
import { setTimeout } from "node:timers";
import { spawn, execFileSync } from "node:child_process";
import { writeFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import path from "node:path";
import { expect } from "@playwright/test";
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const alive = (name) => {
  try {
    return execFileSync("pgrep", ["-x", name]).length > 0;
  } catch {
    return false;
  }
};
const walk = (node) => [
  node,
  ...(node.nodes ?? []).flatMap(walk),
  ...(node.floating_nodes ?? []).flatMap(walk),
];

export async function runInstalled({
  aName,
  bName,
  password,
  spki,
  runtime,
  output,
  pipewireNodes,
}) {
  const clients = [];
  const report = {
    installedPackage: true,
    nativeWayland: false,
    xwayland: false,
    portal: false,
    pipewire: false,
    remoteChangingFrames: false,
    stopCleanup: false,
    cancelled: false,
  };
  async function launch(label, username) {
    const child = spawn(
      "/usr/bin/orbitchat",
      [
        "--ozone-platform=wayland",
        "--user-data-dir=" + path.join(runtime, label),
        "--host-resolver-rules=MAP media.orbitchat.example 127.0.0.1:18443",
        "--ignore-certificate-errors-spki-list=" + spki,
      ],
      {
        env: {
          ...process.env,
          ELECTRON_TEST_MODE: "0",
          ORBITCHAT_PACKAGE_SCREEN_SHARE: "1",
          WAYLAND_DEBUG: "client",
        },
        stdio: ["ignore", "pipe", "pipe"],
      },
    );
    const client = { child, state: {}, security: null, protocol: false };
    clients.push(client);
    for (const stream of [child.stdout, child.stderr]) {
      let pending = "";
      stream.on("data", (data) => {
        pending += String(data);
        const lines = pending.split("\n");
        pending = lines.pop();
        for (const line of lines) {
          if (/wl_display|wl_registry|xdg_wm_base/.test(line)) client.protocol = true;
          for (const [prefix, key] of [
            ["ORBITCHAT_SHARE_STATE ", "state"],
            ["ORBITCHAT_SHARE_SECURITY ", "security"],
          ]) {
            const start = line.indexOf(prefix);
            if (start >= 0) {
              try {
                client[key] = JSON.parse(line.slice(start + prefix.length));
              } catch {
                /* incomplete console line */
              }
            }
          }
        }
      });
    }
    await expect.poll(() => !!client.state.controls?.identifier, { timeout: 30000 }).toBe(true);
    const s = client.security;
    if (!s?.sandbox || !s.contextIsolation || s.nodeIntegration)
      throw new Error("Installed security observation failed");
    execFileSync("swaymsg", [
      `[pid=${child.pid}] floating enable, resize set 1000 700, move position 40 40, focus`,
    ]);
    await delay(700);
    await click(client, "identifier");
    execFileSync("wtype", ["-s", "500", "-d", "40", username, "-s", "500"]);
    await click(client, "password");
    execFileSync("wtype", ["-s", "500", "-d", "40", password, "-s", "500"]);
    await click(client, "login");
    await click(client, "server");
    await click(client, "voice");
    await click(client, "join");
    await expect.poll(() => !!client.state.controls?.share, { timeout: 30000 }).toBe(true);
    return client;
  }
  async function click(client, key) {
    await expect.poll(() => !!client.state.controls?.[key], { timeout: 30000 }).toBe(true);
    execFileSync("swaymsg", [`[pid=${client.child.pid}] focus`]);
    await delay(350);
    const tree = JSON.parse(execFileSync("swaymsg", ["-t", "get_tree"], { encoding: "utf8" }));
    const surface = walk(tree).find((n) => n.pid === client.child.pid);
    if (surface?.shell !== "xdg_shell" || !client.protocol)
      throw new Error("Native installed surface not verified");
    report.nativeWayland = true;
    const [x, y] = client.state.controls[key];
    console.info("native input", key, [x, y], surface.rect, surface.window_rect);
    const px = Math.round(surface.rect.x + (surface.window_rect?.x ?? 0) + x);
    const py = Math.round(
      surface.rect.y + (surface.window_rect?.y ?? surface.deco_rect?.height ?? 0) + y,
    );
    await writeFile(path.join(runtime, "pointer"), `${px} ${py}\n`);
    await delay(400);
  }
  async function begin(client) {
    await click(client, "share");
    await click(client, "source");
    await click(client, "start");
  }
  try {
    const a = await launch("installed-a", aName),
      b = await launch("installed-b", bName);
    const session = JSON.parse(execFileSync("swaymsg", ["-t", "get_tree"], { encoding: "utf8" }));
    if (process.env.DISPLAY || walk(session).some((n) => n.shell === "xwayland"))
      throw new Error("XWayland must be disabled for native Wayland evidence");
    report.xwayland = "disabled";
    const failure = process.env.ORBITCHAT_PORTAL_FAILURE;
    if (failure === "pipewire" && existsSync(path.join(runtime, "pipewire-0")))
      throw new Error("Missing-PipeWire test unexpectedly has a server socket");
    const before = new Set(failure === "pipewire" ? [] : await pipewireNodes());
    await begin(a);
    if (failure) {
      await expect.poll(() => a.state.error, { timeout: 45000 }).toBe(true);
      await expect.poll(() => b.state.video, { timeout: 10000 }).toBe(false);
      await expect
        .poll(
          async () =>
            (failure === "pipewire" ? [] : await pipewireNodes()).filter((x) => !before.has(x))
              .length,
          {
            timeout: 10000,
          },
        )
        .toBe(0);
      return {
        installedPackage: true,
        nativeWayland: report.nativeWayland,
        xwayland: report.xwayland,
        scenario: failure,
        failedSafely: true,
        remoteTrackAbsent: true,
      };
    }
    await expect.poll(() => alive("slurp"), { timeout: 30000 }).toBe(true);
    report.portal = true;
    await delay(1200);
    await writeFile(path.join(runtime, "pointer"), "1200 750\n");
    await expect
      .poll(() => b.state.liveTrack && b.state.decoded > 0, { timeout: 30000 })
      .toBe(true);
    const nodes = (failure === "pipewire" ? [] : await pipewireNodes()).filter(
      (x) => !before.has(x),
    );
    if (!nodes.length) throw new Error("No real PipeWire capture node");
    report.pipewire = true;
    execFileSync("swaymsg", [`[pid=${b.child.pid}] focus`]);
    const hashes = new Set(),
      decoded = [];
    for (let i = 0; i < 12; i++) {
      const color = i % 2 ? "#cc2222" : "#22cc88";
      execFileSync("swaymsg", ["output", "HEADLESS-1", "bg", color, "solid_color"]);
      await delay(600);
      hashes.add(b.state.hash);
      decoded.push(b.state.decoded);
    }
    if (hashes.size < 3 || decoded.at(-1) <= decoded[0] + 5)
      throw new Error("Changing remote decoded frames not proven");
    report.remoteChangingFrames = true;
    await writeFile(
      path.join(output, "installed-decoded-frames.json"),
      JSON.stringify({ distinctHashes: hashes.size, decoded }),
    );
    await click(a, "stop");
    await expect.poll(() => b.state.video, { timeout: 15000 }).toBe(false);
    await expect
      .poll(
        async () =>
          (failure === "pipewire" ? [] : await pipewireNodes()).filter((x) => !before.has(x))
            .length,
        {
          timeout: 10000,
        },
      )
      .toBe(0);
    await expect.poll(() => a.state.video || a.state.liveTrack, { timeout: 10000 }).toBe(false);
    report.stopCleanup = true;
    await begin(a);
    await expect.poll(() => alive("slurp"), { timeout: 30000 }).toBe(true);
    await delay(1200);
    execFileSync("wtype", ["-s", "500", "-k", "Escape", "-s", "500"]);
    await expect.poll(() => a.state.error, { timeout: 15000 }).toBe(true);
    await expect.poll(() => b.state.video, { timeout: 10000 }).toBe(false);
    report.cancelled = true;
    return report;
  } catch (error) {
    execFileSync("grim", [path.join(output, "installed-failure.png")]);
    console.error(JSON.stringify(clients.map((c) => c.state)));
    console.error(
      "Installed probe observations",
      clients.map((c) => ({
        state: c.state,
        security: c.security,
        protocol: c.protocol,
        exit: c.child.exitCode,
      })),
    );
    throw error;
  } finally {
    for (const client of clients) client.child.kill();
    await Promise.all(
      clients.map((c) =>
        c.child.exitCode !== null
          ? Promise.resolve()
          : new Promise((resolve) => {
              c.child.once("exit", resolve);
              setTimeout(() => {
                c.child.kill("SIGKILL");
                resolve();
              }, 3000).unref();
            }),
      ),
    );
  }
}
