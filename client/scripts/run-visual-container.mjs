import { spawn } from "node:child_process";
import { readFile } from "node:fs/promises";
import { X509Certificate, createHash } from "node:crypto";
import net from "node:net";
if (process.env.CI !== "1" || process.env.ELECTRON_TEST_MODE !== "1")
  throw new Error("Controlled test mode required");
const proxies = [];
for (const [port, host, target] of [
  [18000, "api", 8000],
  [19000, "minio", 9000],
]) {
  const server = net.createServer((socket) => {
    const upstream = net.connect(target, host, () => {
      socket.pipe(upstream);
      upstream.pipe(socket);
    });
    socket.on("error", () => upstream.destroy());
    upstream.on("error", () => socket.destroy());
    socket.on("close", () => upstream.destroy());
    upstream.on("close", () => socket.destroy());
  });
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", resolve);
  });
  proxies.push(server);
}
const certificate = new X509Certificate(await readFile("/tmp/media.crt"));
const spki = createHash("sha256")
  .update(certificate.publicKey.export({ type: "spki", format: "der" }))
  .digest("base64");
const child = spawn(
  "dbus-run-session",
  [
    "--",
    "xvfb-run",
    "--auto-servernum",
    "--server-args=-screen 0 1920x1080x24 -ac +extension RANDR",
    ...(process.env.ORBITCHAT_GRAPHICAL_SESSION === "1"
      ? ["sh", "scripts/graphical-session.sh"]
      : [
          "node",
          "node_modules/@playwright/test/cli.js",
          "test",
          "--config",
          process.env.ORBITCHAT_E2E_SUITE === "integration"
            ? "playwright.integration.config.ts"
            : "playwright.visual.config.ts",
        ]),
    ...process.argv.slice(2),
  ],
  {
    stdio: "inherit",
    env: { ...process.env, ORBITCHAT_E2E_MEDIA_SPKI: spki },
  },
);
child.on("error", (error) => {
  process.stderr.write(`${error.message}\n`);
  proxies.forEach((server) => server.close());
  process.exitCode = 1;
});
child.on("exit", (code) => {
  proxies.forEach((server) => server.close());
  process.exitCode = code ?? 1;
});
