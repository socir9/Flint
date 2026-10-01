import path from "node:path";
import { spawn, type ChildProcess } from "node:child_process";
import { mkdir, writeFile } from "node:fs/promises";
import { once } from "node:events";
import { createServer } from "node:http";

import { _electron as electron, expect, test, type ElectronApplication } from "@playwright/test";

interface ColorEvidence {
  width: number;
  height: number;
  samples: Array<[number, number, number]>;
}

async function inspectColorBars(
  application: ElectronApplication,
  imagePath: string,
): Promise<ColorEvidence> {
  return application.evaluate(({ nativeImage }, targetPath) => {
    const image = nativeImage.createFromPath(targetPath);
    const { width, height } = image.getSize();
    const bitmap = image.toBitmap();
    const samples = [0.07, 0.21, 0.35, 0.5, 0.64, 0.78, 0.93].map((fraction) => {
      const x = Math.min(width - 1, Math.max(0, Math.floor(width * fraction)));
      const y = Math.min(height - 1, Math.max(0, Math.floor(height * 0.5)));
      const offset = (y * width + x) * 4;
      return [bitmap[offset + 2] ?? 0, bitmap[offset + 1] ?? 0, bitmap[offset] ?? 0] as [
        number,
        number,
        number,
      ];
    });
    return { width, height, samples };
  }, imagePath);
}

function waitForProcessExit(child: ChildProcess, timeoutMs: number): Promise<number> {
  return new Promise((resolve, reject) => {
    const timeout = setTimeout(() => {
      child.kill();
      reject(new Error("A second OrbitChat process did not exit for the same user profile"));
    }, timeoutMs);
    child.once("error", (error) => {
      clearTimeout(timeout);
      reject(error);
    });
    child.once("exit", (code) => {
      clearTimeout(timeout);
      if (code === null) reject(new Error("Second OrbitChat process exited without a code"));
      else resolve(code);
    });
  });
}

function expectNear(
  actual: [number, number, number],
  expected: [number, number, number],
  tolerance = 38,
) {
  expected.forEach((channel, index) =>
    expect(Math.abs((actual[index] ?? 0) - channel)).toBeLessThanOrEqual(tolerance),
  );
}

