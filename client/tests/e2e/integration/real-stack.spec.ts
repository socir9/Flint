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
  await page.getByLabel("Email").fill(`${username}@example.test`);
  await page.locator('input[name="password"]').fill(password);
  await page.locator(".auth-submit").click();
  await expect(page.getByRole("heading", { name: /All friends/u })).toBeVisible();
}

test("real renderer completes HTTP, WebSocket, messaging, upload, refresh, and logout", async ({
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
  const bob = await registerApi(request, bobUsername, "Bob Integration");
  await registerAlice(page, `alice_${suffix}`);
  await expect
    .poll(() => receivedFrames.some((frame) => frame.includes("connection.ready")))
    .toBe(true);

  await page.getByRole("link", { name: "Add friend" }).click();
  await page.getByRole("textbox", { name: "Search people" }).fill(bobUsername);
  await page.getByRole("button", { name: "Send request" }).click();
  await expect(page.getByText("Friend request sent to Bob Integration.")).toBeVisible();

  const requestList = await request.get(`${apiBase}friends/requests`, {
    headers: { Authorization: `Bearer ${bob.access_token}` },
  });
  expect(requestList.ok(), await requestList.text()).toBeTruthy();
  const incoming = (await requestList.json()) as { items: Array<{ id: string }> };
  expect(incoming.items).toHaveLength(1);
  const accepted = await request.post(
    `${apiBase}friends/requests/${incoming.items[0]!.id}/accept`,
    {
      headers: { Authorization: `Bearer ${bob.access_token}` },
    },
  );
  expect(accepted.ok(), await accepted.text()).toBeTruthy();

  await page.reload();
  await page.getByRole("link", { name: "All", exact: true }).click();
  await expect(page.getByRole("heading", { name: /All friends/u })).toBeVisible();
  await expect(page.getByText("Bob Integration")).toBeVisible();
  await page.getByRole("button", { name: "Message Bob Integration" }).click();
  const composer = page.getByRole("textbox", { name: "Message Bob Integration" });
  await composer.fill("A real integrated hello");
  await expect.poll(() => sentFrames.some((frame) => frame.includes("typing.start"))).toBe(true);
  await composer.press("Enter");
  await expect(page.getByText("A real integrated hello")).toBeVisible();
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
  await expect(page.getByText("Real storage upload")).toBeVisible();

  await expect
    .poll(async () => {
      const uploadedHistory = await request.get(
        `${apiBase}direct-conversations/${conversationId}/messages`,
        { headers: { Authorization: `Bearer ${bob.access_token}` } },
      );
      return await uploadedHistory.text();
    })
    .toContain("orbit.png");

  await page.getByRole("button", { name: "Alice Integration Online" }).click();
  await page.getByRole("button", { name: "Sign out", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Sign in to your space" })).toBeVisible();
});
