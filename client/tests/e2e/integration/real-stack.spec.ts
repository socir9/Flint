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
import { ROLE_PERMISSION_REGISTRY } from "../../../src/renderer/features/servers/role-permissions";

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

async function loginPage(page: Page, username: string) {
  await page.goto("/#/auth");
  await page.getByLabel("Email or username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(password);
  await page.locator(".auth-submit").click();
  await expect(page.getByRole("heading", { name: /All friends/u })).toBeVisible();
}

function permissionBit(key: string): number {
  const permission = ROLE_PERMISSION_REGISTRY.find((candidate) => candidate.key === key);
  if (!permission) throw new Error(`Unknown permission ${key}`);
  return permission.bit;
}

async function categoryNames(page: Page, serverName: string): Promise<string[]> {
  return page
    .getByRole("navigation", { name: `${serverName} channels` })
    .locator(".channel-nav__group:not(:last-child) .channel-nav__toggle span")
    .allTextContents();
}

async function channelsInCategory(
  page: Page,
  serverName: string,
  categoryName: string,
): Promise<string[]> {
  const navigation = page.getByRole("navigation", { name: `${serverName} channels` });
  const group = navigation
    .locator(".channel-nav__group")
    .filter({ has: page.getByRole("button", { name: `Collapse category ${categoryName}` }) });
  return group
    .locator(".channel-nav__row > a > span:not(.nav-count):not(.mention-count)")
    .allTextContents();
}

async function uncategorizedChannels(page: Page, serverName: string): Promise<string[]> {
  return page
    .getByRole("navigation", { name: `${serverName} channels` })
    .locator(".channel-nav__group")
    .last()
    .locator(".channel-nav__row > a > span:not(.nav-count):not(.mention-count)")
    .allTextContents();
}

test("real reply reveals an older message beyond the initial history page", async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);
  const suffix = Date.now().toString().slice(-8);
  const aliceUsername = `deep_a_${suffix}`;
  const bobUsername = `deep_b_${suffix}`;
  const alice = await registerApi(request, aliceUsername, `Alice Deep ${suffix}`);
  const bob = await registerApi(request, bobUsername, `Bob Deep ${suffix}`);
  const bobHeaders = { Authorization: `Bearer ${bob.access_token}` };
  const aliceHeaders = { Authorization: `Bearer ${alice.access_token}` };

  const createdServer = await request.post(`${apiBase}servers`, {
    headers: bobHeaders,
    data: { name: `Deep History ${suffix}` },
  });
  expect(createdServer.status(), await createdServer.text()).toBe(201);
  const serverId = ((await createdServer.json()) as { id: string }).id;
  const createdChannel = await request.post(`${apiBase}servers/${serverId}/channels`, {
    headers: bobHeaders,
    data: { type: "text", name: "deep-history" },
  });
  expect(createdChannel.status(), await createdChannel.text()).toBe(201);
  const channelId = ((await createdChannel.json()) as { id: string }).id;

  let targetId = "";
  let firstFollowingId = "";
  let newestId = "";
  const targetContent = `Deep history target ${suffix}`;
  for (let index = 0; index < 56; index += 1) {
    const nonce = `deep-${suffix}-${index}`;
    const content = index === 0 ? targetContent : `Deep history filler ${index} ${suffix}`;
    const created = await request.post(`${apiBase}channels/${channelId}/messages`, {
      headers: { ...bobHeaders, "Idempotency-Key": nonce },
      data: {
        content,
        client_nonce: nonce,
        reply_to_id: null,
        attachment_ids: [],
      },
    });
    expect(created.status(), await created.text()).toBe(201);
    const messageId = ((await created.json()) as { id: string }).id;
    if (index === 0) targetId = messageId;
    if (index === 1) firstFollowingId = messageId;
    newestId = messageId;
  }
  const replyNonce = `deep-reply-${suffix}`;
  const createdReply = await request.post(`${apiBase}channels/${channelId}/messages`, {
    headers: { ...bobHeaders, "Idempotency-Key": replyNonce },
    data: {
      content: `Reply to original ${suffix}`,
      client_nonce: replyNonce,
      reply_to_id: targetId,
      attachment_ids: [],
    },
  });
  expect(createdReply.status(), await createdReply.text()).toBe(201);
  newestId = ((await createdReply.json()) as { id: string }).id;

  const invitation = await request.post(`${apiBase}servers/${serverId}/invites`, {
    headers: bobHeaders,
    data: { expires_in_seconds: 3600 },
  });
  expect(invitation.status(), await invitation.text()).toBe(201);
  const inviteCode = ((await invitation.json()) as { code: string }).code;
  const joined = await request.post(`${apiBase}invites/${inviteCode}/join`, {
    headers: aliceHeaders,
  });
  expect(joined.status(), await joined.text()).toBe(200);

  const markedRead = await request.put(`${apiBase}channels/${channelId}/read-state`, {
    headers: aliceHeaders,
    data: { last_read_message_id: newestId },
  });
  expect(markedRead.ok(), await markedRead.text()).toBeTruthy();
  const unreadStateResponse = await request.get(`${apiBase}channels/${channelId}/read-state`, {
    headers: aliceHeaders,
  });
  expect(unreadStateResponse.ok(), await unreadStateResponse.text()).toBeTruthy();
  expect(await unreadStateResponse.json()).toEqual({
    unread_count: 0,
    last_read_message_id: newestId,
  });
  const firstHistoryPage = await request.get(`${apiBase}channels/${channelId}/messages?limit=50`, {
    headers: aliceHeaders,
  });
  expect(firstHistoryPage.ok(), await firstHistoryPage.text()).toBeTruthy();
  const firstPage = (await firstHistoryPage.json()) as {
    items: { id: string }[];
    next_cursor: string | null;
  };
  const firstPageIds = firstPage.items.map((message) => message.id);
  expect(firstPageIds).toHaveLength(50);
  expect(firstPageIds).not.toContain(targetId);
  expect(firstPage.next_cursor).toBeTruthy();

  const historyRequests: string[] = [];
  const olderHistoryRequests: string[] = [];
  const firstClientHistoryResponse = page.waitForResponse((response) =>
    response.url().includes(`/channels/${channelId}/messages?limit=50`),
  );
  page.on("request", (outgoing) => {
    if (outgoing.url().includes(`/channels/${channelId}/messages?limit=50`))
      historyRequests.push(outgoing.url());
    if (outgoing.url().includes(`/channels/${channelId}/messages?limit=50&cursor=`))
      olderHistoryRequests.push(outgoing.url());
  });
  await loginPage(page, aliceUsername);
  await page.goto(`/#/app/server/${serverId}/${channelId}`);
  await expect(page.getByRole("region", { name: "Message history" })).toBeVisible();
  const clientHistoryResponse = await firstClientHistoryResponse;
  expect(clientHistoryResponse.ok(), await clientHistoryResponse.text()).toBeTruthy();
  const clientHistoryIds = (
    (await clientHistoryResponse.json()) as { items: { id: string }[] }
  ).items.map((message) => message.id);
  expect(
    clientHistoryIds,
    "The browser's first REST page must match the newest-page boundary",
  ).not.toContain(targetId);
  expect(
    historyRequests,
    `Initial message-history requests: ${JSON.stringify(historyRequests)}`,
  ).toHaveLength(1);
  await expect(
    page.locator(`[data-message-id="${targetId}"]`),
    `Initial API page must not render the older target; requests: ${JSON.stringify(historyRequests)}`,
  ).toHaveCount(0);
  const replyReference = page.locator(".reply-reference");
  await expect(replyReference).toContainText(targetContent);
  await replyReference.click();

  await expect.poll(() => olderHistoryRequests.length).toBeGreaterThan(0);
  const target = page.locator(`[data-message-id="${targetId}"]`);
  await expect(target).toHaveClass(/message--highlighted/u);
  await expect(target).toBeFocused();
  const firstVisibleMessageIds = await page
    .getByRole("region", { name: "Message history" })
    .locator("article[data-message-id]")
    .evaluateAll((articles) => articles.map((article) => article.getAttribute("data-message-id")));
  const targetPosition = firstVisibleMessageIds.indexOf(targetId);
  expect(targetPosition).toBeGreaterThanOrEqual(0);
  expect(firstVisibleMessageIds[targetPosition + 1]).toBe(firstFollowingId);

  const deleted = await request.delete(`${apiBase}messages/${targetId}`, { headers: bobHeaders });
  expect(deleted.status(), await deleted.text()).toBe(204);
  await page.reload();
  await expect(page.getByRole("region", { name: "Message history" })).toBeVisible();
  await page.getByRole("button", { name: "Jump to latest" }).click();
  const unavailableReply = page.locator(".reply-reference");
  await expect(unavailableReply).toContainText("Original message unavailable");
  await expect(unavailableReply).toBeDisabled();
  await expect(page.getByText(targetContent, { exact: true })).toHaveCount(0);
});

