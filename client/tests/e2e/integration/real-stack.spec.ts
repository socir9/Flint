test("two real accounts restore unread mentions and persistent notification settings", async ({
  browser,
  page,
  request,
}, testInfo) => {
  const suffix = Date.now().toString().slice(-9);
  const bobUsername = `notify_b_${suffix}`;
  const aliceUsername = `notify_a_${suffix}`;
  const bob = await registerApi(request, bobUsername, "Bob Notifications");
  await registerAlice(page, aliceUsername);
  const search = await request.get(`${apiBase}users/search?q=${aliceUsername}`, {
    headers: { Authorization: `Bearer ${bob.access_token}` },
  });
  expect(search.ok()).toBe(true);
  const aliceId = ((await search.json()) as { items: { id: string }[] }).items[0]!.id;
  const friendRequest = await request.post(`${apiBase}friends/requests`, {
    headers: { Authorization: `Bearer ${bob.access_token}` },
    data: { recipient_id: aliceId },
  });
  expect(friendRequest.status()).toBe(201);
  await page.getByRole("link", { name: "Requests", exact: true }).click();
  await page.getByRole("button", { name: "Accept Bob Notifications's request" }).click();
  await page.getByRole("link", { name: "All", exact: true }).click();
  await page.getByRole("button", { name: "Message Bob Notifications" }).click();
  await expect(page.getByRole("textbox", { name: "Message Bob Notifications" })).toBeVisible();
  const conversationId = new URL(page.url()).hash.split("/").at(-1)!;
  await page.getByRole("link", { name: "Settings", exact: true }).click();
  await page.getByRole("link", { name: "Notifications", exact: true }).click();
  await page.getByRole("checkbox", { name: "Desktop notifications", exact: true }).check();
  await expect(page.getByRole("checkbox", { name: "Message previews" })).not.toBeChecked();
  await page.getByLabel("Notification source").selectOption(`dm:${conversationId}`);
  await page.getByLabel("Notify for").selectOption("mentions");
  await page.setViewportSize({ width: 800, height: 600 });
  await expect(page.getByLabel("Notify for")).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath("notifications-800x600.png") });
  const bobContext = await browser.newContext();
  try {
    const bobPage = await bobContext.newPage();
    await bobPage.goto("/#/auth");
    await bobPage.getByLabel("Email or username").fill(bobUsername);
    await bobPage.getByLabel("Password", { exact: true }).fill(password);
    await bobPage.locator(".auth-submit").click();
    await bobPage.getByRole("link", { name: /Alice Integration/u }).click();
    const composer = bobPage.getByRole("textbox", { name: "Message Alice Integration" });
    await composer.fill(`Hello @${aliceUsername}`);
    await composer.press("Enter");
    await expect(composer).toHaveValue("");
    await page.getByRole("link", { name: "Home and direct messages", exact: true }).click();
    await expect(page.getByLabel("1 unread messages", { exact: true })).toBeVisible();
    await expect(page.getByLabel("1 unread mentions", { exact: true })).toBeVisible();
    await composer.fill(`Not a mention @${aliceUsername}2`);
    await composer.press("Enter");
    await expect(composer).toHaveValue("");
    await expect(page.getByLabel("2 unread messages", { exact: true })).toBeVisible();
    await expect(page.getByLabel("1 unread mentions", { exact: true })).toBeVisible();
    await page.context().setOffline(true);
    await composer.fill("A message while Alice reconnects");
    await composer.press("Enter");
    await expect(composer).toHaveValue("");
    await page.context().setOffline(false);
    await expect(page.getByLabel("3 unread messages", { exact: true })).toBeVisible();
    await expect(page.getByLabel("1 unread mentions", { exact: true })).toBeVisible();
    await page.reload();
    await expect(page.getByLabel("3 unread messages", { exact: true })).toBeVisible();
    await expect(page.getByLabel("1 unread mentions", { exact: true })).toBeVisible();
    await page.getByRole("link", { name: "Settings", exact: true }).click();
    await page.getByRole("link", { name: "Notifications", exact: true }).click();
    await expect(
      page.getByRole("checkbox", { name: "Desktop notifications", exact: true }),
    ).toBeChecked();
    await page.getByLabel("Notification source").selectOption(`dm:${conversationId}`);
    await expect(page.getByLabel("Notify for")).toHaveValue("mentions");
    await page.getByLabel("Notify for").selectOption("none");
    await page.reload();
    await page.getByLabel("Notification source").selectOption(`dm:${conversationId}`);
    await expect(page.getByLabel("Notify for")).toHaveValue("none");
    await page.getByRole("link", { name: "Home and direct messages", exact: true }).click();
    await page.getByRole("link", { name: /Bob Notifications/u }).click();
    await page.bringToFront();
    await expect(page.getByRole("textbox", { name: "Message Bob Notifications" })).toBeVisible();
    await expect(page.getByLabel("3 unread messages", { exact: true })).toHaveCount(0);
    await expect(page.getByLabel("1 unread mentions", { exact: true })).toHaveCount(0);
    await expect(
      page.getByLabel("Message history").getByText(`Hello @${aliceUsername}`, { exact: true }),
    ).toBeVisible();
  } finally {
    await page.context().setOffline(false);
    await bobContext.close();
  }
});
import { expect, test, type APIRequestContext, type Page } from "@playwright/test";

