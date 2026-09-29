import { deterministicMicrophone, observeAudio, verifyMicrophone } from "./media-probes";
import path from "node:path";
import { assertRenderProfile, renderArguments } from "../../../scripts/render-profile.mjs";
import { mkdir, writeFile } from "node:fs/promises";
import {
  _electron as electron,
  expect,
  test,
  type ElectronApplication,
  type Page,
  type TestInfo,
} from "@playwright/test";

const password = "Orbit synthetic account password";
const root = path.resolve(import.meta.dirname, "../../..");
interface Client {
  label: string;
  app: ElectronApplication;
  page: Page;
  logs: string[];
}
interface TrayMenuItemSnapshot {
  label?: string;
  type?: string;
  enabled: boolean;
  checked?: boolean;
  submenu?: TrayMenuItemSnapshot[];
}
interface TestTrayAdapter {
  getMenu(): TrayMenuItemSnapshot[];
  activate(label: string): boolean;
}

async function launch(label: string, info: TestInfo, enableTestTray = false): Promise<Client> {
  const userData = info.outputPath(`${label}-user-data`);
  await mkdir(userData, { recursive: true });
  const syntheticVideo = info.outputPath(`${label}-camera.y4m`);
  const frame = Buffer.alloc((320 * 240 * 3) / 2, 128);
  for (let y = 0; y < 240; y++)
    for (let x = 0; x < 320; x++) frame[y * 320 + x] = 32 + Math.floor(x / 40) * 28;
  await writeFile(
    syntheticVideo,
    Buffer.concat([Buffer.from("YUV4MPEG2 W320 H240 F24:1 Ip A1:1 C420jpeg\nFRAME\n"), frame]),
  );
  const syntheticAudio = info.outputPath(label + "-microphone.wav");
  await writeFile(syntheticAudio, deterministicMicrophone());
  const app = await electron.launch({
    cwd: root,
    chromiumSandbox: true,
    args: [
      ".",
      ...renderArguments(process.env.ORBITCHAT_RENDER_PROFILE ?? "auto"),
      ...(process.env.ORBITCHAT_E2E_MEDIA_SPKI
        ? [`--ignore-certificate-errors-spki-list=${process.env.ORBITCHAT_E2E_MEDIA_SPKI}`]
        : []),
      ...(process.platform === "win32"
        ? ["--host-resolver-rules=MAP media.orbitchat.example 127.0.0.1:18443"]
        : []),
      "--use-fake-device-for-media-stream",
      "--use-file-for-fake-audio-capture=" + syntheticAudio,
      "--use-fake-ui-for-media-stream",
      `--use-file-for-fake-video-capture=${syntheticVideo}`,
      `--force-device-scale-factor=${info.project.metadata.scale}`,
    ],
    env: {
      ...process.env,
      CI: "1",
      ELECTRON_TEST_MODE: "1",
      PLAYWRIGHT_HTML_OPEN: "never",
      ORBITCHAT_TEST_TRAY: enableTestTray ? "1" : "0",
      ORBITCHAT_TEST_USER_DATA: userData,
      ORBITCHAT_RENDERER_URL: "http://127.0.0.1:5174",
    },
    recordVideo: { dir: info.outputPath(`${label}-video`) },
  });
  const logs: string[] = [];
  const capture = (value: unknown) =>
    logs.push(String(value).replace(/Bearer\s+\S+/gi, "Bearer [redacted]"));
  app.process().stdout?.on("data", capture);
  app.process().stderr?.on("data", capture);
  const page = await app.firstWindow();
  if (process.env.ORBITCHAT_RENDER_PROFILE === "gpu") {
    try {
      const rendered = await page.evaluate(() => {
        const canvas = document.createElement("canvas");
        canvas.width = canvas.height = 16;
        const gl = canvas.getContext("webgl2");
        if (!gl) throw new Error("Actual WebGL2 context unavailable");
        const debug = gl.getExtension("WEBGL_debug_renderer_info");
        gl.clearColor(0.25, 0.5, 0.75, 1);
        gl.clear(gl.COLOR_BUFFER_BIT);
        const pixel = new Uint8Array(4);
        gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
        return {
          renderer: debug ? String(gl.getParameter(debug.UNMASKED_RENDERER_WEBGL)) : "",
          pixel: Array.from(pixel),
        };
      });
      const features = await app.evaluate(({ app }) => app.getGPUFeatureStatus());
      await writeFile(
        info.outputPath(label + "-gpu-attempt.json"),
        JSON.stringify(
          { result: "NOT VERIFIED", platform: process.platform, features, ...rendered },
          null,
          2,
        ),
      );
      assertRenderProfile("gpu", { gpuDisabled: false, features, renderer: rendered.renderer });
      expect(rendered.pixel).toEqual([64, 128, 191, 255]);
      await writeFile(
        info.outputPath(label + "-gpu-rendering.json"),
        JSON.stringify(
          { result: "PASS", platform: process.platform, features, ...rendered },
          null,
          2,
        ),
      );
    } catch (error) {
      await app.close();
      throw error;
    }
  }
  page.on("console", (message) => capture(`[renderer:${message.type()}] ${message.text()}`));
  page.on("pageerror", capture);
  page.on("console", (message) => {
    if (!["warning", "error"].includes(message.type())) return;
    for (const argument of message.args())
      void argument
        .evaluate((value: unknown) => {
          if (value instanceof Error) return { name: value.name, message: value.message };
          if (value && typeof value === "object")
            return Object.fromEntries(
              Object.entries(value).map(([key, item]) => [
                key,
                item instanceof Error ? { name: item.name, message: item.message } : item,
              ]),
            );
          return value;
        })
        .then((value) => capture(JSON.stringify(value)))
        .catch(() => undefined);
  });
  await app.context().tracing.start({ screenshots: true, snapshots: true, sources: true });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await app.evaluate(
    ({ BrowserWindow }, size) => {
      const window = BrowserWindow.getAllWindows()[0]!;
      window.setContentSize(size.width, size.height);
      if (window.isVisible()) throw new Error("E2E window must remain hidden");
    },
    { width: Number(info.project.metadata.width), height: Number(info.project.metadata.height) },
  );
  await page.waitForLoadState("domcontentloaded");
  await observeAudio(page);
  return { label, app, page, logs };
}