test("real channel pins require moderator permission and reveal for ordinary members", async ({
  browser,
  page,
  request,
}) => {
  test.setTimeout(120_000);
  const suffix = Date.now().toString().slice(-8);
  const moderatorUsername = `pin_mod_${suffix}`;
  const memberUsername = `pin_member_${suffix}`;
  const moderatorDisplayName = `Moderator ${suffix}`;
  const memberDisplayName = `Member ${suffix}`;
  const moderator = await registerApi(request, moderatorUsername, moderatorDisplayName);
  const member = await registerApi(request, memberUsername, memberDisplayName);
  const moderatorHeaders = { Authorization: `Bearer ${moderator.access_token}` };
  const memberHeaders = { Authorization: `Bearer ${member.access_token}` };

  const createdServer = await request.post(`${apiBase}servers`, {
    headers: moderatorHeaders,
    data: { name: `Pinned channel ${suffix}` },
  });
  expect(createdServer.status(), await createdServer.text()).toBe(201);
  const serverId = ((await createdServer.json()) as { id: string }).id;
  const createdChannel = await request.post(`${apiBase}servers/${serverId}/channels`, {
    headers: moderatorHeaders,
    data: { type: "text", name: "pinned-messages" },
  });
  expect(createdChannel.status(), await createdChannel.text()).toBe(201);
  const channelId = ((await createdChannel.json()) as { id: string }).id;
  const invitation = await request.post(`${apiBase}servers/${serverId}/invites`, {
    headers: moderatorHeaders,
    data: { expires_in_seconds: 3600 },
  });
  expect(invitation.status(), await invitation.text()).toBe(201);
  const inviteCode = ((await invitation.json()) as { code: string }).code;
  const joined = await request.post(`${apiBase}invites/${inviteCode}/join`, {
    headers: memberHeaders,
  });
  expect(joined.status(), await joined.text()).toBe(200);

  const pinContent = `Member channel message ${suffix}`;
  const nonce = `channel-pin-${suffix}`;
  const createdMessage = await request.post(`${apiBase}channels/${channelId}/messages`, {
    headers: { ...memberHeaders, "Idempotency-Key": nonce },
    data: {
      content: pinContent,
      client_nonce: nonce,
      reply_to_id: null,
      attachment_ids: [],
    },
  });
  expect(createdMessage.status(), await createdMessage.text()).toBe(201);
  const messageId = ((await createdMessage.json()) as { id: string }).id;
  const deniedPin = await request.put(`${apiBase}messages/${messageId}/pin`, {
    headers: memberHeaders,
  });
  expect(deniedPin.status(), await deniedPin.text()).toBe(403);

  const moderatorFrames: string[] = [];
  page.on("websocket", (socket) => {
    socket.on("framesent", (frame) => moderatorFrames.push(String(frame.payload)));
    socket.on("framereceived", (frame) => moderatorFrames.push(String(frame.payload)));
  });
  const memberContext = await browser.newContext({ baseURL: "http://127.0.0.1:5174" });
  try {
    const memberPage = await memberContext.newPage();
    const memberFrames: string[] = [];
    memberPage.on("websocket", (socket) => {
      socket.on("framesent", (frame) => memberFrames.push(String(frame.payload)));
      socket.on("framereceived", (frame) => memberFrames.push(String(frame.payload)));
    });
    await loginPage(page, moderatorUsername);
    await loginPage(memberPage, memberUsername);
    await page.goto(`/#/app/server/${serverId}/${channelId}`);
    await memberPage.goto(`/#/app/server/${serverId}/${channelId}`);
    const historyName = "Message history";
    await expect(page.getByRole("region", { name: historyName })).toContainText(pinContent);
    await expect(memberPage.getByRole("region", { name: historyName })).toContainText(pinContent);
    await expect
      .poll(() => moderatorFrames.some((frame) => frame.includes("connection.ready")))
      .toBe(true);
    await expect
      .poll(() => memberFrames.some((frame) => frame.includes("connection.ready")))
      .toBe(true);

    await memberPage.getByRole("button", { name: "Show pinned messages" }).click();
    const memberPanel = memberPage.getByRole("region", { name: "Pinned messages" });
    await expect(memberPanel.getByText("No pinned messages.")).toBeVisible();
    const moderatorPinEventsBefore = moderatorFrames.filter((frame) =>
      frame.includes("message.pin_updated"),
    ).length;
    const memberPinEventsBefore = memberFrames.filter((frame) =>
      frame.includes("message.pin_updated"),
    ).length;
    const moderatorMessage = page.locator(`article[data-message-id="${messageId}"]`);
    await moderatorMessage.getByRole("button", { name: /Actions for message from/u }).click();
    await page.getByRole("menuitem", { name: "Pin message" }).click();
    await expect
      .poll(() => memberFrames.filter((frame) => frame.includes("message.pin_updated")).length)
      .toBeGreaterThan(memberPinEventsBefore);
    await expect
      .poll(() => moderatorFrames.filter((frame) => frame.includes("message.pin_updated")).length)
      .toBeGreaterThan(moderatorPinEventsBefore);
    await expect(
      memberPanel.getByRole("button", { name: `Open pinned message from ${memberDisplayName}` }),
    ).toContainText(pinContent);

    await memberPanel
      .getByRole("button", { name: `Open pinned message from ${memberDisplayName}` })
      .click();
    await expect(memberPage.getByRole("region", { name: "Pinned messages" })).toHaveCount(0);
    const memberTarget = memberPage.locator(`article[data-message-id="${messageId}"]`);
    await expect(memberTarget).toHaveClass(/message--highlighted/u);
    await expect(memberTarget).toBeFocused();

    await memberPage.getByRole("button", { name: "Show pinned messages" }).click();
    await expect(memberPanel.getByText(pinContent)).toBeVisible();
    const memberUnpinEventsBefore = memberFrames.filter((frame) =>
      frame.includes("message.pin_updated"),
    ).length;
    const moderatorUnpinEventsBefore = moderatorFrames.filter((frame) =>
      frame.includes("message.pin_updated"),
    ).length;
    await moderatorMessage.getByRole("button", { name: /Actions for message from/u }).click();
    await page.getByRole("menuitem", { name: "Unpin message" }).click();
    await expect
      .poll(() => memberFrames.filter((frame) => frame.includes("message.pin_updated")).length)
      .toBeGreaterThan(memberUnpinEventsBefore);
    await expect
      .poll(() => moderatorFrames.filter((frame) => frame.includes("message.pin_updated")).length)
      .toBeGreaterThan(moderatorUnpinEventsBefore);
    await expect(memberPanel.getByText("No pinned messages.")).toBeVisible();
  } finally {
    await memberContext.close();
  }
});

