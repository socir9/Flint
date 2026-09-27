import path from "node:path";
import { defineConfig } from "@playwright/test";

if (process.env.CI !== "1" || process.env.ORBITCHAT_CAMERA_E2E !== "1")
  throw new Error("Isolated guest camera test required");
if (!/^\/tmp\/orbitchat-camera-[a-f0-9]{10}$/.test(process.env.ORBITCHAT_CAMERA_OUTPUT_DIR ?? ""))
  throw new Error("Owned guest tmp output is required");

const root = path.resolve(import.meta.dirname, "../..");

export default defineConfig({
  testDir: path.join(root, "tests/e2e/visual"),
  testMatch: "camera-devices.spec.ts",
  outputDir: process.env.ORBITCHAT_CAMERA_OUTPUT_DIR,
  workers: 1,
  retries: 0,
  timeout: 600_000,
  expect: { timeout: 90_000 },
  reporter: [["line"]],
  projects: [{ name: "camera-guest", use: { browserName: "chromium" } }],
  webServer: [
    {
      command: "node testinfra/virtual-devices/camera-network.mjs",
      cwd: root,
      env: { ORBITCHAT_CAMERA_GUEST_PROXY: "1" },
      url: "http://127.0.0.1:18000/health/ready",
      reuseExistingServer: false,
      timeout: 120_000,
    },
    {
      command: "node testinfra/virtual-devices/camera-guest-server.mjs",
      cwd: root,
      url: "http://127.0.0.1:5174",
      reuseExistingServer: false,
      timeout: 120_000,
    },
  ],
});
