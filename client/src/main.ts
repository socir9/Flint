import { BrowserWindow, app, shell } from "electron";
import path from "node:path";

const allowedExternalOrigins = new Set(["https://orbitchat.example"]);
export function createWindow(): BrowserWindow {
  const window = new BrowserWindow({show: false, webPreferences: {contextIsolation: true, nodeIntegration: false, sandbox: true, preload: path.join(import.meta.dirname, "preload.js")}});
  window.webContents.setWindowOpenHandler(({ url }) => {
    if (allowedExternalOrigins.has(new URL(url).origin)) void shell.openExternal(url);
    return { action: "deny" };
  });
  window.webContents.on("will-navigate", (event) => event.preventDefault());
  return window;
}
if (!process.env.ELECTRON_TEST_MODE) app.whenReady().then(createWindow);