test("real pin events reach both DM participants and drafts remain account-local", async ({
  browser,
  page,
  request,
}) => {
  const suffix = Date.now().toString().slice(-8);
  const aliceUsername = `pin_a_${suffix}`;
  const bobUsername = `pin_b_${suffix}`;
  const aliceDisplayName = `Alice Pins ${suffix}`;
  const bobDisplayName = `Bob Pins ${suffix}`;
  const alice = await registerApi(request, aliceUsername, aliceDisplayName);
  const bob = await registerApi(request, bobUsername, bobDisplayName);
  const aliceHeaders = { Authorization: `Bearer ${alice.access_token}` };
  const bobHeaders = { Authorization: `Bearer ${bob.access_token}` };
  const userSearch = await request.get(
    `${apiBase}users/search?q=${encodeURIComponent(aliceUsername)}`,
    { headers: bobHeaders },
  );
  expect(userSearch.ok(), await userSearch.text()).toBeTruthy();
  const aliceId = ((await userSearch.json()) as { items: { id: string }[] }).items[0]!.id;
  const friendRequest = await request.post(`${apiBase}friends/requests`, {
    headers: bobHeaders,
    data: { recipient_id: aliceId },
  });
  expect(friendRequest.status(), await friendRequest.text()).toBe(201);
  const incoming = await request.get(`${apiBase}friends/requests`, { headers: aliceHeaders });
  expect(incoming.ok(), await incoming.text()).toBeTruthy();
  const friendRequestId = ((await incoming.json()) as { items: { id: string }[] }).items[0]!.id;
  const accepted = await request.post(`${apiBase}friends/requests/${friendRequestId}/accept`, {
    headers: aliceHeaders,
  });
  expect(accepted.ok(), await accepted.text()).toBeTruthy();
  const createdConversation = await request.post(`${apiBase}direct-conversations`, {
    headers: bobHeaders,
    data: { participant_id: aliceId },
  });
  expect(createdConversation.status(), await createdConversation.text()).toBe(201);
  const conversationId = ((await createdConversation.json()) as { id: string }).id;
  const pinContent = `Cross-client pin ${suffix}`;
  const nonce = `pin-${suffix}`;
  const createdMessage = await request.post(
    `${apiBase}direct-conversations/${conversationId}/messages`,
    {
      headers: { ...bobHeaders, "Idempotency-Key": nonce },
      data: {
        content: pinContent,
        client_nonce: nonce,
        reply_to_id: null,
        attachment_ids: [],
      },
    },
  );
  expect(createdMessage.status(), await createdMessage.text()).toBe(201);
  const messageId = ((await createdMessage.json()) as { id: string }).id;
  const markedRead = await request.put(
    `${apiBase}direct-conversations/${conversationId}/read-state`,
    { headers: aliceHeaders, data: { last_read_message_id: messageId } },
  );
  expect(markedRead.ok(), await markedRead.text()).toBeTruthy();

  const aliceFrames: string[] = [];
  const aliceRequestBodies: string[] = [];
  const aliceConsoleMessages: string[] = [];
  page.on("websocket", (socket) => {
    socket.on("framesent", (frame) => aliceFrames.push(String(frame.payload)));
    socket.on("framereceived", (frame) => aliceFrames.push(String(frame.payload)));
  });
  page.on("request", (outgoing) => {
    if (outgoing.postData()) aliceRequestBodies.push(outgoing.postData()!);
  });
  page.on("console", (message) => aliceConsoleMessages.push(message.text()));

  const bobContext = await browser.newContext({ baseURL: "http://127.0.0.1:5174" });
  try {
    const bobPage = await bobContext.newPage();
    const bobFrames: string[] = [];
    bobPage.on("websocket", (socket) => {
      socket.on("framesent", (frame) => bobFrames.push(String(frame.payload)));
      socket.on("framereceived", (frame) => bobFrames.push(String(frame.payload)));
    });
    await loginPage(page, aliceUsername);
    await loginPage(bobPage, bobUsername);
    await page.goto(`/#/app/dm/${conversationId}`);
    await bobPage.goto(`/#/app/dm/${conversationId}`);
    await expect(page.getByRole("region", { name: "Message history" })).toContainText(pinContent);
    await expect(bobPage.getByRole("region", { name: "Message history" })).toContainText(
      pinContent,
    );
    await expect
      .poll(() => aliceFrames.some((frame) => frame.includes("connection.ready")))
      .toBe(true);
    await expect
      .poll(() => bobFrames.some((frame) => frame.includes("connection.ready")))
      .toBe(true);

    await bobPage.getByRole("button", { name: "Show pinned messages" }).click();
    const bobPanel = bobPage.getByRole("region", { name: "Pinned messages" });
    await expect(bobPanel.getByText("No pinned messages.")).toBeVisible();
    const pinEventsBefore = bobFrames.filter((frame) =>
      frame.includes("message.pin_updated"),
    ).length;
    const aliceMessage = page.locator(`article[data-message-id="${messageId}"]`);
    await aliceMessage.getByRole("button", { name: /Actions for message from/u }).click();
    await page.getByRole("menuitem", { name: "Pin message" }).click();
    await expect
      .poll(() => bobFrames.filter((frame) => frame.includes("message.pin_updated")).length)
      .toBeGreaterThan(pinEventsBefore);
    await expect
      .poll(() => aliceFrames.some((frame) => frame.includes("message.pin_updated")))
      .toBe(true);
    await expect(
      bobPanel.getByRole("button", { name: `Open pinned message from ${bobDisplayName}` }),
    ).toContainText(pinContent);

    const unpinEventsBefore = bobFrames.filter((frame) =>
      frame.includes("message.pin_updated"),
    ).length;
    await aliceMessage.getByRole("button", { name: /Actions for message from/u }).click();
    await page.getByRole("menuitem", { name: "Unpin message" }).click();
    await expect
      .poll(() => bobFrames.filter((frame) => frame.includes("message.pin_updated")).length)
      .toBeGreaterThan(unpinEventsBefore);
    await expect(bobPanel.getByText("No pinned messages.")).toBeVisible();

    const outsider = await registerApi(request, `pin_x_${suffix}`, `Outsider ${suffix}`);
    const deniedPin = await request.put(`${apiBase}messages/${messageId}/pin`, {
      headers: { Authorization: `Bearer ${outsider.access_token}` },
    });
    expect(deniedPin.status(), await deniedPin.text()).toBe(404);

    const privateDraft = `ORBIT_PRIVATE_DRAFT_NOT_SENT_${suffix}`;
    const aliceComposer = page.getByRole("textbox", { name: `Message ${bobDisplayName}` });
    await aliceComposer.fill(privateDraft);
    await expect(aliceComposer).toHaveValue(privateDraft);
    await page.reload();
    await expect(page.getByRole("textbox", { name: `Message ${bobDisplayName}` })).toHaveValue(
      privateDraft,
    );

    await page.getByRole("button", { name: `${aliceDisplayName} Online` }).click();
    await page.getByRole("button", { name: "Sign out", exact: true }).click();
    await expect(page.getByRole("heading", { name: "Sign in to your space" })).toBeVisible();
    await loginPage(page, bobUsername);
    await page.goto(`/#/app/dm/${conversationId}`);
    const bobComposerOnAliceContext = page.getByRole("textbox", {
      name: `Message ${aliceDisplayName}`,
    });
    await expect(bobComposerOnAliceContext).toBeVisible();
    await expect(bobComposerOnAliceContext).toHaveValue("");

    await page.getByRole("button", { name: `${bobDisplayName} Online` }).click();
    await page.getByRole("button", { name: "Sign out", exact: true }).click();
    await expect(page.getByRole("heading", { name: "Sign in to your space" })).toBeVisible();
    await loginPage(page, aliceUsername);
    await page.goto(`/#/app/dm/${conversationId}`);
    await expect(page.getByRole("textbox", { name: `Message ${bobDisplayName}` })).toHaveValue(
      privateDraft,
    );
    expect(
      [...aliceRequestBodies, ...aliceFrames, ...aliceConsoleMessages].some((entry) =>
        entry.includes(privateDraft),
      ),
    ).toBe(false);
  } finally {
    await bobContext.close();
  }
});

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

  const attachmentSearchRequests: string[] = [];
  page.on("request", (outgoing) => {
    if (outgoing.url().includes("/messages/search?")) attachmentSearchRequests.push(outgoing.url());
  });
  await page.getByRole("button", { name: "Search messages" }).click();
  const searchPanel = page.getByRole("region", { name: "Message search" });
  await searchPanel.getByRole("combobox", { name: "In" }).selectOption("all");
  await searchPanel.getByRole("checkbox", { name: "Only messages with attachments" }).check();
  await searchPanel.getByRole("button", { name: "Search", exact: true }).click();
  const attachmentResult = searchPanel.getByRole("button", { name: /orbit\.png/u });
  await expect(attachmentResult).toContainText("orbit.png · image");
  await expect
    .poll(() => attachmentSearchRequests)
    .toContainEqual(expect.stringMatching(/messages\/search\?limit=25&has_attachments=true$/u));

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