test("starts a hidden secure window with deterministic native adapters", async ({
  browserName,
}, testInfo) => {
  void browserName;
  test.setTimeout(120_000);
  const mainLog: string[] = [];
  const launchEnvironment = { ...process.env };
  delete launchEnvironment.ELECTRON_RUN_AS_NODE;
  const userDataPath = testInfo.outputPath("user-data");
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
  const electronProcess = application.process();
  electronProcess.stdout?.on("data", (chunk: Buffer) => mainLog.push(String(chunk)));
  electronProcess.stderr?.on("data", (chunk: Buffer) => mainLog.push(String(chunk)));
  try {
    const readiness = await application.evaluate(async ({ app, BrowserWindow }) => {
      await app.whenReady();
      await new Promise((resolve) => setTimeout(resolve, 1_000));
      return { ready: app.isReady(), windowCount: BrowserWindow.getAllWindows().length };
    });
    expect(readiness).toEqual({ ready: true, windowCount: 1 });
    const page = application.windows()[0] ?? (await application.firstWindow());
    await page.waitForLoadState("domcontentloaded");
    expect(await page.evaluate(() => window.location.origin)).toBe("orbitchat://app");
    const windowState = await application.evaluate(({ BrowserWindow }) => {
      const window = BrowserWindow.getAllWindows()[0];
      if (!window) throw new Error("Electron window was not created");
      const webContents = window.webContents as typeof window.webContents & {
        getLastWebPreferences(): {
          contextIsolation?: boolean;
          nodeIntegration?: boolean;
          sandbox?: boolean;
          devTools?: boolean;
        };
      };
      const preferences = webContents.getLastWebPreferences();
      return {
        visible: window.isVisible(),
        preferences,
      };
    });
    expect(windowState.visible).toBe(false);
    expect(windowState.preferences.contextIsolation).toBe(true);
    expect(windowState.preferences.nodeIntegration).toBe(false);
    expect(windowState.preferences.sandbox).toBe(true);
    expect(windowState.preferences.devTools).not.toBe(true);

    const platform = await page.evaluate(async () => {
      if (!window.orbitChat) throw new Error("Preload API missing");
      const files = await window.orbitChat.pickFiles({
        purpose: "attachment",
        multiple: false,
        accept: [],
      });
      const sources = await window.orbitChat.listScreenSources({
        thumbnailWidth: 320,
        thumbnailHeight: 180,
      });
      return {
        keys: Object.keys(window.orbitChat).sort(),
        files,
        sources,
        sourceSelected: await window.orbitChat.selectScreenSource({
          sourceId: sources[0]?.id ?? "missing",
          systemAudioRequested: false,
        }),
        chunk: files[0]
          ? Array.from(
              await window.orbitChat.readFileChunk({ id: files[0].id, offset: 0, length: 64 }),
            )
          : [],
        saved: await window.orbitChat.saveFile({
          suggestedName: "orbit-download.txt",
          bytes: new TextEncoder().encode("deterministic download"),
        }),
        notificationShown: await window.orbitChat.showNotification({
          title: "Test",
          body: "Hidden",
        }),
        desktopPreferences: await window.orbitChat.getDesktopPreferences(),
        trayPreference: await window.orbitChat.setCloseToTray(true),
        normalClosePreference: await window.orbitChat.setCloseToTray(false),
        unrequestedPushToTalkRelease: await window.orbitChat.acknowledgePushToTalkRelease?.(
          "10000000-0000-4000-8000-000000000001",
        ),
      };
    });
    expect(platform.keys).toEqual([
      "acknowledgePushToTalkRelease",
      "applyUpdate",
      "cancelUpdate",
      "checkForUpdates",
      "clearSession",
      "downloadUpdate",
      "getAppInfo",
      "getDesktopPreferences",
      "getGpuDiagnostics",
      "getSessionStatus",
      "getUpdateState",
      "listScreenSources",
      "onDesktopAction",
      "onNotificationClick",
      "onUpdateState",
      "onWindowBlur",
      "openExternal",
      "pickFiles",
      "readFileChunk",
      "saveFile",
      "selectScreenSource",
      "setCloseToTray",
      "setDesktopState",
      "setUnreadBadge",
      "showNotification",
    ]);
    expect(platform.files[0]?.name).toBe("orbit-note.txt");
    expect(platform.sources[0]?.name).toBe("Synthetic color bars");
    expect(platform.sourceSelected).toBe(true);
    expect(new TextDecoder().decode(new Uint8Array(platform.chunk))).toContain("OrbitChat");
    expect(platform.saved).toEqual({ status: "saved" });
    expect(platform.notificationShown).toBe(false);
    expect(platform.desktopPreferences).toEqual({ closeToTray: false, trayAvailable: false });
    expect(platform.trayPreference).toEqual({ closeToTray: true, trayAvailable: false });
    expect(platform.normalClosePreference).toEqual({ closeToTray: false, trayAvailable: false });
    expect(platform.unrequestedPushToTalkRelease).toBe(false);

    await page.evaluate(() => {
      window.location.hash = "#/auth";
    });
    await page.getByLabel("Email or username").fill("ada");
    await page.getByLabel("Password", { exact: true }).fill("orbit-demo");
    await page.locator(".auth-submit").click();
    await expect(page.getByRole("heading", { name: /All friends/u })).toBeVisible();
    await page.getByRole("link", { name: "Drift Lab" }).click();
    await page.getByRole("link", { name: /Hush Room/u }).click();
    await page.getByRole("button", { name: "Join room" }).click();
    await expect(page.getByRole("button", { name: "Mute", exact: true })).toBeVisible();
    await page.getByRole("button", { name: "Camera on", exact: true }).click();
    await expect(page.getByRole("button", { name: "Camera off", exact: true })).toBeVisible();
    await page.getByRole("button", { name: "Call device settings" }).click();
    await expect(page.getByRole("option", { name: "Synthetic microphone" })).toBeAttached();
    await page.getByRole("button", { name: "Done" }).click();

    await page.getByRole("button", { name: "Share screen" }).click();
    const audioToggle = page.getByRole("checkbox", { name: "Share system audio" });
    await expect(audioToggle).toBeDisabled();
    const sourcePath = testInfo.outputPath("screen-source-color-bars.png");
    await page.locator(".source-grid .synthetic-color-bars").screenshot({ path: sourcePath });
    await page.getByRole("button", { name: "Start sharing" }).click();
    await expect(page.getByText(/Video only/u)).toBeVisible();
    const receivedPath = testInfo.outputPath("screen-received-color-bars.png");
    await page.locator(".screen-share-stage > .synthetic-color-bars").screenshot({
      path: receivedPath,
    });

    const sourceColors = await inspectColorBars(application, sourcePath);
    const receivedColors = await inspectColorBars(application, receivedPath);
    expect(sourceColors.width).toBeGreaterThanOrEqual(160);
    expect(sourceColors.height).toBeGreaterThanOrEqual(90);
    expect(receivedColors.width).toBeGreaterThanOrEqual(640);
    expect(receivedColors.height).toBeGreaterThanOrEqual(300);
    const expected: Array<[number, number, number]> = [
      [237, 28, 36],
      [34, 177, 76],
      [63, 72, 204],
      [255, 255, 255],
      [0, 0, 0],
      [136, 136, 136],
      [128, 128, 128],
    ];
    sourceColors.samples.forEach((sample, index) => expectNear(sample, expected[index]!));
    receivedColors.samples.forEach((sample, index) => expectNear(sample, expected[index]!));
    receivedColors.samples.forEach((sample, index) =>
      expectNear(sample, sourceColors.samples[index]!, 26),
    );
    expect(new Set(receivedColors.samples.flat()).size).toBeGreaterThan(8);
    await page.getByRole("button", { name: "Stop sharing" }).click();
    await expect(page.getByRole("button", { name: "Share screen" })).toBeVisible();
    await page.getByRole("button", { name: "Leave", exact: true }).click();
    await expect(page.getByRole("button", { name: "Join room", exact: true })).toBeVisible();
    await page.evaluate(() => {
      window.location.hash = "#/app/dm/dm-niko";
    });
    for (let cycle = 0; cycle < 2; cycle++) {
      await page.getByRole("button", { name: "Start a call with Niko Vale", exact: true }).click();
      await expect(page.getByRole("button", { name: "Hang up", exact: true })).toBeVisible();
      await page.waitForTimeout(500);
      await expect(page.getByRole("button", { name: "Hang up", exact: true })).toBeVisible();
      if (cycle === 0) {
        for (const [width, height] of [
          [800, 600],
          [1280, 800],
        ] as const) {
          const capture = await application.evaluate(
            async ({ BrowserWindow }, size) => {
              const window = BrowserWindow.getAllWindows()[0]!;
              window.setContentSize(size.width, size.height);
              if (window.isVisible()) throw new Error("Native stabilization must remain hidden");
              return (await window.webContents.capturePage()).toPNG().toString("base64");
            },
            { width, height },
          );
          await writeFile(
            testInfo.outputPath(`native-mock-call-${width}x${height}.png`),
            Buffer.from(capture, "base64"),
          );
        }
      }
      await page.getByRole("button", { name: "Hang up", exact: true }).click();
      await expect(page.getByRole("textbox", { name: "Message Niko Vale" })).toBeVisible();
    }
    await page.getByRole("link", { name: "Settings", exact: true }).click();
    await page.getByRole("link", { name: "Voice & audio", exact: true }).click();
    await page.getByRole("button", { name: "Test microphone", exact: true }).click();
    await expect(page.getByText("Input level 62 percent", { exact: true })).toBeVisible();
    await expect(
      page.getByRole("checkbox", { name: "Monitor microphone locally", exact: true }),
    ).toBeDisabled();
    for (const [width, height] of [
      [800, 600],
      [1280, 800],
    ] as const) {
      const capture = await application.evaluate(
        async ({ BrowserWindow }, size) => {
          const window = BrowserWindow.getAllWindows()[0]!;
          window.setContentSize(size.width, size.height);
          if (window.isVisible()) throw new Error("Native stabilization must remain hidden");
          return (await window.webContents.capturePage()).toPNG().toString("base64");
        },
        { width, height },
      );
      await writeFile(
        testInfo.outputPath(`native-mock-microphone-${width}x${height}.png`),
        Buffer.from(capture, "base64"),
      );
    }
    await page.getByRole("button", { name: "Stop test", exact: true }).click();
    await page.getByRole("link", { name: "My account", exact: true }).click();
    await page.getByRole("button", { name: "Sign out", exact: true }).click();
    await expect(page.getByLabel("Email or username")).toBeVisible();
    await page.getByLabel("Email or username").fill("ada");
    await page.getByLabel("Password", { exact: true }).fill("orbit-demo");
    await page.locator(".auth-submit").click();
    await expect(page.getByRole("heading", { name: /All friends/u })).toBeVisible();
    expect(
      await application.evaluate(({ BrowserWindow }) =>
        BrowserWindow.getAllWindows().every((window) => !window.isVisible()),
      ),
    ).toBe(true);
  } finally {
    await writeFile(testInfo.outputPath("electron-main.log"), mainLog.join(""), "utf8");
    await application.close();
  }
});