async function getTrayMenu(client: Client): Promise<TrayMenuItemSnapshot[]> {
  return client.app.evaluate(({ app }) => {
    const adapter = (app as typeof app & { __orbitChatTestTray?: TestTrayAdapter })
      .__orbitChatTestTray;
    if (!adapter) throw new Error("The gated test tray adapter is unavailable");
    return adapter.getMenu();
  });
}

async function activateTrayItem(client: Client, label: string): Promise<boolean> {
  return client.app.evaluate(({ app }, itemLabel) => {
    const adapter = (app as typeof app & { __orbitChatTestTray?: TestTrayAdapter })
      .__orbitChatTestTray;
    if (!adapter) throw new Error("The gated test tray adapter is unavailable");
    return adapter.activate(itemLabel);
  }, label);
}

async function getDesktopWindowState(client: Client) {
  return client.app.evaluate(({ BrowserWindow }) => {
    const window = BrowserWindow.getAllWindows()[0];
    return {
      visible: window?.isVisible() ?? false,
      destroyed: window?.isDestroyed() ?? true,
      webContentsDestroyed: window?.webContents.isDestroyed() ?? true,
    };
  });
}

async function register(client: Client, username: string, name: string) {
  const page = client.page;
  await page.getByRole("button", { name: "Create account", exact: true }).click();
  await page.getByLabel("Display name").fill(name);
  await page.getByLabel("Username", { exact: true }).fill(username);
  await page.locator('input[name="password"]').fill(password);
  await page.locator(".auth-submit").click();
  await expect(page.getByRole("heading", { name: /All friends/ })).toBeVisible();
}
async function checkpoint(client: Client, name: string, usernames: string[], timeout?: number) {
  await client.page.evaluate(() => document.fonts.ready);
  const fonts = await client.page.evaluate(() => ({
    family: getComputedStyle(document.body).fontFamily,
    loaded: [...document.fonts].some(
      (font) => font.family.includes("Inter Variable") && font.status === "loaded",
    ),
  }));
  expect(fonts.family).toContain("Inter Variable");
  expect(
    fonts.loaded,
    "The bundled font must actually load; system fallback is not deterministic",
  ).toBe(true);
  await expect(client.page).toHaveScreenshot(`${client.label}-${name}.png`, {
    ...(timeout ? { timeout } : {}),
    mask: [
      client.page.locator("time"),
      client.page.locator(".date-separator span"),
      client.page.locator("video"),
      ...usernames.map((username) => client.page.getByText(`@${username}`, { exact: true })),
    ],
  });
}
async function chooseTheme(page: Page, theme: string) {
  await page.getByRole("link", { name: "Settings", exact: true }).click();
  await page.getByRole("link", { name: "Appearance", exact: true }).click();
  await page.getByRole("button", { name: theme, exact: true }).click();
}

