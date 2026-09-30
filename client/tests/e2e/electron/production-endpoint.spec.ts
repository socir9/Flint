import path from "node:path";
import { mkdir } from "node:fs/promises";

import { _electron as electron, expect, test } from "@playwright/test";

test.skip(
  process.env.ORBITCHAT_E2E_PRODUCTION_RENDERER !== "1",
  "Requires an existing production renderer build",
);

test("production renderer uses DDNS with its exact credentialed CORS origin", async ({
  browserName,
}, testInfo) => {
  void browserName;
  const seenRequests: Array<{ url: string; method: string; origin: string }> = [];
  const launchEnvironment = { ...process.env };
  delete launchEnvironment.ELECTRON_RUN_AS_NODE;
  delete launchEnvironment.VITE_API_BASE_URL;
  delete launchEnvironment.VITE_SERVICE_MODE;
  const userDataPath = testInfo.outputPath("production-endpoint-user-data");
  await mkdir(userDataPath, { recursive: true });

  const application = await electron.launch({
    chromiumSandbox: true,
    args: ["."],
    cwd: path.resolve(import.meta.dirname, "../../.."),
    env: {
      ...launchEnvironment,
      CI: "1",
      ELECTRON_TEST_MODE: "1",
      PLAYWRIGHT_HTML_OPEN: "never",
      ORBITCHAT_TEST_USER_DATA: userDataPath,
    },
  });

  try {
    const page = await application.firstWindow();
    await page.waitForLoadState("domcontentloaded");
    expect(await page.evaluate(() => window.location.origin)).toBe("orbitchat://app");
    await page.route("**/api/v1/auth/login", async (route) => {
      const request = route.request();
      const requestHeaders = request.headers();
      const origin = requestHeaders.origin ?? "missing";
      seenRequests.push({ url: request.url(), method: request.method(), origin });
      const corsHeaders = {
        "access-control-allow-origin": origin,
        "access-control-allow-credentials": "true",
        vary: "Origin",
      };
      if (request.method() === "OPTIONS") {
        await route.fulfill({
          status: 204,
          headers: {
            ...corsHeaders,
            "access-control-allow-methods": "POST, OPTIONS",
            "access-control-allow-headers":
              requestHeaders["access-control-request-headers"] ?? "content-type",
          },
        });
        return;
      }
      await route.fulfill({
        status: 401,
        headers: { ...corsHeaders, "content-type": "application/json" },
        body: JSON.stringify({
          code: "invalid_credentials",
          message: "Deterministic production-endpoint fixture",
          request_id: "ddns-endpoint-fixture",
        }),
      });
    });

    await page.evaluate(() => {
      window.location.hash = "#/auth";
    });
    await page.getByLabel("Email or username").fill("endpoint-fixture");
    await page.getByLabel("Password", { exact: true }).fill("not-a-real-password");
    await page.locator(".auth-submit").click();
    await expect.poll(() => seenRequests.some((request) => request.method === "POST")).toBe(true);

    expect(seenRequests).toContainEqual({
      url: "https://ghostdrive.zapto.org/api/v1/auth/login",
      method: "POST",
      origin: "orbitchat://app",
    });

    const refreshCookieHeaders: string[] = [];
    const refreshOrigins: string[] = [];
    await page.route("https://ghostdrive.zapto.org/api/v1/auth/refresh", async (route) => {
      const requestHeaders = route.request().headers();
      refreshCookieHeaders.push(requestHeaders.cookie ?? "");
      refreshOrigins.push(requestHeaders.origin ?? "missing");
      await route.fulfill({
        status: 200,
        headers: {
          "access-control-allow-origin": requestHeaders.origin ?? "missing",
          "access-control-allow-credentials": "true",
          "content-type": "application/json",
          "set-cookie":
            "__Host-orbitchat_refresh=cookie-transport-probe; Path=/; Secure; HttpOnly; SameSite=None",
          vary: "Origin",
        },
        body: "{}",
      });
    });
    await page.evaluate(async () => {
      for (let attempt = 0; attempt < 2; attempt += 1) {
        await fetch("https://ghostdrive.zapto.org/api/v1/auth/refresh", {
          method: "POST",
          credentials: "include",
        });
      }
    });

    expect(refreshCookieHeaders).toHaveLength(2);
    expect(refreshCookieHeaders[0]).toBe("");
    expect(refreshCookieHeaders[1]).toContain("__Host-orbitchat_refresh=cookie-transport-probe");
    expect(refreshOrigins).toEqual(["orbitchat://app", "orbitchat://app"]);
  } finally {
    await application.close();
  }
});
