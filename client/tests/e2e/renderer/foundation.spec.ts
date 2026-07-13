import { mkdir } from "node:fs/promises";
import path from "node:path";

import { expect, test } from "@playwright/test";

test("renders the responsive accessible foundation without console errors", async ({ page }) => {
  const errors: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await page.goto("/#/welcome");
  await expect(
    page.getByRole("heading", { name: "Conversation with room to breathe." }),
  ).toBeVisible();
  await expect(page.getByRole("link", { name: "Skip to conversation" })).toBeVisible();
  await page.setViewportSize({ width: 800, height: 720 });
  await expect(page.locator("main")).toBeVisible();

  const directory = path.join(process.cwd(), "artifacts", "screenshots");
  await mkdir(directory, { recursive: true });
  await page.screenshot({ path: path.join(directory, "m0-foundation.png"), fullPage: true });
  expect(errors).toEqual([]);
});

test("respects reduced motion and keyboard focus", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/#/welcome");
  await expect(
    page.getByRole("heading", { name: "Conversation with room to breathe." }),
  ).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(page.getByRole("link", { name: "Skip to conversation" })).toBeFocused();
  const durationMilliseconds = await page.locator(".button").evaluate((element) => {
    const duration = getComputedStyle(element).transitionDuration;
    return duration.endsWith("ms")
      ? Number.parseFloat(duration)
      : Number.parseFloat(duration) * 1000;
  });
  expect(durationMilliseconds).toBeLessThanOrEqual(0.001);
});