async function searchAcrossAccounts(a: Page, b: Page, info: TestInfo) {
  await a.getByRole("link", { name: "visual-general", exact: true }).click();
  const channelComposer = a.getByRole("textbox", { name: "Message #visual-general", exact: true });
  await channelComposer.fill("Searchable orbit note for Bob");
  await channelComposer.press("Enter");
  await expect(b.getByText("Searchable orbit note for Bob", { exact: true })).toBeVisible();
  await b.getByRole("link", { name: "Home and direct messages", exact: true }).click();
  await b.getByRole("link", { name: /Visual Alice/ }).click();
  await b.getByRole("button", { name: "Search messages", exact: true }).click();
  const panel = b.getByRole("region", { name: "Message search" });
  const text = panel.getByRole("searchbox", { name: "Search text" });
  await text.fill("real backend");
  await text.press("Enter");
  const results = panel.getByRole("list", { name: "Search results" });
  await expect(results.getByRole("button")).toHaveCount(1);
  await expect(results.getByRole("button")).toContainText("Visual Alice");
  await expect(results.getByRole("button")).toContainText("A message through the real backend");
  await text.fill("orbit note");
  await text.press("Enter");
  await expect(panel.getByText("No matching messages.")).toBeVisible();
  await panel.getByLabel("In").selectOption("all");
  await panel.getByRole("combobox", { name: "From" }).fill("Visual Al");
  await panel
    .getByRole("listbox")
    .getByRole("option", { name: /Visual Alice @/ })
    .click();
  await panel.getByRole("button", { name: "Search", exact: true }).click();
  await expect(results.getByRole("button")).toHaveCount(1);
  const channelResult = results.getByRole("button");
  await expect(channelResult).toContainText("Visual Orbit · #visual-general");
  await expect(channelResult).toContainText("Searchable orbit note for Bob");
  await expect(channelResult.locator("time")).toHaveAttribute("datetime", /Z$|[+-]\d{2}:\d{2}$/);
  const box = await panel.boundingBox();
  const viewport = await b.evaluate(() => ({ width: innerWidth, height: innerHeight }));
  expect(box).not.toBeNull();
  expect(box!.x).toBeGreaterThanOrEqual(0);
  expect(box!.x + box!.width).toBeLessThanOrEqual(viewport.width);
  expect(box!.y + box!.height).toBeLessThanOrEqual(viewport.height);
  await b.screenshot({ path: info.outputPath("message-search-results.png") });
  const tomorrow = new Date(Date.now() + 86_400_000).toLocaleDateString("sv-SE");
  await panel.getByLabel("On or after").fill(tomorrow);
  await panel.getByRole("button", { name: "Search", exact: true }).click();
  await expect(panel.getByText("No matching messages.")).toBeVisible();
  await b.screenshot({ path: info.outputPath("message-search-empty.png") });
  await panel.getByLabel("On or after").fill("");
  await panel.getByRole("button", { name: "Search", exact: true }).click();
  await results.getByRole("button").click();
  await expect(b).toHaveURL(/#\/app\/server\/[^/]+\/[^/?]+\?message=/);
  const target = b.locator("article.message--highlighted");
  await expect(target).toContainText("Searchable orbit note for Bob");
  await expect(target).toBeFocused();
  await writeFile(
    info.outputPath("message-search-evidence.json"),
    JSON.stringify(
      {
        result: "PASS",
        backend: "real API and PostgreSQL",
        clients: 2,
        viewport: { width: 800, height: 600 },
        screenshots: ["message-search-results.png", "message-search-empty.png"],
        checks: [
          "current conversation text search",
          "scope excludes other channel",
          "all-scope search with author filter",
          "future date range empty",
          "result navigation highlights and focuses message",
        ],
      },
      null,
      2,
    ),
  );
}

test("two isolated production Electron clients exchange profiles, messages, invitations and synthetic media", async ({
  browserName,
}, info) => {
  void browserName;
  const clients: Client[] = [];
  const appProcesses = new Map<Client, ReturnType<ElectronApplication["process"]>>();
  const suffix = `${process.env.ORBITCHAT_E2E_RUN_ID}_${info.project.name.replace(/-/g, "").slice(0, 5)}`;
  const usernames = [`va_${suffix}`, `vb_${suffix}`];
  await writeFile(
    info.outputPath("scenario-accounts.json"),
    JSON.stringify({ A: usernames[0], B: usernames[1] }),
  );
  try {
    const a = await launch("client-A", info);
    clients.push(a);
    appProcesses.set(a, a.app.process());
    const b = await launch("client-B", info, true);
    clients.push(b);
    appProcesses.set(b, b.app.process());
    await register(a, usernames[0]!, "Visual Alice");
    await register(b, usernames[1]!, "Visual Bob");
    await chooseTheme(a.page, String(info.project.metadata.theme));
    await chooseTheme(b.page, String(info.project.metadata.theme));
    await a.page.getByRole("link", { name: "Voice & audio", exact: true }).click();
    const microphoneSelect = a.page.getByRole("combobox", { name: "Microphone" });
    await expect.poll(() => microphoneSelect.inputValue()).not.toBe("");
    const selectedMicrophone = await microphoneSelect.inputValue();
    await a.page.evaluate(() => {
      const observed = window as typeof window & {
        __testMicrophoneTracks?: MediaStreamTrack[];
        __originalGetUserMedia?: MediaDevices["getUserMedia"];
      };
      observed.__testMicrophoneTracks = [];
      observed.__originalGetUserMedia = navigator.mediaDevices.getUserMedia.bind(
        navigator.mediaDevices,
      );
      navigator.mediaDevices.getUserMedia = async (constraints) => {
        const stream = await observed.__originalGetUserMedia!.call(
          navigator.mediaDevices,
          constraints,
        );
        if (constraints?.audio && !constraints.video)
          observed.__testMicrophoneTracks!.push(...stream.getAudioTracks());
        return stream;
      };
    });
    await a.page.getByRole("button", { name: "Test microphone" }).click();
    await expect(a.page.locator(".device-test [role='status']")).toContainText(
      /Input level [1-9]\d* percent/,
    );
    const localMicrophone = await a.page.evaluate(() => {
      const tracks =
        (window as typeof window & { __testMicrophoneTracks?: MediaStreamTrack[] })
          .__testMicrophoneTracks ?? [];
      return {
        count: tracks.length,
        state: tracks[0]?.readyState,
        deviceId: tracks[0]?.getSettings().deviceId,
      };
    });
    expect(localMicrophone.count).toBe(1);
    expect(localMicrophone.state).toBe("live");
    if (selectedMicrophone !== "default") expect(localMicrophone.deviceId).toBe(selectedMicrophone);
    await a.page.getByRole("button", { name: "Stop test" }).click();
    await expect(a.page.getByText("Test stopped", { exact: true })).toBeVisible();
    const stopped = await a.page.evaluate(() => {
      const observed = window as typeof window & {
        __testMicrophoneTracks?: MediaStreamTrack[];
        __originalGetUserMedia?: MediaDevices["getUserMedia"];
      };
      navigator.mediaDevices.getUserMedia = observed.__originalGetUserMedia!;
      return observed.__testMicrophoneTracks?.every((track) => track.readyState === "ended");
    });
    expect(stopped).toBe(true);
    await writeFile(
      info.outputPath("local-microphone-evidence.json"),
      JSON.stringify({
        result: "PASS",
        browserCapture: true,
        levelAboveZero: true,
        selectedDeviceMatched: selectedMicrophone === "default" ? "default alias" : true,
        stopped,
      }),
    );
    await b.page.getByRole("link", { name: "Notifications", exact: true }).click();
    await expect(b.page.getByRole("checkbox", { name: "Message previews" })).not.toBeChecked();
    await checkpoint(b, "notification-settings", usernames);
    await a.page.evaluate(() => {
      location.hash = "#/app/friends/add";
    });
    await a.page.getByLabel("Search people").fill(usernames[1]!);
    await a.page.getByRole("button", { name: "Send request", exact: true }).click();
    await b.page.evaluate(() => {
      location.hash = "#/app/friends/incoming";
    });
    await expect(
      b.page.getByRole("button", { name: "Accept Visual Alice's request" }),
    ).toBeVisible();
    await checkpoint(b, "friend-request", usernames);
    await b.page.getByRole("button", { name: "Decline Visual Alice's request" }).click();
    await a.page.getByRole("button", { name: "Send request", exact: true }).click();
    await b.page.getByRole("button", { name: "Accept Visual Alice's request" }).click();
    await a.page.evaluate(() => {
      location.hash = "#/app/friends/all";
    });
    await a.page.getByRole("button", { name: "Message Visual Bob", exact: true }).click();
    await b.page.getByRole("link", { name: /Visual Alice/ }).click();

    const trayPreferences = await b.page.evaluate(() => window.orbitChat!.setCloseToTray(true));
    expect(trayPreferences).toEqual({ closeToTray: true, trayAvailable: true });
    await expect
      .poll(async () => (await getTrayMenu(b)).find((item) => item.label === "Presence")?.enabled)
      .toBe(true);
    const presenceMenu = (await getTrayMenu(b)).find((item) => item.label === "Presence");
    expect(presenceMenu?.submenu?.map((item) => item.label)).toEqual([
      "Online",
      "Idle",
      "Do not disturb",
      "Invisible",
    ]);
    expect(presenceMenu?.submenu?.filter((item) => item.checked)).toHaveLength(1);
    expect(await activateTrayItem(b, "Do not disturb")).toBe(true);
    await expect
      .poll(async () => {
        const items = (await getTrayMenu(b)).find((item) => item.label === "Presence")?.submenu;
        return items?.find((item) => item.checked)?.label;
      })
      .toBe("Do not disturb");

    await b.app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]!.close());
    await expect
      .poll(() => getDesktopWindowState(b))
      .toMatchObject({ visible: false, destroyed: false, webContentsDestroyed: false });
    const hiddenWindowState = await getDesktopWindowState(b);
    const hiddenRendererState = await b.page.evaluate(() => ({
      visibility: document.visibilityState,
      hasFocus: document.hasFocus(),
    }));
    const aliceComposer = a.page.getByRole("textbox", {
      name: "Message Visual Bob",
      exact: true,
    });
    await aliceComposer.fill("A message through the real backend");
    await aliceComposer.press("Enter");
    await expect(
      b.page.getByText("A message through the real backend", { exact: true }),
    ).toBeAttached({
      timeout: 30_000,
    });
    expect(await activateTrayItem(b, "Open OrbitChat")).toBe(true);
    await expect.poll(() => getDesktopWindowState(b)).toMatchObject({ visible: true });
    await expect(
      b.page.getByText("A message through the real backend", { exact: true }),
    ).toBeVisible();
    await checkpoint(b, "private-chat", usernames);
    await writeFile(
      info.outputPath("tray-lifecycle-evidence.json"),
      JSON.stringify(
        {
          result: "PASS",
          adapter: "in-memory test-only adapter; no native Tray or host GUI",
          closeToTray: trayPreferences,
          hiddenWindowState,
          hiddenRendererState,
          realtimeMessageReceivedWhileHidden: true,
          reopenedThroughMenu: true,
          presenceAfterMenuAction: "Do not disturb",
        },
        null,
        2,
      ),
    );

    await a.page.locator(".user-dock__identity").click();
    await expect(
      a.page
        .locator("#orbit-overlays")
        .getByRole("dialog", { name: "Your profile", includeHidden: true }),
    ).toBeVisible();
    await checkpoint(a, "profile-overlay", usernames);
    if (process.env.ORBITCHAT_VISUAL_NEGATIVE === "1") {
      const dialog = a.page.getByRole("dialog", { name: "Your profile", includeHidden: true });
      const originalVisibility = await dialog.evaluate((element) => element.style.visibility);
      await dialog.evaluate((element) => {
        element.style.visibility = "hidden";
      });
      let mismatch = "";
      try {
        try {
          await checkpoint(a, "profile-overlay", usernames, 1500);
        } catch (error) {
          mismatch = error instanceof Error ? error.message : String(error);
        }
      } finally {
        await dialog.evaluate((element, original) => {
          element.style.visibility = original;
        }, originalVisibility);
        await expect(dialog).toBeVisible();
      }
      expect(
        mismatch,
        "The deliberately hidden dialog must cause a pixel comparison failure",
      ).toMatch(/pixels.*are different/s);
      await checkpoint(a, "profile-overlay", usernames);
      await writeFile(
        info.outputPath("negative-visual-evidence.json"),
        JSON.stringify(
          {
            result: "PASS",
            defect: "profile dialog hidden",
            comparisonRejected: true,
            baseline: "client-A-profile-overlay.png",
            baselineModified: false,
            restoredComparisonPassed: true,
          },
          null,
          2,
        ),
      );
    }
    await a.page.keyboard.press("Escape");
    await a.page.getByRole("link", { name: "Settings", exact: true }).click();
    await a.page.getByRole("button", { name: "Change avatar", exact: true }).click();
    await expect(a.page.getByText("Avatar updated.", { exact: true })).toBeVisible();
    await expect(a.page.locator(".account-card__identity .profile-avatar img")).toHaveJSProperty(
      "naturalWidth",
      1,
    );
    await expect(a.page.locator(".account-card__identity .profile-avatar")).toHaveCSS(
      "width",
      "72px",
    );
    await expect(a.page.locator(".account-card__identity .profile-avatar")).toHaveCSS(
      "height",
      "72px",
    );
    await checkpoint(a, "settings-avatar", usernames);
    if (process.env.ORBITCHAT_VISUAL_NEGATIVE === "1") {
      const defects: Record<string, (active: boolean) => Promise<void>> = {
        "missing CSS": (active) =>
          a.page.evaluate((on) => {
            for (const sheet of Array.from(document.styleSheets)) sheet.disabled = on;
          }, active),
        "broken layout": (active) =>
          a.page.locator(".account-card").evaluate((element, on) => {
            element.style.transform = on ? "translate(160px, 48px)" : "";
          }, active),
        "incorrect avatar": (active) =>
          a.page.locator(".account-card__identity .profile-avatar img").evaluate((element, on) => {
            element.style.filter = on ? "invert(1)" : "";
          }, active),
      };
      const rejected: Record<string, string> = {};
      for (const [defect, apply] of Object.entries(defects)) {
        await apply(true);
        try {
          await checkpoint(a, "settings-avatar", usernames, 1500);
          rejected[defect] = "";
        } catch (error) {
          rejected[defect] = error instanceof Error ? error.message : String(error);
        } finally {
          await apply(false);
        }
        expect(rejected[defect], `${defect} must fail the visual checkpoint`).not.toBe("");
      }
      await checkpoint(a, "settings-avatar", usernames);
      await writeFile(
        info.outputPath("negative-settings-visual-evidence.json"),
        JSON.stringify(
          {
            result: "PASS",
            baseline: "client-A-settings-avatar.png",
            baselineModified: false,
            rejected: Object.fromEntries(
              Object.entries(rejected).map(([defect, message]) => [
                defect,
                /pixels.*are different/s.test(message) ? "pixel mismatch" : "checkpoint guard",
              ]),
            ),
            restoredComparisonPassed: true,
          },
          null,
          2,
        ),
      );
    }
    await expect(
      b.page
        .locator(".message__body")
        .filter({ hasText: "A message through the real backend" })
        .locator("..")
        .locator(".profile-avatar img"),
    ).toHaveJSProperty("naturalWidth", 1);
    await checkpoint(b, "remote-avatar", usernames);
    await a.page.getByRole("button", { name: "Add a community" }).click();
    await a.page.getByRole("button", { name: /Create a community/ }).click();
    await a.page.getByLabel("Community name").fill("Visual Orbit");
    await a.page.getByRole("button", { name: "Create community", exact: true }).click();
    await a.page.getByRole("button", { name: "Create channel", exact: true }).click();
    await a.page.getByLabel("Channel name").fill("visual-general");
    await a.page.getByRole("button", { name: "Create", exact: true }).click();
    await expect(a.page.getByText("Channel created.")).toBeVisible();
    await a.page.keyboard.press("Escape");
    await a.page.getByRole("button", { name: "Invitations", exact: true }).click();
    await a.page.getByRole("button", { name: "Create invitation", exact: true }).click();
    const code = await a.page.getByLabel("Invitation code").inputValue();
    await a.page.keyboard.press("Escape");
    await b.page.getByRole("button", { name: "Add a community" }).click();
    await b.page.getByRole("button", { name: /Join with an invitation/ }).click();
    await b.page.getByLabel("Invitation code").fill(code);
    await b.page.getByRole("button", { name: "Join community", exact: true }).click();
    await b.page.getByRole("link", { name: "visual-general", exact: true }).click();
    await b.page.getByRole("button", { name: "Show member panel", exact: true }).click();
    await checkpoint(b, "community", usernames);
    await b.page.getByRole("button", { name: /Visual Alice/ }).click();
    await checkpoint(b, "member-overlay", usernames);
    await b.app.evaluate(({ BrowserWindow }) =>
      BrowserWindow.getAllWindows()[0]!.setContentSize(800, 600),
    );
    const rect = await b.page.getByRole("dialog", { name: "Visual Alice profile" }).boundingBox();
    expect(rect).not.toBeNull();
    expect(rect!.x).toBeGreaterThanOrEqual(8);
    expect(rect!.y).toBeGreaterThanOrEqual(8);
    await checkpoint(b, "resized-overlay", usernames);
    await b.page.keyboard.press("Escape");
    await searchAcrossAccounts(a.page, b.page, info);
    await a.page.getByRole("link", { name: "Home and direct messages", exact: true }).click();
    await a.page.getByRole("link", { name: /Visual Bob/ }).click();
    await a.page.getByRole("button", { name: "Start a call with Visual Bob", exact: true }).click();
    await b.page
      .getByRole("dialog", { name: "Visual Alice is calling" })
      .getByRole("button", { name: "Accept", exact: true })
      .click();
    await expect(a.page.getByText("2 in room", { exact: true })).toBeAttached({ timeout: 30_000 });
    await expect(a.page.locator(".participant-tile")).toHaveCount(2);
    await a.page.getByRole("button", { name: "Camera on", exact: true }).click();
    await expect(a.page.getByRole("button", { name: "Camera off", exact: true })).toBeVisible();
    await expect
      .poll(
        () =>
          b.page
            .locator("video")
            .evaluateAll((elements) =>
              elements.some(
                (element) =>
                  element instanceof HTMLVideoElement &&
                  element.videoWidth > 0 &&
                  element.readyState >= 2,
              ),
            ),
        { timeout: 30_000 },
      )
      .toBe(true);
    await verifyMicrophone(a.page, b.page, info);
    await a.page.getByRole("button", { name: "Mute", exact: true }).click();
    await b.page.getByRole("button", { name: "Mute", exact: true }).click();
    await expect(a.page.locator(".participant-tile.is-speaking")).toHaveCount(0);
    expect(await activateTrayItem(b, "Unmute microphone")).toBe(true);
    await expect(b.page.getByRole("button", { name: "Mute", exact: true })).toBeVisible();
    await expect
      .poll(
        async () =>
          (await getTrayMenu(b)).find((item) => item.label?.includes("microphone"))?.label,
      )
      .toBe("Mute microphone");
    expect(await activateTrayItem(b, "Mute microphone")).toBe(true);
    await expect(b.page.getByRole("button", { name: "Unmute", exact: true })).toBeVisible();
    await expect
      .poll(
        async () =>
          (await getTrayMenu(b)).find((item) => item.label?.includes("microphone"))?.label,
      )
      .toBe("Unmute microphone");
    await checkpoint(a, "synthetic-call", usernames);
    const gpu = await a.page.evaluate(() => window.orbitChat!.getGpuDiagnostics!());
    await a.page.getByRole("button", { name: "Call device settings" }).click();
    await a.page.getByRole("button", { name: "Refresh active call diagnostics" }).click();
    const diagnostics = a.page.getByRole("region", { name: "Media diagnostics" });
    await expect(diagnostics).toContainText(/camera: video\/(av1|vp9|vp8|h264)/i);
    await writeFile(
      info.outputPath("media-evidence.json"),
      JSON.stringify(
        {
          platform: process.platform,
          gpu,
          reported: await diagnostics.innerText(),
          hardwareConfirmed: false,
        },
        null,
        2,
      ),
    );
    await a.page.getByRole("button", { name: "Done", exact: true }).click();
    if (process.env.ORBITCHAT_TEST_DISPLAY === "isolated-x11") {
      await a.page.getByRole("button", { name: "Share screen", exact: true }).click();
      await expect(a.page.getByRole("radio").first()).toBeVisible();
      await a.page.getByRole("radio").first().click();
      await a.page.getByRole("button", { name: "Start sharing", exact: true }).click();
      await expect
        .poll(() =>
          b.page
            .locator(".screen-share-stage video")
            .evaluateAll((elements) =>
              elements.some(
                (element) =>
                  element instanceof HTMLVideoElement &&
                  element.videoWidth > 0 &&
                  element.readyState >= 2,
              ),
            ),
        )
        .toBe(true);
      await a.page.getByRole("button", { name: "Stop sharing", exact: true }).click();
    }
    await a.page.getByRole("button", { name: "Hang up", exact: true }).click();
    await expect(b.page.getByRole("button", { name: "Hang up", exact: true })).not.toBeVisible();
    await expect
      .poll(
        async () =>
          (await getTrayMenu(b)).find((item) => item.label?.includes("microphone"))?.enabled,
      )
      .toBe(false);
    await b.app.context().setOffline(true);
    // Electron network emulation does not emit the OS connectivity event.
    await b.page.evaluate(() => window.dispatchEvent(new Event("offline")));
    await expect(b.page.getByText(/offline/i).first()).toBeVisible();
    await b.app.context().setOffline(false);
    await b.page.evaluate(() => window.dispatchEvent(new Event("online")));
    await b.page.getByRole("link", { name: /Visual Alice/ }).click();
    await expect(
      b.page.getByRole("textbox", { name: "Message Visual Alice", exact: true }),
    ).toBeEnabled();
    const resumedComposer = b.page.getByRole("textbox", {
      name: "Message Visual Alice",
      exact: true,
    });
    await resumedComposer.fill("Message after network restoration");
    await resumedComposer.press("Enter");
    await expect(
      a.page.getByText("Message after network restoration", { exact: true }),
    ).toBeVisible();
    await a.page.locator(".user-dock__identity").click();
    await a.page.getByRole("button", { name: "Sign out", exact: true }).click();
    await a.page.getByLabel("Email or username").fill(usernames[0]!);
    await a.page.getByLabel("Password", { exact: true }).fill(password);
    await a.page.locator(".auth-submit").click();
    await expect(a.page.getByRole("heading", { name: /All friends/ })).toBeVisible();
    await b.page.reload();
    await expect(
      b.page.getByRole("textbox", { name: "Message Visual Alice", exact: true }),
    ).toBeVisible();
    await b.page.locator(".user-dock__identity").click();
    await b.page.getByRole("button", { name: "Sign out", exact: true }).click();
    await expect(b.page.getByLabel("Email or username")).toBeVisible();
    const signedOutMenu = await getTrayMenu(b);
    expect(signedOutMenu.find((item) => item.label === "Presence")?.enabled).toBe(false);
    const signedOutMicrophone = signedOutMenu.find((item) => item.label?.includes("microphone"));
    expect(signedOutMicrophone?.enabled).toBe(false);
    const bobProcess = appProcesses.get(b)!;
    expect(await activateTrayItem(b, "Quit OrbitChat")).toBe(true);
    await expect.poll(() => bobProcess.exitCode, { timeout: 10_000 }).toBe(0);
  } finally {
    for (const client of clients) {
      const gpu = await client.page
        .evaluate(() => window.orbitChat?.getGpuDiagnostics?.())
        .catch(() => null);
      await writeFile(info.outputPath(`${client.label}-gpu.json`), JSON.stringify(gpu));
      const state = await client.page
        .evaluate(() => ({
          visibility: document.visibilityState,
          videos: Array.from(document.querySelectorAll("video"), (video) => ({
            width: video.videoWidth,
            ready: video.readyState,
            tracks:
              video.srcObject instanceof MediaStream
                ? video.srcObject.getTracks().map((track) => ({
                    kind: track.kind,
                    enabled: track.enabled,
                    state: track.readyState,
                  }))
                : [],
          })),
        }))
        .catch(() => null);
      await writeFile(info.outputPath(`${client.label}-media-state.json`), JSON.stringify(state));
      await client.page
        .screenshot({ path: info.outputPath(`${client.label}-final.png`) })
        .catch(() => undefined);
      await client.app
        .context()
        .tracing.stop({ path: info.outputPath(`${client.label}-trace.zip`) })
        .catch(() => undefined);
      await writeFile(info.outputPath(`${client.label}-console.log`), client.logs.join("\n"));
    }
    for (const client of clients)
      if (appProcesses.get(client)?.exitCode === null) await client.app.close();
  }
});
