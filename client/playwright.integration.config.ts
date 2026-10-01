import { defineConfig, devices } from "@playwright/test";

const apiBaseUrl = process.env.ORBITCHAT_INTEGRATION_API ?? "http://127.0.0.1:18000/api/v1/";

export default defineConfig({
  testDir: "tests/e2e/integration",
  outputDir: "artifacts/integration-e2e/results",
  fullyParallel: false,
  workers: 1,
  timeout: 60_000,
  forbidOnly: Boolean(process.env.CI),
  retries: 0,
  reporter: [
    ["line"],
    ["html", { outputFolder: "artifacts/integration-e2e/report", open: "never" }],
  ],
  use: {
    ...devices["Desktop Chrome"],
    baseURL: "http://127.0.0.1:5174",
    headless: true,
    launchOptions: { chromiumSandbox: true },
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
    video: "retain-on-failure",
  },
  webServer: {
    command:
      "npm run build:renderer -- --mode development && npx vite preview --mode development --host 127.0.0.1 --port 5174 --strictPort",
    env: { ...process.env, VITE_API_BASE_URL: apiBaseUrl, VITE_SERVICE_MODE: "real" },
    url: "http://127.0.0.1:5174",
    reuseExistingServer: false,
    stdout: "pipe",
    stderr: "pipe",
    timeout: 60_000,
  },
});