const apiBase = process.env.ORBITCHAT_INTEGRATION_API ?? "http://127.0.0.1:18000/api/v1/";
const password = "correct horse battery staple";

async function registerApi(request: APIRequestContext, username: string, displayName: string) {
  const response = await request.post(`${apiBase}auth/register`, {
    data: { username, display_name: displayName, password, device_name: "Integration runner" },
  });
  expect(response.status(), await response.text()).toBe(201);
  return (await response.json()) as { access_token: string };
}

async function registerAlice(page: Page, username: string) {
  await page.goto("/#/auth");
  await page.getByRole("button", { name: "Create account" }).click();
  await page.getByLabel("Display name").fill("Alice Integration");
  await page.getByLabel("Username").fill(username);
  await expect(page.getByLabel("Email", { exact: true })).toHaveCount(0);
  await page.locator('input[name="password"]').fill(password);
  await page.locator(".auth-submit").click();
  await expect(page.getByRole("heading", { name: /All friends/u })).toBeVisible();
}

test("real renderer completes HTTP, WebSocket, messaging, reconnect, upload, and logout", async ({
  context,
  page,
  request,
}) => {
  const sentFrames: string[] = [];
  const receivedFrames: string[] = [];
  page.on("websocket", (socket) => {
    socket.on("framesent", (event) => sentFrames.push(String(event.payload)));
    socket.on("framereceived", (event) => receivedFrames.push(String(event.payload)));
  });

  const suffix = Date.now().toString().slice(-8);
  const bobUsername = `bob_${suffix}`;
  const aliceUsername = `alice_${suffix}`;
  const bob = await registerApi(request, bobUsername, "Bob Integration");
  await registerAlice(page, aliceUsername);
  await expect
    .poll(() => receivedFrames.some((frame) => frame.includes("connection.ready")))
    .toBe(true);

  const aliceSearch = await request.get(
    `${apiBase}users/search?q=${encodeURIComponent(aliceUsername)}`,
    { headers: { Authorization: `Bearer ${bob.access_token}` } },
  );
  expect(aliceSearch.ok(), await aliceSearch.text()).toBeTruthy();
  const aliceResults = (await aliceSearch.json()) as { items: Array<{ id: string }> };
  const aliceId = aliceResults.items[0]!.id;
  const sentRequest = await request.post(`${apiBase}friends/requests`, {
    headers: { Authorization: `Bearer ${bob.access_token}` },
    data: { recipient_id: aliceId },
  });
  expect(sentRequest.status(), await sentRequest.text()).toBe(201);
  await expect
    .poll(() => receivedFrames.some((frame) => frame.includes("friend.requested")))
    .toBe(true);

  await page.getByRole("link", { name: "Requests" }).click();
  await expect(page.getByText("Bob Integration")).toBeVisible();
  await page.getByRole("button", { name: "Accept Bob Integration's request" }).click();
  await page.getByRole("link", { name: "All", exact: true }).click();
  await expect(page.getByRole("heading", { name: /All friends/u })).toBeVisible();
  await expect(page.getByText("Bob Integration")).toBeVisible();
  await page.getByRole("button", { name: "Message Bob Integration" }).click();
  const composer = page.getByRole("textbox", { name: "Message Bob Integration" });
  await composer.fill("A real integrated hello");
  await expect.poll(() => sentFrames.some((frame) => frame.includes("typing.start"))).toBe(true);
  await composer.press("Enter");
  await expect(
    page.getByLabel("Message history").getByText("A real integrated hello"),
  ).toBeVisible();
  // The composer keeps the draft until the server confirms the send (#41).
  await expect(composer).toHaveValue("");
  await expect
    .poll(() => receivedFrames.some((frame) => frame.includes("message.created")))
    .toBe(true);

  const conversationList = await request.get(`${apiBase}direct-conversations`, {
    headers: { Authorization: `Bearer ${bob.access_token}` },
  });
  const conversations = (await conversationList.json()) as { items: Array<{ id: string }> };
  const conversationId = conversations.items[0]!.id;
  const history = await request.get(`${apiBase}direct-conversations/${conversationId}/messages`, {
    headers: { Authorization: `Bearer ${bob.access_token}` },
  });
  expect(await history.text()).toContain("A real integrated hello");

  const transfer = await page.evaluateHandle(() => {
    const bytes = Uint8Array.from(
      atob(
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
      ),
      (value) => value.charCodeAt(0),
    );
    const data = new DataTransfer();
    data.items.add(new File([bytes], "orbit.png", { type: "image/png" }));
    return data;
  });
  await page.locator(".composer-area").dispatchEvent("drop", { dataTransfer: transfer });
  await expect(page.getByText("orbit.png")).toBeVisible();
  await expect(page.getByText(/Ready/u)).toBeVisible();
  await composer.fill("Real storage upload");
  await composer.press("Enter");
  await expect(page.getByLabel("Message history").getByText("Real storage upload")).toBeVisible();
  await expect(composer).toHaveValue("");

  await expect
    .poll(async () => {
      const uploadedHistory = await request.get(
        `${apiBase}direct-conversations/${conversationId}/messages`,
        { headers: { Authorization: `Bearer ${bob.access_token}` } },
      );
      return await uploadedHistory.text();
    })
    .toContain("orbit.png");

  // A persisted invitation reaches the real renderer through the existing outbox/WebSocket.
  for (const action of ["decline", "end"] as const) {
    const callId = crypto.randomUUID();
    const started = await request.post(`${apiBase}media/direct-calls/${conversationId}`, {
      headers: { Authorization: `Bearer ${bob.access_token}` },
      data: { action: "start", call_id: callId },
    });
    expect(started.status(), await started.text()).toBe(200);
    await expect(page.getByRole("dialog", { name: "Bob Integration is calling" })).toBeVisible();
    if (action === "decline")
      await page.getByRole("button", { name: "Decline", exact: true }).click();
    else {
      const ended = await request.post(`${apiBase}media/direct-calls/${conversationId}`, {
        headers: { Authorization: `Bearer ${bob.access_token}` },
        data: { action: "end", call_id: callId },
      });
      expect(ended.status(), await ended.text()).toBe(200);
    }
    await expect(
      page.getByRole("dialog", { name: "Bob Integration is calling" }),
    ).not.toBeVisible();
    await expect
      .poll(async () => {
        const response = await request.get(`${apiBase}media/direct-calls`, {
          headers: { Authorization: `Bearer ${bob.access_token}` },
        });
        const body = (await response.json()) as { items: Array<{ state: string }> };
        return body.items[0]?.state;
      })
      .toBe(action === "decline" ? "declined" : "ended");
  }

  // A real new server has no default channel; management must still be reachable.
  await page.getByRole("button", { name: "Add a community" }).click();
  await page.getByRole("button", { name: /Create a community/u }).click();
  await page.getByLabel("Community name").fill(`Integration ${suffix}`);
  await page.getByRole("button", { name: "Create community", exact: true }).click();
  await expect(
    page.getByText("Create your first channel using Create channel in the sidebar."),
  ).toBeVisible();
  for (const type of ["text", "voice"]) {
    await page.getByRole("button", { name: "Create channel", exact: true }).click();
    await page.getByLabel("Channel name").fill(`${type}-integration`);
    await page.getByLabel("Channel type").selectOption(type);
    await page.getByRole("button", { name: "Create", exact: true }).click();
    await expect(page.getByText("Channel created.")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(
      page.getByRole("link", { name: `${type}-integration`, exact: true }),
    ).toBeVisible();
  }
  await page.getByRole("button", { name: "Invitations", exact: true }).click();
  await page.getByLabel("Invitation expiry").selectOption("3600");
  await page.getByRole("button", { name: "Create invitation", exact: true }).click();
  const inviteCode = await page.getByLabel("Invitation code").inputValue();
  const joined = await request.post(`${apiBase}invites/${inviteCode}/join`, {
    headers: { Authorization: `Bearer ${bob.access_token}` },
  });
  expect(joined.status(), await joined.text()).toBe(200);
  await page.getByRole("button", { name: "Revoke invitation", exact: true }).click();
  await expect(page.getByText("Invitation revoked.")).toBeVisible();
  await page.keyboard.press("Escape");

  const readyFramesBeforeOffline = receivedFrames.filter((frame) =>
    frame.includes("connection.ready"),
  ).length;
  await context.setOffline(true);
  try {
    const removed = await request.delete(`${apiBase}friends/${aliceId}`, {
      headers: { Authorization: `Bearer ${bob.access_token}` },
    });
    expect(removed.status(), await removed.text()).toBe(204);
  } finally {
    await context.setOffline(false);
  }
  await expect
    .poll(() => receivedFrames.filter((frame) => frame.includes("connection.ready")).length)
    .toBeGreaterThan(readyFramesBeforeOffline);
  await page.getByRole("link", { name: "Home and direct messages", exact: true }).click();
  await page.getByRole("link", { name: "All", exact: true }).click();
  await expect(page.getByRole("heading", { name: /All friends/u })).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Remove Bob Integration from friends" }),
  ).not.toBeVisible();

  await page.getByRole("button", { name: "Alice Integration Online" }).click();
  await page.getByRole("button", { name: "Sign out", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Sign in to your space" })).toBeVisible();
});
