import { expect, test, type APIRequestContext, type Page } from "@playwright/test";

const apiBase = process.env.ORBITCHAT_INTEGRATION_API ?? "http://127.0.0.1:18000/api/v1/";
const password = "correct horse battery staple";

async function api<T>(
  request: APIRequestContext,
  method: "get" | "post",
  path: string,
  token: string,
  data?: unknown,
  expected = 200,
): Promise<T> {
  const response = await request[method](`${apiBase}${path}`, {
    headers: { Authorization: `Bearer ${token}`, "Idempotency-Key": crypto.randomUUID() },
    ...(data === undefined ? {} : { data }),
  });
  expect(response.status(), await response.text()).toBe(expected);
  return (response.status() === 204 ? undefined : await response.json()) as T;
}

async function register(request: APIRequestContext, username: string, displayName: string) {
  const response = await request.post(`${apiBase}auth/register`, {
    data: { username, display_name: displayName, password, device_name: "Moderation runner" },
  });
  expect(response.status(), await response.text()).toBe(201);
  return ((await response.json()) as { access_token: string }).access_token;
}

async function signIn(page: Page, username: string) {
  await page.goto("/#/auth");
  await page.getByLabel("Email or username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(password);
  await page.locator(".auth-submit").click();
  await expect(page.getByRole("heading", { name: /All friends/u })).toBeVisible();
}

async function openChannel(page: Page, serverName: string) {
  await page.getByRole("link", { name: serverName, exact: true }).click();
  await page.getByRole("link", { name: /^general/u }).click();
}

async function moderateBob(page: Page, action: string, confirm: string, reason?: string) {
  const members = page.getByRole("complementary", { name: "Moderation Lab members" });
  await members.getByRole("button", { name: /Bob Moderation/u }).click();
  await page
    .getByRole("dialog", { name: "Bob Moderation profile" })
    .getByRole("button", { name: action, exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: new RegExp(`Bob Moderation$`, "u") });
  if (reason) await dialog.getByLabel(/Reason/u).fill(reason);
  await dialog.getByRole("button", { name: confirm, exact: true }).click();
  await expect(dialog).toHaveCount(0);
}

test("moderator kicks, bans, times out and deletes messages across two live accounts", async ({
  browser,
  page,
  request,
}) => {
  test.setTimeout(120_000);
  const suffix = Date.now().toString().slice(-9);
  const aliceName = `mod_a_${suffix}`;
  const bobName = `mod_b_${suffix}`;
  const alice = await register(request, aliceName, "Alice Moderator");
  const bob = await register(request, bobName, "Bob Moderation");
  const server = await api<{ id: string }>(
    request,
    "post",
    "servers",
    alice,
    { name: "Moderation Lab" },
    201,
  );
  const channel = await api<{ id: string }>(
    request,
    "post",
    `servers/${server.id}/channels`,
    alice,
    { type: "text", name: "general" },
    201,
  );
  const invite = await api<{ code: string }>(
    request,
    "post",
    `servers/${server.id}/invites`,
    alice,
    {},
    201,
  );
  await api(request, "post", `invites/${invite.code}/join`, bob, undefined, 200);
  const spam = `Bob spam ${suffix}`;
  await api(request, "post", `channels/${channel.id}/messages`, bob, { content: spam }, 201);

  await signIn(page, aliceName);
  await openChannel(page, "Moderation Lab");
  const bobContext = await browser.newContext();
  try {
    const bobPage = await bobContext.newPage();
    await signIn(bobPage, bobName);
    await openChannel(bobPage, "Moderation Lab");
    const bobComposer = bobPage.getByRole("textbox", { name: "Message #general" });
    await expect(bobComposer).toBeVisible();

    // Timeout: realtime restriction for Bob, enforced by the backend, then removal restores it.
    await moderateBob(page, "Time out", "Time out member", "Cool down");
    await expect(bobPage.getByText(/You are timed out in this server until/u)).toBeVisible();
    await expect(bobComposer).toHaveCount(0);
    const blocked = await request.post(`${apiBase}channels/${channel.id}/messages`, {
      headers: { Authorization: `Bearer ${bob}`, "Idempotency-Key": crypto.randomUUID() },
      data: { content: "trying anyway" },
    });
    expect(blocked.status()).toBe(403);
    expect(((await blocked.json()) as { error: { code: string } }).error.code).toBe(
      "member_timed_out",
    );
    await expect(
      page
        .getByRole("complementary", { name: "Moderation Lab members" })
        .getByLabel(/Timed out until/u),
    ).toBeVisible();
    await moderateBob(page, "Remove timeout", "Remove timeout");
    await expect(bobComposer).toBeVisible();

    // Moderator deletion propagates to both live clients.
    const history = page.getByLabel("Message history");
    await history.getByText(spam, { exact: true }).click({ button: "right" });
    await page.getByRole("menuitem", { name: "Delete as moderator" }).click();
    const deleteDialog = page.getByRole("dialog", { name: "Delete message from Bob Moderation" });
    await deleteDialog.getByLabel(/Reason/u).fill("Spam");
    await deleteDialog.getByRole("button", { name: "Delete message", exact: true }).click();
    for (const current of [page, bobPage]) {
      const timeline = current.getByLabel("Message history");
      await expect(timeline.getByText("This message was removed.")).toBeVisible();
      await expect(timeline.getByText(spam, { exact: true })).toHaveCount(0);
    }

    // Kick: Bob loses the server immediately and can rejoin with an invitation.
    await moderateBob(page, "Kick", "Kick member", "Warning");
    await expect(bobPage.getByRole("link", { name: "Moderation Lab", exact: true })).toHaveCount(0);
    await expect(
      page
        .getByRole("complementary", { name: "Moderation Lab members" })
        .getByRole("button", { name: /Bob Moderation/u }),
    ).toHaveCount(0);
    const revoked = await request.get(`${apiBase}channels/${channel.id}/messages`, {
      headers: { Authorization: `Bearer ${bob}` },
    });
    expect(revoked.status()).toBe(404);
    await api(request, "post", `invites/${invite.code}/join`, bob, undefined, 200);
    await bobPage.reload();
    await expect(bobPage.getByRole("link", { name: "Moderation Lab", exact: true })).toBeVisible();
    await page.reload();
    await openChannel(page, "Moderation Lab");

    // Ban: access is revoked, invitations cannot bypass it and reconnecting keeps it revoked.
    await moderateBob(page, "Ban", "Ban member", "Raid");
    await expect(bobPage.getByRole("link", { name: "Moderation Lab", exact: true })).toHaveCount(0);
    const rejoin = await request.post(`${apiBase}invites/${invite.code}/join`, {
      headers: { Authorization: `Bearer ${bob}` },
    });
    expect(rejoin.status()).toBe(403);
    await bobPage.reload();
    await expect(
      bobPage.getByRole("link", { name: "Home and direct messages", exact: true }),
    ).toBeVisible();
    await expect(bobPage.getByRole("link", { name: "Moderation Lab", exact: true })).toHaveCount(0);
  } finally {
    await bobContext.close();
  }
});
