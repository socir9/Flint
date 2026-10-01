import { expect, test, type Page } from "@playwright/test";

const apiBase = process.env.ORBITCHAT_INTEGRATION_API ?? "http://127.0.0.1:18000/api/v1/";
const password = "synthetic media test password";
// Test-only synthetic devices. No host device or Electron permission change.
test.use({
  launchOptions: {
    chromiumSandbox: true,
    args: [
      "--use-fake-device-for-media-stream",
      "--use-fake-ui-for-media-stream",
      ...(process.env.ORBITCHAT_E2E_MEDIA_SPKI
        ? [`--ignore-certificate-errors-spki-list=${process.env.ORBITCHAT_E2E_MEDIA_SPKI}`]
        : []),
    ],
  },
  ignoreHTTPSErrors: true,
  permissions: ["microphone", "camera"],
});

async function register(page: Page, username: string, displayName: string) {
  await page.goto("/#/auth");
  await page.getByRole("button", { name: "Create account", exact: true }).click();
  await page.getByLabel("Display name").fill(displayName);
  await page.getByLabel("Username").fill(username);
  await page.locator('input[name="password"]').fill(password);
  await page.locator(".auth-submit").click();
  await expect(page.getByRole("heading", { name: /All friends/u })).toBeVisible();
}

test("two real DM participants exchange synthetic LiveKit media and hang up", async ({
  browser,
  page,
  request,
}) => {
  const suffix = Date.now().toString().slice(-9);
  const aliceName = `ma_${suffix}`;
  const bobName = `mb_${suffix}`;
  const bobContext = await browser.newContext({
    baseURL: "http://127.0.0.1:5174",
    ignoreHTTPSErrors: true,
    permissions: ["microphone", "camera"],
  });
  const bobPage = await bobContext.newPage();
  try {
    await register(page, aliceName, "Media Alice");
    await register(bobPage, bobName, "Media Bob");
    const authenticate = async (username: string) => {
      const response = await request.post(`${apiBase}auth/login`, {
        data: { username, password, device_name: "Headless setup" },
      });
      expect(response.status(), await response.text()).toBe(200);
      return (await response.json()) as { access_token: string };
    };
    const alice = await authenticate(aliceName);
    const bob = await authenticate(bobName);
    const headersA = { Authorization: `Bearer ${alice.access_token}` };
    const headersB = { Authorization: `Bearer ${bob.access_token}` };
    const bobUser = await request.get(`${apiBase}users/me`, { headers: headersB });
    const bobId = ((await bobUser.json()) as { id: string }).id;
    const friendship = await request.post(`${apiBase}friends/requests`, {
      headers: headersA,
      data: { recipient_id: bobId },
    });
    expect(friendship.status(), await friendship.text()).toBe(201);
    await bobPage.getByRole("link", { name: "Requests", exact: true }).click();
    await bobPage
      .getByRole("button", { name: "Accept Media Alice's request", exact: true })
      .click();
    await page.getByRole("button", { name: "Message Media Bob", exact: true }).click();
    await page.getByRole("button", { name: "Start a call with Media Bob", exact: true }).click();
    await expect(bobPage.getByRole("dialog", { name: "Media Alice is calling" })).toBeVisible();
    await bobPage.getByRole("button", { name: "Accept", exact: true }).click();
    await expect(page.getByText("2 in room", { exact: true })).toBeVisible({ timeout: 20000 });
    await expect(bobPage.getByText("2 in room", { exact: true })).toBeVisible();
    await page.getByRole("button", { name: "Mute", exact: true }).click();
    await expect(page.getByRole("button", { name: "Unmute", exact: true })).toBeVisible();
    await page.getByRole("button", { name: "Camera on", exact: true }).click();
    await expect(page.getByRole("button", { name: "Camera off", exact: true })).toBeVisible();
    await page.getByRole("button", { name: "Hang up", exact: true }).click();
    await expect(
      page.getByRole("textbox", { name: "Message Media Bob", exact: true }),
    ).toBeVisible();
    await expect(bobPage.getByRole("button", { name: "Hang up", exact: true })).not.toBeVisible();
  } finally {
    await bobContext.close();
  }
});
