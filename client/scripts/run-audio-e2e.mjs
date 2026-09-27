import { spawn } from "node:child_process";
import console from "node:console";
import { createServer } from "node:http";
import { startAudioFixture } from "../testinfra/virtual-devices/audio-fixture.mjs";

if (
  process.env.CI !== "1" ||
  process.env.ELECTRON_TEST_MODE !== "1" ||
  process.env.ORBITCHAT_AUDIO_E2E !== "1"
)
  throw new Error("Isolated audio E2E mode required");

const fixture = await startAudioFixture();
const monitor = createServer(async (request, response) => {
  const gain = /^\/gain\/microphone-([ab])\/(0|25|100)$/.exec(request.url ?? "");
  if (request.method === "POST" && gain) {
    try {
      const applied = fixture.setMicrophoneGain(gain[1], Number(gain[2]));
      response
        .writeHead(200, { "content-type": "application/json" })
        .end(JSON.stringify({ applied }));
    } catch (error) {
      response.writeHead(500).end(String(error));
    }
    return;
  }
  if (
    request.method === "POST" &&
    ["/remove/microphone-b", "/remove/output-b"].includes(request.url)
  ) {
    try {
      const inventory = fixture.removeDevice(request.url.slice("/remove/".length));
      response
        .writeHead(200, { "content-type": "application/json" })
        .end(JSON.stringify({ inventory, defaults: fixture.defaultRoutes() }));
    } catch (error) {
      response.writeHead(500).end(String(error));
    }
    return;
  }
  if (request.method !== "GET" || request.url !== "/measure") {
    response.writeHead(404).end();
    return;
  }
  try {
    const measurements = await fixture.captureOutputs();
    response
      .writeHead(200, { "content-type": "application/json" })
      .end(JSON.stringify(measurements));
  } catch (error) {
    response.writeHead(500).end(String(error));
  }
});
try {
  await new Promise((resolve, reject) => {
    monitor.once("error", reject);
    monitor.listen(0, "127.0.0.1", resolve);
  });
  fixture.env.ORBITCHAT_AUDIO_MONITOR_URL = `http://127.0.0.1:${monitor.address().port}/measure`;
  fixture.env.ORBITCHAT_AUDIO_REFERENCE = JSON.stringify(fixture.reference);
  console.log(`Audio source reference: ${fixture.env.ORBITCHAT_AUDIO_REFERENCE}`);
  const child = spawn(
    "node",
    [
      "node_modules/@playwright/test/cli.js",
      "test",
      "--config",
      "playwright.visual.config.ts",
      "audio-devices.spec.ts",
      ...process.argv.slice(2),
    ],
    { env: fixture.env, stdio: "inherit" },
  );
  const status = await new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("close", (code, signal) => resolve({ code, signal }));
  });
  process.exitCode = status.code ?? 1;
  console.log(
    `Audio Playwright child exit: ${status.code ?? "null"}; signal: ${status.signal ?? "none"}`,
  );
} finally {
  monitor.close();
  console.log(`Audio feeder exits before cleanup: ${JSON.stringify(fixture.feederExits)}`);
  if (fixture.feederExits.some(({ side }) => side !== "b")) process.exitCode = 1;
  fixture.stop();
}
