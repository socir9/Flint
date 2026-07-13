import { defineConfig } from "@playwright/test";

if (
  process.env.CI !== "1" ||
  process.env.ELECTRON_TEST_MODE !== "1" ||
  process.env.PLAYWRIGHT_HTML_OPEN !== "never"
) {
  throw new Error(
    "Electron E2E requires CI=1, ELECTRON_TEST_MODE=1, and PLAYWRIGHT_HTML_OPEN=never",
  );
}

export default defineConfig({
  testDir: "tests/e2e/electron",
  outputDir: "artifacts/electron-e2e/results",
  fullyParallel: false,
  workers: 1,
  timeout: 60_000,
  forbidOnly: true,
  retries: 0,
  reporter: [["line"], ["html", { outputFolder: "artifacts/electron-e2e/report", open: "never" }]],
  use: {
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
    video: "retain-on-failure",
  },
});