test("only one Electron process owns a user profile and updater staging root", async ({
  browserName,
}, testInfo) => {
  void browserName;
  const launchEnvironment = { ...process.env };
  delete launchEnvironment.ELECTRON_RUN_AS_NODE;
  const userDataPath = testInfo.outputPath("single-instance-user-data");
  await mkdir(userDataPath, { recursive: true });
  const cwd = path.resolve(import.meta.dirname, "../../..");
  const environment = {
    ...launchEnvironment,
    CI: "1",
    ELECTRON_TEST_MODE: "1",
    PLAYWRIGHT_HTML_OPEN: "never",
    ORBITCHAT_TEST_USER_DATA: userDataPath,
  };
  const application = await electron.launch({
    chromiumSandbox: true,
    args: ["."],
    cwd,
    env: environment,
  });
  let duplicateProcess: ChildProcess | null = null;
  try {
    await (await application.firstWindow()).waitForLoadState("domcontentloaded");
    const executablePath = await application.evaluate(() => process.execPath);
    duplicateProcess = spawn(executablePath, ["."], { cwd, env: environment, stdio: "ignore" });
    expect(await waitForProcessExit(duplicateProcess, 15_000)).toBe(0);
    expect(
      await application.evaluate(({ app, BrowserWindow }) => ({
        ready: app.isReady(),
        windowCount: BrowserWindow.getAllWindows().length,
      })),
    ).toEqual({ ready: true, windowCount: 1 });
    expect(application.process().exitCode).toBeNull();
  } finally {
    if (duplicateProcess && duplicateProcess.exitCode === null) duplicateProcess.kill();
    await application.close();
  }
});

