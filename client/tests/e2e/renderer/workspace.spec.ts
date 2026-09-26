import { mkdir } from "node:fs/promises";
import path from "node:path";

import { expect, test, type Page } from "@playwright/test";

const screenshots = path.join(process.cwd(), "artifacts", "screenshots");

async function login(page: Page) {
  await page.goto("/#/auth");
  await page.getByLabel("Email or username").fill("ada");
  await page.getByLabel("Password", { exact: true }).fill("orbit-demo");
  await page.locator(".auth-submit").click();
  await expect(page.getByRole("heading", { name: /All friends/u })).toBeVisible();
}

test.beforeAll(async () => mkdir(screenshots, { recursive: true }));

test("authenticates and completes relationship and messaging flows", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await login(page);
  await page.screenshot({ path: path.join(screenshots, "m1-friends.png") });

  await page.getByRole("link", { name: /Requests/u }).click();
  await page.getByRole("button", { name: "Accept Jules North's request" }).click();
  await page.getByRole("link", { name: "Friends", exact: true }).click();
  await expect(page.getByText("Jules North")).toBeVisible();

  await page.getByRole("link", { name: /Niko Vale/u }).click();
  const composer = page.getByRole("textbox", { name: "Message Niko Vale" });
  await composer.fill("A deterministic hello from Playwright");
  await composer.press("Enter");
  await expect(
    page.getByLabel("Message history").getByText("A deterministic hello from Playwright"),
  ).toBeVisible();
  await expect(page.getByText("Sending…")).toBeHidden();
  // The composer keeps the draft until the server confirms the send (#41).
  await expect(composer).toHaveValue("");
  await page.screenshot({ path: path.join(screenshots, "m2-direct-message.png") });
  expect(errors).toEqual([]);
});

test("navigates community settings and deterministic call controls", async ({ page }) => {
  await login(page);
  await page.getByRole("link", { name: "Drift Lab" }).click();
  await expect(page.getByRole("textbox", { name: "Message #landing-pad" })).toBeVisible();
  await page.screenshot({ path: path.join(screenshots, "m2-text-channel.png") });

  await page.getByRole("link", { name: /Hush Room/u }).click();
  await page.getByRole("button", { name: "Join room" }).click();
  await expect(page.getByRole("button", { name: "Mute", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Camera on", exact: true }).click();
  await expect(page.getByRole("button", { name: "Camera off", exact: true })).toBeVisible();
  await page.screenshot({ path: path.join(screenshots, "m4-call-grid.png") });

  await page.getByRole("link", { name: "Settings" }).click();
  await page.getByRole("link", { name: "Appearance" }).click();
  await page.getByRole("button", { name: "Light" }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await page.screenshot({ path: path.join(screenshots, "m5-appearance-light.png") });
  await page.getByRole("link", { name: "Accessibility" }).click();
  await page.getByRole("checkbox", { name: "Extra contrast" }).check();
  await expect(page.locator("html")).toHaveAttribute("data-contrast", "extra");
  await page.getByRole("slider", { name: "Text size" }).fill("1.05");
  await expect(page.locator("html")).toHaveCSS("--text-scale", "1.05");
  await page.getByRole("checkbox", { name: "Reduce motion" }).check();
  await expect(page.locator("html")).toHaveAttribute("data-motion", "reduced");
  await page.getByRole("link", { name: "Voice & audio" }).click();
  await page.getByRole("button", { name: "Test microphone" }).click();
  await expect(page.getByText("Input level 62 percent")).toBeVisible();
  await page.getByRole("button", { name: "Stop test" }).click();
  await page.getByRole("link", { name: "Video" }).click();
  await page.getByRole("button", { name: "Start preview" }).click();
  await expect(
    page.getByRole("img", { name: "Deterministic camera color-bar preview" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Stop preview" }).click();
});

test("keeps navigation keyboard-accessible at the minimum desktop width", async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 640 });
  await login(page);
  const toggle = page.getByRole("button", { name: "Open navigation panel" });
  await expect(toggle).toBeVisible();
  await toggle.focus();
  await toggle.press("Enter");
  await expect(page.getByRole("link", { name: /Niko Vale/u })).toBeVisible();
  await page.getByRole("link", { name: /Niko Vale/u }).click();
  await expect(page.getByRole("textbox", { name: "Message Niko Vale" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Open navigation panel" })).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  await page.screenshot({ path: path.join(screenshots, "m5-narrow-desktop.png") });
  await page.getByRole("link", { name: "OrbitChat home" }).click();
  await expect(page.getByRole("heading", { name: /All friends/u })).toBeVisible();
});
