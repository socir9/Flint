import { defineConfig } from "@playwright/test";
if (
  process.env.CI !== "1" ||
  process.env.ELECTRON_TEST_MODE !== "1" ||
  process.env.PLAYWRIGHT_HTML_OPEN !== "never"
)
  throw new Error("Visual Electron tests require controlled CI and hidden test mode");
if (!/^[a-z0-9_]{4,20}$/.test(process.env.ORBITCHAT_E2E_RUN_ID ?? ""))
  throw new Error("Set a unique ORBITCHAT_E2E_RUN_ID for the disposable test database");
export default defineConfig({
  testDir: "tests/e2e/visual",
  outputDir: "artifacts/visual-e2e/results",
  workers: 1,
  fullyParallel: false,
  retries: 0,
  timeout: 180_000,
  forbidOnly: true,
  expect: {
    timeout: 15_000,
    toHaveScreenshot: { animations: "disabled", maxDiffPixelRatio: 0.002, threshold: 0.15 },
  },
  snapshotPathTemplate: "{testDir}/baselines/{platform}/{projectName}/{arg}{ext}",
  reporter: [["line"], ["html", { outputFolder: "artifacts/visual-e2e/report", open: "never" }]],
  projects: [
    { name: "dark-desktop", metadata: { width: 1280, height: 800, theme: "Dark", scale: 1 } },
    { name: "light-compact", metadata: { width: 960, height: 720, theme: "Light", scale: 1 } },
    { name: "dark-scaled", metadata: { width: 1280, height: 900, theme: "Dark", scale: 1.25 } },
  ],
  webServer: {
    command: "npm run preview -- --mode integration --port 5174",
    url: "http://127.0.0.1:5174",
    reuseExistingServer: false,
    timeout: 30_000,
  },
});
