import { defineConfig, devices } from "@playwright/test";

const rendererE2ePort = Number(process.env.ORBITCHAT_RENDERER_E2E_PORT ?? 5173);
if (!Number.isSafeInteger(rendererE2ePort) || rendererE2ePort < 1 || rendererE2ePort > 65535)
  throw new Error("ORBITCHAT_RENDERER_E2E_PORT must be a valid TCP port");
const rendererE2eUrl = `http://127.0.0.1:${rendererE2ePort}`;

export default defineConfig({
  testDir: "tests/e2e/renderer",
  outputDir: "artifacts/renderer-e2e/results",
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  retries: process.env.CI ? 1 : 0,
  reporter: [["line"], ["html", { outputFolder: "artifacts/renderer-e2e/report", open: "never" }]],
  use: {
    ...devices["Desktop Chrome"],
    baseURL: rendererE2eUrl,
    headless: true,
    launchOptions: { chromiumSandbox: true },
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
    video: "retain-on-failure",
  },
  webServer: {
    command: `npm run build:renderer:test && node ./node_modules/vite/bin/vite.js preview --host 127.0.0.1 --port ${rendererE2ePort} --strictPort`,
    url: rendererE2eUrl,
    reuseExistingServer: false,
    stdout: "pipe",
    stderr: "pipe",
    timeout: 60_000,
  },
});
