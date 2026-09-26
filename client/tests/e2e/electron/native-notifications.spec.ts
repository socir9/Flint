import { execFileSync, spawn } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";

import { _electron as electron, expect, test } from "@playwright/test";
import type { NativeServices } from "../../../src/main/native-services";
import { createFixtureSnapshot } from "../../../src/renderer/services/mock/fixtures";

test("native notification API reaches D-Bus and its action opens the exact conversation", async () => {
  test.skip(
    process.env.ORBITCHAT_NATIVE_NOTIFICATIONS !== "1",
    "Requires isolated Linux notification image",
  );
  expect(process.platform).toBe("linux");
  expect(existsSync("/run/orbitchat-isolated-notifications")).toBe(true);
  expect(process.env.DBUS_SESSION_BUS_ADDRESS).toBeTruthy();
  expect(process.env.DISPLAY).toBeTruthy();
  const windowManager = spawn("openbox", [], { stdio: "ignore" });
  const daemon = spawn("dunst", [], { stdio: "ignore" });
  const control = (...args: string[]) =>
    execFileSync("dunstctl", args, { encoding: "utf8", timeout: 5000 }).trim();
  const env = Object.fromEntries(
    Object.entries(process.env).filter(
      (entry): entry is [string, string] => typeof entry[1] === "string",
    ),
  );
  delete env.ELECTRON_RUN_AS_NODE;
  const application = await electron.launch({
    chromiumSandbox: true,
    args: ["."],
    cwd: path.resolve(import.meta.dirname, "../../.."),
    env,
  });
  try {
    await expect.poll(() => control("is-paused")).toBe("false");
    control("close-all");
    const page = await application.firstWindow();
    await page.getByLabel("Email or username").fill("ada");
    await page.getByLabel("Password", { exact: true }).fill("orbit-demo");
    await page.locator(".auth-submit").click();
    await expect(page.getByRole("heading", { name: /All friends/u })).toBeVisible();
    const supported = await application.evaluate(({ Notification }) => Notification.isSupported());
    expect(supported).toBe(true);
    const target = {
      userId: "user-ada",
      scopeId: "dm-niko",
      messageId: createFixtureSnapshot().messagesByScope["dm-niko"]![0]!.id,
    };
    const shown = await application.evaluate(async ({ BrowserWindow }, notificationTarget) => {
      const requireModule = process
        .getBuiltinModule("module")
        .createRequire(`${process.cwd()}/package.json`);
      const { NativeServices: Service } = requireModule(
        "./dist/electron/main/native-services.js",
      ) as { NativeServices: new (testMode: boolean) => NativeServices };
      const scope = globalThis as typeof globalThis & { notificationService: NativeServices };
      scope.notificationService = new Service(false);
      const owner = BrowserWindow.getAllWindows()[0]!;
      const request = { title: "OrbitChat", body: "New message", target: notificationTarget };
      const first = await scope.notificationService.showNotification(request, owner.webContents.id);
      const duplicate = await scope.notificationService.showNotification(
        request,
        owner.webContents.id,
      );
      return { first, duplicate };
    }, target);
    expect(shown).toEqual({ first: true, duplicate: false });
    await expect.poll(() => control("count", "displayed")).toBe("1");
    control("action", "0");
    await expect(page).toHaveURL(new RegExp(`/app/dm/dm-niko\\?message=${target.messageId}`));
    await expect(page.locator(`[data-message-id="${target.messageId}"]`)).toHaveClass(
      /message--highlighted/u,
    );
    await expect(page.getByRole("textbox", { name: "Message Niko Vale" })).toBeVisible();
    expect(
      await application.evaluate(({ BrowserWindow }) =>
        BrowserWindow.getAllWindows()[0]!.isFocused(),
      ),
    ).toBe(true);
    const foreground = await application.evaluate(async ({ BrowserWindow }) => {
      const scope = globalThis as typeof globalThis & { notificationService: NativeServices };
      return scope.notificationService.showNotification(
        { title: "OrbitChat", body: "New message" },
        BrowserWindow.getAllWindows()[0]!.webContents.id,
      );
    });
    expect(foreground).toBe(false);
    await application.evaluate(() => {
      const scope = globalThis as typeof globalThis & { notificationService: NativeServices };
      scope.notificationService.clearNotifications();
    });
    await expect.poll(() => control("count", "displayed")).toBe("0");
  } finally {
    await application.close();
    daemon.kill();
    windowManager.kill();
  }
});
