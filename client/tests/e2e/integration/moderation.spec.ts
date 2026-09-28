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
}, testInfo) => {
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
    await moderateBob(page, "Remove timeout", "Remove timeout", "Review complete");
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
    await page.getByRole("button", { name: "Server bans" }).click();
    const bans = page.getByRole("dialog", { name: "Server bans" });
    await expect(bans.getByText("Bob Moderation")).toBeVisible();
    await expect(bans.getByText("Raid")).toBeVisible();
    const desktopViewport = page.viewportSize() ?? { width: 1280, height: 720 };
    await page.setViewportSize({ width: 720, height: 640 });
    await bans.screenshot({ path: testInfo.outputPath("server-bans-720.png") });
    await page.setViewportSize({ width: 360, height: 640 });
    await bans.screenshot({ path: testInfo.outputPath("server-bans-360.png") });
    await page.setViewportSize(desktopViewport);
    await bans.getByRole("button", { name: "Unban Bob Moderation" }).click();
    const unban = page.getByRole("dialog", { name: "Unban Bob Moderation" });
    await unban.getByLabel(/Reason/u).fill("Appeal accepted");
    await unban.getByRole("button", { name: "Unban member" }).click();
    await expect(unban).toHaveCount(0);
    await expect(bans.getByText("No active bans found.")).toBeVisible();
    await page.keyboard.press("Escape");

    await api(request, "post", `invites/${invite.code}/join`, bob, undefined, 200);
    await bobPage.reload();
    await expect(bobPage.getByRole("link", { name: "Moderation Lab", exact: true })).toBeVisible();
    for (const path of ["bans", "audit-logs"]) {
      const denied = await request.get(`${apiBase}servers/${server.id}/${path}`, {
        headers: { Authorization: `Bearer ${bob}` },
      });
      expect(denied.status()).toBe(403);
    }

    await page.getByRole("button", { name: "Server audit log" }).click();
    const audit = page.getByRole("dialog", { name: "Server audit log" });
    for (const [action, reason] of [
      ["member.unbanned", "Appeal accepted"],
      ["member.banned", "Raid"],
      ["member.kicked", "Warning"],
      ["member.timed_out", "Cool down"],
      ["member.timeout_removed", "Review complete"],
      ["message.moderator_deleted", "Spam"],
    ] as const) {
      await audit.getByLabel("Action").selectOption(action);
      await expect(audit.getByText(reason, { exact: true })).toBeVisible();
      if (action === "member.unbanned") {
        await page.setViewportSize({ width: 720, height: 640 });
        await audit.screenshot({ path: testInfo.outputPath("server-audit-720.png") });
        await page.setViewportSize({ width: 360, height: 640 });
        await audit.screenshot({ path: testInfo.outputPath("server-audit-360.png") });
        await page.setViewportSize(desktopViewport);
      }
    }
  } finally {
    await bobContext.close();
  }
});