test("packaged renderer uses its exact custom origin for credentialed CORS", async ({
  browserName,
}, testInfo) => {
  void browserName;
  const origins: string[] = [];
  const fixture = createServer((request, response) => {
    origins.push(request.headers.origin ?? "missing");
    response.setHeader("access-control-allow-origin", "orbitchat://app");
    response.setHeader("access-control-allow-credentials", "true");
    response.setHeader("access-control-allow-methods", "GET, OPTIONS");
    response.setHeader("access-control-allow-headers", "authorization");
    if (request.method === "OPTIONS") {
      response.writeHead(204).end();
      return;
    }
    response.writeHead(200, { "content-type": "application/json" });
    response.end(JSON.stringify({ origin: request.headers.origin }));
  });
  fixture.listen(0, "127.0.0.1");
  await once(fixture, "listening");
  const address = fixture.address();
  if (address === null || typeof address === "string")
    throw new Error("CORS fixture did not bind a TCP port");
  const launchEnvironment = { ...process.env };
  delete launchEnvironment.ELECTRON_RUN_AS_NODE;
  const userDataPath = testInfo.outputPath("cors-user-data");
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
    const result = await page.evaluate(async (url) => {
      const response = await fetch(url, {
        credentials: "include",
        headers: { Authorization: "Bearer deterministic-test-token" },
      });
      return { status: response.status, body: await response.text() };
    }, `http://127.0.0.1:${address.port}/cors-probe`);

    expect(result).toEqual({
      status: 200,
      body: '{"origin":"orbitchat://app"}',
    });
    expect(origins).toEqual(["orbitchat://app", "orbitchat://app"]);
  } finally {
    await application.close();
    await new Promise<void>((resolve) => {
      fixture.close(() => resolve());
      fixture.closeAllConnections();
    });
  }
});
