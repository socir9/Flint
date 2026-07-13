import path from "node:path";
import { writeFile } from "node:fs/promises";

import { _electron as electron, expect, test } from "@playwright/test";

test("starts a hidden secure window with deterministic native adapters", async ({
  browserName,
}, testInfo) => {
  void browserName;
  const mainLog: string[] = [];
  const application = await electron.launch({
    args: ["."],
    cwd: path.resolve(import.meta.dirname, "../../.."),
    env: {
      ...process.env,
      CI: "1",
      ELECTRON_TEST_MODE: "1",
      PLAYWRIGHT_HTML_OPEN: "never",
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
        notificationShown: await window.orbitChat.showNotification({
          title: "Test",
          body: "Hidden",
        }),
      };
    });
    expect(platform.keys).toEqual([
      "clearSession",
      "getAppInfo",
      "getSessionStatus",
      "listScreenSources",
      "openExternal",
      "pickFiles",
      "readFileChunk",
      "saveFile",
      "showNotification",
    ]);
    expect(platform.files[0]?.name).toBe("orbit-note.txt");
    expect(platform.sources[0]?.name).toBe("Synthetic color bars");
    expect(platform.notificationShown).toBe(false);
  } finally {
    await writeFile(testInfo.outputPath("electron-main.log"), mainLog.join(""), "utf8");
    await application.close();
  }
});