test("slowmode updates reach live members, preserve drafts, and protect audit reasons", async ({
  browser,
  page,
  request,
}, testInfo) => {
  test.setTimeout(120_000);
  const suffix = Date.now().toString().slice(-9);
  const ownerName = `slow_o_${suffix}`;
  const memberName = `slow_m_${suffix}`;
  const owner = await register(request, ownerName, "Slowmode Owner");
  const member = await register(request, memberName, "Slowmode Member");
  const server = await api<{ id: string }>(
    request,
    "post",
    "servers",
    owner,
    { name: "Slowmode Lab" },
    201,
  );
  const channel = await api<{ id: string }>(
    request,
    "post",
    `servers/${server.id}/channels`,
    owner,
    { type: "text", name: "general" },
    201,
  );
  const invite = await api<{ code: string }>(
    request,
    "post",
    `servers/${server.id}/invites`,
    owner,
    {},
    201,
  );
  await api(request, "post", `invites/${invite.code}/join`, member, undefined, 200);
  await signIn(page, ownerName);
  await openChannel(page, "Slowmode Lab");

  const memberContext = await browser.newContext();
  try {
    const memberPage = await memberContext.newPage();
    const frames: string[] = [];
    memberPage.on("websocket", (socket) => {
      socket.on("framereceived", (event) => frames.push(String(event.payload)));
    });
    await signIn(memberPage, memberName);
    await openChannel(memberPage, "Slowmode Lab");

    await page.getByRole("button", { name: "Channel slowmode" }).click();
    let settings = page.getByRole("dialog", { name: "Channel slowmode" });
    await settings.getByLabel("Text channel").selectOption(channel.id);
    await settings.getByLabel("Wait between messages").fill("30");
    await settings.getByLabel("Reason (optional)").fill("Message burst review");
    await settings.getByRole("button", { name: "Save slowmode" }).click();
    await expect(settings.getByText("Slowmode updated.")).toBeVisible();
    const desktopViewport = page.viewportSize() ?? { width: 1280, height: 720 };
    await page.setViewportSize({ width: 720, height: 640 });
    await settings.screenshot({ path: testInfo.outputPath("channel-slowmode-720.png") });
    await page.setViewportSize({ width: 360, height: 640 });
    await settings.screenshot({ path: testInfo.outputPath("channel-slowmode-360.png") });
    await page.setViewportSize(desktopViewport);
    await page.keyboard.press("Escape");
    await expect
      .poll(() => frames.some((frame) => frame.includes("channel.updated") && frame.includes("30")))
      .toBe(true);

    const memberComposer = memberPage.getByRole("textbox", { name: "Message #general" });
    await memberComposer.fill("First message");
    await memberComposer.press("Enter");
    await expect(memberComposer).toHaveValue("");
    await memberComposer.fill("Keep the second draft");
    await memberComposer.press("Enter");
    await expect(memberComposer).toHaveValue("Keep the second draft");
    await expect(memberPage.getByRole("status", { name: "Slowmode" })).toContainText(
      /wait \d+ seconds/u,
    );
    await expect(memberPage.getByRole("button", { name: "Send message" })).toBeDisabled();
    await expect(
      memberPage.getByLabel("Message history").getByText("Keep the second draft"),
    ).toHaveCount(0);

    const ownerComposer = page.getByRole("textbox", { name: "Message #general" });
    for (const content of ["Owner first", "Owner second"]) {
      await ownerComposer.fill(content);
      await ownerComposer.press("Enter");
      await expect(ownerComposer).toHaveValue("");
    }
    await expect(page.getByRole("status", { name: "Slowmode" })).toHaveCount(0);

    await page.getByRole("button", { name: "Channel slowmode" }).click();
    settings = page.getByRole("dialog", { name: "Channel slowmode" });
    await expect(settings.getByLabel("Wait between messages")).toHaveValue("30");
    await settings.getByLabel("Wait between messages").fill("0");
    await settings.getByLabel("Reason (optional)").fill("All clear");
    await settings.getByRole("button", { name: "Save slowmode" }).click();
    await expect(settings.getByText("Slowmode updated.")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(memberPage.getByRole("status", { name: "Slowmode" })).toHaveCount(0);
    await expect(memberPage.getByRole("button", { name: "Send message" })).toBeEnabled();
    await memberPage.getByRole("button", { name: "Send message" }).click();
    await expect(memberComposer).toHaveValue("");
    await expect(
      memberPage.getByLabel("Message history").getByText("Keep the second draft"),
    ).toBeVisible();

    await page.getByRole("button", { name: "Server audit log" }).click();
    const audit = page.getByRole("dialog", { name: "Server audit log" });
    await audit.getByLabel("Action").selectOption("channel.updated");
    await expect(audit.getByText("All clear")).toBeVisible();
    await expect(audit.getByText("Message burst review")).toBeVisible();
    const forbidden = await request.get(`${apiBase}servers/${server.id}/audit-logs`, {
      headers: { Authorization: `Bearer ${member}` },
    });
    expect(forbidden.status()).toBe(403);
  } finally {
    await memberContext.close();
  }
});
