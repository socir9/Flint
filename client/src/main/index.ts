import path from "node:path";
import { pathToFileURL } from "node:url";

import {
  BrowserWindow,
  app,
  ipcMain,
  safeStorage,
  session,
  webContents,
  type BrowserWindowConstructorOptions,
} from "electron";

import {
  hasRemoteDebuggingArgument,
  isElectronTestMode,
  rendererDevelopmentUrl,
} from "./environment.js";
import { registerIpcHandlers } from "./ipc.js";
import { NativeServices } from "./native-services.js";
import {
  isAllowedExternalUrl,
  isAllowedRendererPermission,
  isTrustedRendererUrl,
  shouldAllowDevTools,
} from "./security.js";
import { ProtectedTokenVault } from "./token-vault.js";
import { FileVaultPersistence } from "./vault-persistence.js";

const testMode = isElectronTestMode();
const developmentUrl = rendererDevelopmentUrl();
const packagedRenderer = path.join(app.getAppPath(), "dist", "renderer", "index.html");
const packagedRendererUrl = pathToFileURL(packagedRenderer).href;
const trustedEntries = new Set([packagedRendererUrl, ...(developmentUrl ? [developmentUrl] : [])]);

if (app.isPackaged && hasRemoteDebuggingArgument(process.argv)) {
  throw new Error("Remote debugging is disabled in packaged OrbitChat builds");
}

const protectedStorage = {
  isAvailable: () => safeStorage.isEncryptionAvailable(),
  encrypt: (value: string) => safeStorage.encryptString(value),
  decrypt: (value: Uint8Array) => safeStorage.decryptString(Buffer.from(value)),
};
const tokenVault = new ProtectedTokenVault(
  protectedStorage,
  new FileVaultPersistence(path.join(app.getPath("userData"), "session", "refresh-token.bin")),
);
const nativeServices = new NativeServices(testMode);

function currentDesktopPlatform(): "win32" | "linux" | "darwin" | "unknown" {
  return process.platform === "win32" ||
    process.platform === "linux" ||
    process.platform === "darwin"
    ? process.platform
    : "unknown";
}

export function secureWindowOptions(): BrowserWindowConstructorOptions {
  return {
    width: 1280,
    height: 800,
    minWidth: 720,
    minHeight: 560,
    show: false,
    backgroundColor: "#0e1424",
    autoHideMenuBar: true,
    title: "OrbitChat",
    webPreferences: {
      preload: path.join(import.meta.dirname, "..", "preload", "index.cjs"),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      webSecurity: true,
      allowRunningInsecureContent: false,
      devTools: shouldAllowDevTools(app.isPackaged, testMode),
      spellcheck: true,
    },
  };
}

export async function createWindow(): Promise<BrowserWindow> {
  const window = new BrowserWindow(secureWindowOptions());

  window.webContents.setWindowOpenHandler(({ url }) => {
    if (isAllowedExternalUrl(url)) void nativeServices.openExternal(url);
    return { action: "deny" };
  });
  window.webContents.on("will-navigate", (event, url) => {
    if (!isTrustedRendererUrl(url, trustedEntries)) event.preventDefault();
  });
  window.webContents.on("before-input-event", (event, input) => {
    if (
      !shouldAllowDevTools(app.isPackaged, testMode) &&
      (input.key === "F12" || (input.control && input.shift && input.key === "I"))
    ) {
      event.preventDefault();
    }
  });
  window.once("ready-to-show", () => {
    if (!testMode) window.show();
  });
  if (developmentUrl) await window.loadURL(developmentUrl);
  else await window.loadFile(packagedRenderer);
  await window.webContents.setVisualZoomLevelLimits(1, 3);
  return window;
}

async function start(): Promise<void> {
  app.setAppUserModelId("com.orbitchat.desktop");
  session.defaultSession.setPermissionRequestHandler(
    (webContents, permission, callback, details) => {
      callback(
        isAllowedRendererPermission({
          permission,
          requestingUrl: details.requestingUrl || webContents.getURL(),
          isMainFrame: details.isMainFrame,
          testMode,
          trustedEntries,
        }),
      );
    },
  );
  session.defaultSession.setPermissionCheckHandler((webContents, permission, _origin, details) =>
    isAllowedRendererPermission({
      permission,
      requestingUrl: details.requestingUrl || webContents?.getURL() || "",
      isMainFrame: details.isMainFrame,
      testMode,
      trustedEntries,
    }),
  );
  session.defaultSession.setDisplayMediaRequestHandler((request, callback) => {
    const frameUrl = request.frame?.url ?? "";
    const requestingContents = request.frame ? webContents.fromFrame(request.frame) : undefined;
    const trustedRequest = isAllowedRendererPermission({
      permission: "display-capture",
      requestingUrl: frameUrl,
      isMainFrame: request.frame === requestingContents?.mainFrame,
      testMode,
      trustedEntries,
    });
    if (!trustedRequest || !request.userGesture) {
      callback({});
      return;
    }
    void nativeServices
      .resolveDisplayMediaRequest(request)
      .then(callback)
      .catch(() => callback({}));
  });

  registerIpcHandlers({
    ipcMain,
    trustedEntries,
    nativeServices,
    tokenVault,
    appInfo: {
      name: app.getName(),
      version: app.getVersion(),
      platform: currentDesktopPlatform(),
      testMode,
    },
  });
  await createWindow();
}

app.on("web-contents-created", (_event, contents) => {
  contents.on("will-attach-webview", (event) => event.preventDefault());
});
app.on("window-all-closed", () => app.quit());
app.on("activate", () => {
  if (BrowserWindow.getAllWindows().length === 0) void createWindow();
});

void app
  .whenReady()
  .then(start)
  .catch((error: unknown) => {
    const summary =
      error instanceof Error ? `${error.name}: ${error.message}` : "Unknown startup failure";
    console.error(`[main] OrbitChat startup failed: ${summary}`);
    app.exit(1);
  });