test("two real clients synchronize channel categories, order, and role permission authority", async ({
  browser,
  page,
  request,
}) => {
  test.setTimeout(180_000);
  const suffix = Date.now().toString().slice(-8);
  const ownerUsername = `org_owner_${suffix}`;
  const memberUsername = `org_member_${suffix}`;
  const owner = await registerApi(request, ownerUsername, `Owner ${suffix}`);
  const member = await registerApi(request, memberUsername, `Member ${suffix}`);
  const ownerHeaders = { Authorization: `Bearer ${owner.access_token}` };
  const memberHeaders = { Authorization: `Bearer ${member.access_token}` };
  const serverName = `Workspace ${suffix}`;
  const createdServer = await request.post(`${apiBase}servers`, {
    headers: ownerHeaders,
    data: { name: serverName },
  });
  expect(createdServer.status(), await createdServer.text()).toBe(201);
  const serverId = ((await createdServer.json()) as { id: string }).id;
  const [ownerProfileResponse, serverResponse, capabilitiesResponse] = await Promise.all([
    request.get(`${apiBase}users/me`, { headers: ownerHeaders }),
    request.get(`${apiBase}servers/${serverId}`, { headers: ownerHeaders }),
    request.get(`${apiBase}servers/${serverId}/capabilities`, { headers: ownerHeaders }),
  ]);
  const ownerProfile = (await ownerProfileResponse.json()) as { id: string };
  const server = (await serverResponse.json()) as { owner_id: string };
  const ownerCapabilities = (await capabilitiesResponse.json()) as { manage_roles: boolean };
  expect(server.owner_id).toBe(ownerProfile.id);
  expect(ownerCapabilities.manage_roles).toBe(true);
  const editorResponse = await request.post(`${apiBase}servers/${serverId}/roles`, {
    headers: ownerHeaders,
    data: { name: "Editor", permissions: permissionBit("VIEW_CHANNEL") },
  });
  const managerResponse = await request.post(`${apiBase}servers/${serverId}/roles`, {
    headers: ownerHeaders,
    data: {
      name: "Manager",
      permissions:
        permissionBit("VIEW_CHANNEL") |
        permissionBit("SEND_MESSAGES") |
        permissionBit("MANAGE_ROLES"),
    },
  });
  expect(editorResponse.status(), await editorResponse.text()).toBe(201);
  expect(managerResponse.status(), await managerResponse.text()).toBe(201);
  const editorRole = (await editorResponse.json()) as {
    id: string;
    name: string;
    position: number;
    permissions: number;
    managed: boolean;
  };
  const editorRoleId = editorRole.id;
  expect(editorRole).toMatchObject({
    name: "Editor",
    permissions: permissionBit("VIEW_CHANNEL"),
    managed: false,
  });
  const managerRoleId = ((await managerResponse.json()) as { id: string }).id;
  const invite = await request.post(`${apiBase}servers/${serverId}/invites`, {
    headers: ownerHeaders,
    data: { expires_in_seconds: 3600 },
  });
  expect(invite.status(), await invite.text()).toBe(201);
  const inviteCode = ((await invite.json()) as { code: string }).code;
  const joined = await request.post(`${apiBase}invites/${inviteCode}/join`, {
    headers: memberHeaders,
  });
  expect(joined.status(), await joined.text()).toBe(200);
  const memberId = ((await joined.json()) as { member: { id: string } }).member.id;
  const assigned = await request.put(
    `${apiBase}servers/${serverId}/members/${memberId}/roles/${managerRoleId}`,
    { headers: ownerHeaders },
  );
  expect(assigned.status(), await assigned.text()).toBe(204);

  const memberContext = await browser.newContext();
  try {
    const memberPage = await memberContext.newPage();
    await Promise.all([loginPage(page, ownerUsername), loginPage(memberPage, memberUsername)]);
    await Promise.all([
      page.getByRole("link", { name: serverName }).click(),
      memberPage.getByRole("link", { name: serverName }).click(),
    ]);

    await page.getByRole("button", { name: "Manage categories" }).click();
    await page.getByLabel("New category name").fill("Voice");
    await page.getByRole("button", { name: "Create category" }).click();
    await expect(page.getByText("Category created.")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("button", { name: "Collapse category Voice" })).toBeVisible();
    await expect(memberPage.getByRole("button", { name: "Collapse category Voice" })).toBeVisible();

    await page.getByRole("button", { name: "Manage categories" }).click();
    await page.getByLabel("New category name").fill("Text");
    await page.getByRole("button", { name: "Create category" }).click();
    await expect(page.getByText("Category created.")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("button", { name: "Collapse category Text" })).toBeVisible();
    await expect(memberPage.getByRole("button", { name: "Collapse category Text" })).toBeVisible();
    await expect(memberPage.getByRole("link", { name: serverName })).toHaveAttribute(
      "href",
      `#/app/server/${serverId}/`,
    );

    async function createVoiceChannel(name: string, category: string): Promise<void> {
      await page.getByRole("button", { name: "Create channel", exact: true }).click();
      await page.getByLabel("Channel name").fill(name);
      await page.getByLabel("Channel type").selectOption("voice");
      await page.locator('select[name="categoryId"]').selectOption({ label: category });
      await page.getByRole("button", { name: "Create", exact: true }).click();
      await expect(page.getByRole("link", { name, exact: true })).toBeVisible();
      await page.keyboard.press("Escape");
    }

    await createVoiceChannel("voice-a", "Voice");
    await createVoiceChannel("voice-b", "Voice");
    await expect
      .poll(() => channelsInCategory(memberPage, serverName, "Voice"))
      .toEqual(["voice-a", "voice-b"]);

    await page.getByRole("button", { name: "Move voice-a down" }).click();
    await expect
      .poll(() => channelsInCategory(page, serverName, "Voice"))
      .toEqual(["voice-b", "voice-a"]);
    await expect
      .poll(() => channelsInCategory(memberPage, serverName, "Voice"))
      .toEqual(["voice-b", "voice-a"]);

    const channelsResponse = await request.get(`${apiBase}servers/${serverId}/channels`, {
      headers: ownerHeaders,
    });
    const channels = (await channelsResponse.json()) as {
      items: Array<{ id: string; name: string; type: string }>;
    };
    const textCategoryId = channels.items.find(
      (channel) => channel.name === "Text" && channel.type === "category",
    )!.id;
    await page
      .getByRole("combobox", { name: "Move voice-a to category" })
      .selectOption(textCategoryId);
    await expect
      .poll(() => channelsInCategory(memberPage, serverName, "Text"))
      .toEqual(["voice-a"]);

    await page.getByRole("button", { name: "Move category Text up" }).click();
    await expect.poll(() => categoryNames(memberPage, serverName)).toEqual(["Text", "Voice"]);

    await page.getByRole("button", { name: "Manage categories" }).click();
    const textCategoryRow = page
      .locator(".category-management__item")
      .filter({ has: page.getByRole("textbox", { name: "Name for Text" }) });
    await textCategoryRow.getByRole("textbox", { name: "Name for Text" }).fill("Operations");
    await textCategoryRow.getByRole("button", { name: "Save category" }).click();
    await expect(page.getByText("Category renamed.")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(
      memberPage.getByRole("button", { name: "Collapse category Operations" }),
    ).toBeVisible();
    await createVoiceChannel("voice-c", "Operations");
    await expect
      .poll(() => channelsInCategory(memberPage, serverName, "Operations"))
      .toEqual(["voice-a", "voice-c"]);

    await page.getByRole("button", { name: "Manage categories" }).click();
    const operationsRow = page
      .locator(".category-management__item")
      .filter({ has: page.getByRole("textbox", { name: "Name for Operations" }) });
    await operationsRow.getByRole("button", { name: "Delete category" }).click();
    await expect(
      page.getByText("Category deleted. Its channels are now uncategorized."),
    ).toBeVisible();
    await page.keyboard.press("Escape");
    await expect
      .poll(() => uncategorizedChannels(memberPage, serverName))
      .toEqual(["voice-a", "voice-c"]);
    await expect(
      memberPage.getByRole("button", { name: "Collapse category Operations" }),
    ).toHaveCount(0);

    const orderBeforeDeniedMove = await uncategorizedChannels(memberPage, serverName);
    const ownerChannelsResponse = await request.get(`${apiBase}servers/${serverId}/channels`, {
      headers: ownerHeaders,
    });
    const ownerChannels = (await ownerChannelsResponse.json()) as {
      items: Array<{ id: string; name: string; category_id: string | null; position: number }>;
    };
    const deniedChannel = ownerChannels.items.find((channel) => channel.name === "voice-a")!;
    const deniedMove = await request.patch(`${apiBase}channels/${deniedChannel.id}`, {
      headers: memberHeaders,
      data: { category_id: null, position: 0 },
    });
    expect(deniedMove.status()).toBe(403);
    expect(await uncategorizedChannels(memberPage, serverName)).toEqual(orderBeforeDeniedMove);
    const ownerChannelsAfter = (await (
      await request.get(`${apiBase}servers/${serverId}/channels`, { headers: ownerHeaders })
    ).json()) as typeof ownerChannels;
    expect(ownerChannelsAfter.items.find((channel) => channel.id === deniedChannel.id)).toEqual(
      deniedChannel,
    );

    await page.getByRole("button", { name: "Roles & permissions" }).click();
    await memberPage.getByRole("button", { name: "Roles & permissions" }).click();
    const ownerDialog = page.getByRole("dialog", { name: "Roles & permissions" });
    const memberDialog = memberPage.getByRole("dialog", { name: "Roles & permissions" });
    await ownerDialog.getByRole("button", { name: "Editor" }).click();
    await memberDialog.getByRole("button", { name: "Editor" }).click();
    const ownerSend = ownerDialog.getByRole("checkbox", {
      name: /Send messages and attachments/u,
    });
    const memberSend = memberDialog.getByRole("checkbox", {
      name: /Send messages and attachments/u,
    });
    await expect(ownerSend).not.toBeChecked();
    await expect(memberSend).not.toBeChecked();
    await expect(ownerSend).toBeEnabled();
    const ownerCheckboxState = await ownerSend.evaluate((element) => {
      const checkbox = element as HTMLInputElement;
      return {
        disabled: checkbox.disabled,
        ariaDisabled: checkbox.getAttribute("aria-disabled"),
        checked: checkbox.checked,
        roleName: checkbox.closest(".role-editor__permissions")?.querySelector("h4")?.textContent,
      };
    });
    expect(ownerCheckboxState).toEqual({
      disabled: false,
      ariaDisabled: null,
      checked: false,
      roleName: "Editor",
    });
    await ownerSend.check();
    await ownerDialog.getByRole("button", { name: "Save permissions" }).click();
    await expect(ownerDialog.getByText("Saved permissions for Editor.")).toBeVisible();
    await expect(memberSend).toBeChecked();

    await ownerDialog.getByRole("button", { name: "Manager" }).click();
    await ownerDialog.getByRole("checkbox", { name: /Manage roles/u }).uncheck();
    await ownerDialog.getByRole("button", { name: "Save permissions" }).click();
    await expect(ownerDialog.getByText("Saved permissions for Manager.")).toBeVisible();
    await expect(memberDialog.getByRole("alert")).toHaveText(
      "Your permission to manage roles has changed. Role editing is unavailable.",
    );
    await memberDialog.getByRole("button", { name: "Close Roles & permissions" }).click();
    await expect(
      memberPage.getByRole("button", { name: "Roles & permissions", exact: true }),
    ).toHaveCount(0);

    const prohibited = await request.patch(`${apiBase}roles/${editorRoleId}`, {
      headers: memberHeaders,
      data: {
        permissions:
          permissionBit("VIEW_CHANNEL") |
          permissionBit("SEND_MESSAGES") |
          permissionBit("BAN_MEMBERS"),
      },
    });
    expect(prohibited.status()).toBe(403);
    expect(((await prohibited.json()) as { error: { code: string } }).error.code).toBe(
      "permission_denied",
    );
    expect(managerRoleId).toBeTruthy();
  } finally {
    await memberContext.close();
  }
});
