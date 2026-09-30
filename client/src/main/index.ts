import { createGpuDiagnosticsReader } from "./gpu-diagnostics.js";
import { packageStartupSmokeBuildId } from "./package-startup-smoke-build.generated.js";
import { updateBuildConfig } from "./update-build-config.generated.js";
import { randomUUID } from "node:crypto";
import path from "node:path";
import { existsSync } from "node:fs";

import {
  BrowserWindow,
  Menu,
  Tray,
  app,
  ipcMain,
  nativeImage,
  net,
  protocol,
  safeStorage,
  shell,
  session,
  webContents,
  type BrowserWindowConstructorOptions,
} from "electron";

import {
  hasPackageStartupSmokeArgument,
  hasRemoteDebuggingArgument,
  getFreshPackageStartupSmokeProfileIdentity,
  isElectronTestMode,
  isIsolatedDisplayTest,
  isPackageStartupSmokeMode,
  isPackageStartupSmokeProfileIdentityUnchanged,
  isTestTrayEnabled,
  PACKAGE_STARTUP_SMOKE_MARKER,
  PACKAGE_STARTUP_SMOKE_PROFILE_ENV,
  rendererDevelopmentUrl,
} from "./environment.js";
import { registerIpcHandlers } from "./ipc.js";
import { NativeServices } from "./native-services.js";
import { DesktopLifecycleController } from "./desktop-lifecycle.js";
import { DesktopPreferencesStore } from "./desktop-preferences.js";
import { createDesktopTrayMenu, type DesktopTrayAction } from "./desktop-tray-menu.js";
import { initializeNativeTray } from "./desktop-tray-runtime.js";
import { ipcChannels, type DesktopStateSnapshot } from "../shared/ipc.js";
import { supplementalOzonePlatform, usesWaylandPortal } from "./linux-display.js";
import { observePackageInput } from "./package-input-probe.js";
import { observePackagedShare, shouldObservePackagedShare } from "./package-share-probe.js";
import {
  isAllowedExternalUrl,
  isAllowedRendererPermission,
  isTrustedRendererUrl,
  shouldAllowDevTools,
} from "./security.js";
import { ProtectedTokenVault } from "./token-vault.js";
import { FileVaultPersistence } from "./vault-persistence.js";
import { detectUpdateDistribution } from "./updater/distribution.js";
import { ElectronNsisUpdateBackend } from "./updater/nsis-updater.js";
import { UpdateController } from "./updater/controller.js";
import {
  createPackagedRendererHandler,
  packagedRendererScheme,
  packagedRendererUrl as packagedRendererAppUrl,
  registerPackagedRendererScheme,
} from "./packaged-renderer-protocol.js";

registerPackagedRendererScheme(protocol);

const packageStartupSmokeRequested = hasPackageStartupSmokeArgument(process.argv);
const fullElectronTestMode = isElectronTestMode(app.isPackaged);
const productionUserDataPath = app.getPath("userData");
const packageStartupSmokeCandidate = isPackageStartupSmokeMode(
  app.isPackaged,
  process.resourcesPath,
  productionUserDataPath,
  process.argv,
  packageStartupSmokeBuildId,
);
const packageStartupSmokeProfileIdentity = packageStartupSmokeCandidate
  ? getFreshPackageStartupSmokeProfileIdentity(
      process.env[PACKAGE_STARTUP_SMOKE_PROFILE_ENV] ?? "",
      productionUserDataPath,
    )
  : null;
const packageStartupSmokeMode =
  packageStartupSmokeCandidate && packageStartupSmokeProfileIdentity !== null;
const runtimeMode = fullElectronTestMode
  ? "test"
  : packageStartupSmokeMode
    ? "packaged-startup-smoke"
    : "production";
const testMode = runtimeMode === "test";
const testTrayEnabled = isTestTrayEnabled(app.isPackaged);
const supplementalPlatform = supplementalOzonePlatform(
  process.platform,
  process.env,
  app.commandLine.hasSwitch("ozone-platform"),
);
if (supplementalPlatform) app.commandLine.appendSwitch("ozone-platform", supplementalPlatform);
if (packageStartupSmokeMode) {
  app.setPath("userData", process.env[PACKAGE_STARTUP_SMOKE_PROFILE_ENV]!);
  if (
    !isPackageStartupSmokeProfileIdentityUnchanged(
      app.getPath("userData"),
      productionUserDataPath,
      packageStartupSmokeProfileIdentity,
    )
  )
    throw new Error("Packaged startup smoke profile changed before Electron path setup");
}
if (testMode && process.env.CI === "1" && process.env.ORBITCHAT_TEST_USER_DATA) {
  app.setPath("userData", path.resolve(process.env.ORBITCHAT_TEST_USER_DATA));
}
const hasSingleInstanceLock = app.requestSingleInstanceLock();
const syntheticMedia =
  testMode &&
  process.env.CI === "1" &&
  app.commandLine.hasSwitch("use-fake-device-for-media-stream") &&
  app.commandLine.hasSwitch("use-fake-ui-for-media-stream");
const isolatedDisplay = isIsolatedDisplayTest(
  process.env,
  process.platform,
  existsSync("/run/orbitchat-isolated-display"),
);
const developmentUrl = rendererDevelopmentUrl();
const packagedRenderer = path.join(app.getAppPath(), "dist", "renderer", "index.html");
const packagedRendererRoot = path.dirname(packagedRenderer);
const trustedEntries = new Set([
  packagedRendererAppUrl,
  ...(developmentUrl ? [developmentUrl] : []),
]);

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
const desktopPreferences = new DesktopPreferencesStore(
  path.join(app.getPath("userData"), "desktop-preferences.json"),
);
const nativeServices = new NativeServices(
  testMode,
  isolatedDisplay,
  usesWaylandPortal(
    process.platform,
    process.env,
    app.commandLine.getSwitchValue("ozone-platform"),
  ),
);
let tray: Tray | null = null;
type TrayMenuItem = ReturnType<typeof createDesktopTrayMenu>[number];
type TrayMenuSnapshotItem = {
  label?: string;
  type?: string;
  enabled: boolean;
  checked?: boolean;
  submenu?: TrayMenuSnapshotItem[];
};
interface TestTrayAdapter {
  getMenu(): TrayMenuSnapshotItem[];
  activate(label: string): boolean;
}
let testTrayMenu: TrayMenuItem[] | null = null;
const updateControllerRef: { current: UpdateController | null } = { current: null };
let desktopState: DesktopStateSnapshot = {
  authenticated: false,
  presence: "online",
  callActive: false,
  microphoneEnabled: false,
  deafened: false,
};
const pushToTalkReleaseWaiters = new Map<
  string,
  { senderId: number; resolve: (released: boolean) => void; timer: NodeJS.Timeout }
>();
const desktopLifecycle = new DesktopLifecycleController({
  closeToTrayEnabled: () => desktopPreferences.getCloseToTray(),
  trayAvailable: () => isTrayAvailable(),
  beforeHide: () => {
    const window = BrowserWindow.getAllWindows()[0];
    if (!window || window.webContents.isDestroyed()) return Promise.resolve(false);
    const requestId = randomUUID();
    return new Promise<boolean>((resolve) => {
      const timer = setTimeout(() => {
        pushToTalkReleaseWaiters.delete(requestId);
        resolve(false);
      }, 2_000);
      pushToTalkReleaseWaiters.set(requestId, {
        senderId: window.webContents.id,
        resolve,
        timer,
      });
      window.webContents.send(ipcChannels.desktopAction, {
        type: "release-push-to-talk",
        requestId,
      });
    });
  },
  cleanup: () => {
    for (const waiter of pushToTalkReleaseWaiters.values()) {
      clearTimeout(waiter.timer);
      waiter.resolve(false);
    }
    pushToTalkReleaseWaiters.clear();
    const activeUpdateController = updateControllerRef.current;
    activeUpdateController?.stopAutomaticChecks();
    void activeUpdateController?.cancelUpdate();
    tray?.destroy();
    tray = null;
  },
  quitApp: () => app.quit(),
});

const updateDistribution = detectUpdateDistribution({
  isPackaged: app.isPackaged,
  platform: process.platform,
  architecture: process.arch,
  executablePath: process.execPath,
  environment: process.env,
});
const nsisUpdateBackend =
  app.isPackaged && updateDistribution === "windows-nsis" && updateBuildConfig.sourceUrl
    ? new ElectronNsisUpdateBackend(
        app,
        updateBuildConfig.sourceUrl,
        app.getPath("userData"),
        process.resourcesPath,
      )
    : undefined;
const updateController = new UpdateController({
  sourceUrl: updateBuildConfig.sourceUrl,
  trustedKeys: updateBuildConfig.trustedKeys,
  currentVersion: app.getVersion(),
  distribution: updateDistribution,
  userDataPath: app.getPath("userData"),
  ...(nsisUpdateBackend ? { nsisUpdater: nsisUpdateBackend } : {}),
  showVerifiedPackage: async (filePath) => {
    shell.showItemInFolder(filePath);
  },
  beginUpdateRestart: () => desktopLifecycle.beforeQuit(),
});
updateControllerRef.current = updateController;

function acknowledgePushToTalkRelease(senderId: number, requestId: string): boolean {
  const waiter = pushToTalkReleaseWaiters.get(requestId);
  if (!waiter || waiter.senderId !== senderId) return false;
  clearTimeout(waiter.timer);
  pushToTalkReleaseWaiters.delete(requestId);
  waiter.resolve(true);
  return true;
}

function openOrCreateWindow(): void {
  const window = BrowserWindow.getAllWindows()[0];
  if (window) desktopLifecycle.openWindow(window);
  else void createWindow();
}

function isTrayAvailable(): boolean {
  return tray !== null || testTrayEnabled;
}

function dispatchTrayAction(action: DesktopTrayAction): void {
  const window = BrowserWindow.getAllWindows()[0];
  if (window && !window.webContents.isDestroyed())
    window.webContents.send(ipcChannels.desktopAction, action);
}

function trayMenuTemplate(): TrayMenuItem[] {
  return createDesktopTrayMenu(desktopState, {
    open: openOrCreateWindow,
    dispatch: dispatchTrayAction,
    quit: () => desktopLifecycle.quit(),
  });
}

function snapshotTrayMenu(items: TrayMenuItem[]): TrayMenuSnapshotItem[] {
  return items.map((item) => ({
    ...("label" in item && typeof item.label === "string" ? { label: item.label } : {}),
    ...("type" in item && item.type ? { type: item.type } : {}),
    enabled: item.enabled !== false,
    ...("checked" in item && typeof item.checked === "boolean" ? { checked: item.checked } : {}),
    ...("submenu" in item && Array.isArray(item.submenu)
      ? { submenu: snapshotTrayMenu(item.submenu) }
      : {}),
  }));
}

function findTrayMenuItem(
  items: TrayMenuItem[],
  label: string,
  parentEnabled = true,
): { item: TrayMenuItem; enabled: boolean } | undefined {
  for (const item of items) {
    const enabled = parentEnabled && item.enabled !== false;
    if ("label" in item && item.label === label) return { item, enabled };
    if ("submenu" in item && Array.isArray(item.submenu)) {
      const found = findTrayMenuItem(item.submenu, label, enabled);
      if (found) return found;
    }
  }
  return undefined;
}

function refreshTrayMenu(): void {
  if (!tray && !testTrayEnabled) return;
  const template = trayMenuTemplate();
  if (testTrayEnabled) testTrayMenu = template;
  tray?.setContextMenu(Menu.buildFromTemplate(template));
}

if (testTrayEnabled) {
  const testTrayAdapter: TestTrayAdapter = {
    getMenu: () => (testTrayMenu ? snapshotTrayMenu(testTrayMenu) : []),
    activate: (label) => {
      const found = testTrayMenu && findTrayMenuItem(testTrayMenu, label);
      if (!found || !found.enabled || !("click" in found.item) || !found.item.click) return false;
      (found.item.click as unknown as () => void)();
      return true;
    },
  };
  Object.defineProperty(app, "__orbitChatTestTray", { value: testTrayAdapter });
}

function updateDesktopState(state: DesktopStateSnapshot): void {
  desktopState = state;
  refreshTrayMenu();
}

function initializeTray(): void {
  if (runtimeMode !== "production") {
    if (testTrayEnabled) refreshTrayMenu();
    return;
  }
  tray = initializeNativeTray({
    platform: process.platform,
    isPackaged: app.isPackaged,
    appPath: app.getAppPath(),
    resourcesPath: process.resourcesPath,
    createImage: (iconPath) => nativeImage.createFromPath(iconPath),
    createTray: (icon) => new Tray(icon),
    buildContextMenu: () => Menu.buildFromTemplate(trayMenuTemplate()),
    openWindow: openOrCreateWindow,
    setToolTip: (nativeTray, toolTip) => nativeTray.setToolTip(toolTip),
    setOpenHandlers: (nativeTray, openWindow) => {
      nativeTray.on("click", openWindow);
      nativeTray.on("double-click", openWindow);
    },
    setContextMenu: (nativeTray, menu) => nativeTray.setContextMenu(menu),
    destroyTray: (nativeTray) => nativeTray.destroy(),
    onUnavailable: (error) => {
      console.warn(`[main] System tray is unavailable: ${error.message}`);
    },
  });
}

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
      // Hidden CI windows must keep synthetic media and adaptive subscriptions active.
      ...(testMode ? { backgroundThrottling: false } : {}),
    },
  };
}

let creatingWindow: Promise<BrowserWindow> | undefined;

export function createWindow(): Promise<BrowserWindow> {
  const existing = BrowserWindow.getAllWindows()[0];
  if (existing) return Promise.resolve(existing);
  if (creatingWindow) return creatingWindow;
  const pending = createWindowInternal();
  creatingWindow = pending;
  void pending.then(
    () => {
      if (creatingWindow === pending) creatingWindow = undefined;
    },
    () => {
      if (creatingWindow === pending) creatingWindow = undefined;
    },
  );
  return pending;
}

async function createWindowInternal(): Promise<BrowserWindow> {
  const window = new BrowserWindow(secureWindowOptions());
  window.on("close", (event) => {
    void desktopLifecycle.handleWindowClose(event, window);
  });
  window.on("blur", () => {
    if (!window.webContents.isDestroyed())
      window.webContents.send(ipcChannels.desktopWindowBlur, {});
  });
  if (testMode && !(isolatedDisplay && process.env.ORBITCHAT_AUDIO_E2E === "1"))
    window.webContents.setAudioMuted(true);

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
  if (developmentUrl) await window.loadURL(developmentUrl);
  else await window.loadURL(packagedRendererAppUrl);
  // A hidden native Wayland surface may not receive the initial frame callback
  // needed for ready-to-show. Map after loading instead of waiting indefinitely.
  if (
    runtimeMode === "production" ||
    (isolatedDisplay && app.isPackaged && process.env.ORBITCHAT_PACKAGE_INPUT === "1")
  )
    window.show();
  await window.webContents.setVisualZoomLevelLimits(1, 3);
  if (
    app.isPackaged &&
    shouldObservePackagedShare(
      process.env,
      process.platform,
      existsSync("/run/orbitchat-isolated-display"),
    )
  )
    observePackagedShare(window);
  if (isolatedDisplay && app.isPackaged && process.env.ORBITCHAT_PACKAGE_INPUT === "1")
    observePackageInput(window);
  if (testMode && process.env.CI === "1") {
    const preferences = (
      window.webContents as typeof window.webContents & {
        getLastWebPreferences(): {
          sandbox?: boolean;
          contextIsolation?: boolean;
          nodeIntegration?: boolean;
        };
      }
    ).getLastWebPreferences();
    let rendering;
    if (isolatedDisplay) {
      // GPU capability is lazy until a context actually renders. Measure it only
      // in the owned test display; never enable APIs or substitute driver results.
      const probe =
        process.env.ORBITCHAT_RENDER_PROFILE === "gpu"
          ? ((await window.webContents.executeJavaScript(`(() => {
            const canvas = document.createElement("canvas");
            canvas.width = canvas.height = 16;
            const gl = canvas.getContext("webgl2");
            if (!gl) return { renderer: "", pixel: [] };
            const debug = gl.getExtension("WEBGL_debug_renderer_info");
            gl.clearColor(0.25, 0.5, 0.75, 1);
            gl.clear(gl.COLOR_BUFFER_BIT);
            const pixel = new Uint8Array(4);
            gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
            return { renderer: debug ? String(gl.getParameter(debug.UNMASKED_RENDERER_WEBGL)) : "", pixel: Array.from(pixel) };
          })()`)) as { renderer: string; pixel: number[] })
          : undefined;
      const info = await Promise.race([
        app.getGPUInfo("complete").catch(() => null),
        new Promise<null>((resolve) => {
          const timer = setTimeout(() => resolve(null), 3000);
          timer.unref();
        }),
      ]);
      const auxiliary = (info as { auxAttributes?: { glRenderer?: string } } | null)?.auxAttributes;
      rendering = {
        gpuDisabled: app.commandLine.hasSwitch("disable-gpu"),
        features: app.getGPUFeatureStatus(),
        renderer: (probe?.renderer || auxiliary?.glRenderer || "").slice(0, 240),
        ...(probe ? { pixel: probe.pixel } : {}),
      };
    }
    console.info(
      "ORBITCHAT_TEST_READY " +
        JSON.stringify({
          packaged: app.isPackaged,
          platform: process.platform,
          hidden: !window.isVisible(),
          sandbox: preferences.sandbox,
          contextIsolation: preferences.contextIsolation,
          nodeIntegration: preferences.nodeIntegration,
          version: app.getVersion(),
          ...(rendering ? { rendering } : {}),
        }),
    );
  }
  if (packageStartupSmokeMode) {
    const preferences = (
      window.webContents as typeof window.webContents & {
        getLastWebPreferences(): {
          sandbox?: boolean;
          contextIsolation?: boolean;
          nodeIntegration?: boolean;
          webSecurity?: boolean;
        };
      }
    ).getLastWebPreferences();
    console.info(
      "ORBITCHAT_PACKAGE_STARTUP_SMOKE_READY " +
        JSON.stringify({
          packaged: app.isPackaged,
          platform: process.platform,
          hidden: !window.isVisible(),
          sandbox: preferences.sandbox,
          contextIsolation: preferences.contextIsolation,
          nodeIntegration: preferences.nodeIntegration,
          webSecurity: preferences.webSecurity,
          rendererLoaded: isTrustedRendererUrl(window.webContents.getURL(), trustedEntries),
          resourcesResolved:
            existsSync(packagedRenderer) &&
            existsSync(path.join(process.resourcesPath, PACKAGE_STARTUP_SMOKE_MARKER)) &&
            packageStartupSmokeBuildId !== null,
          version: app.getVersion(),
        }),
    );
    setTimeout(() => app.quit(), 1_000);
  }
  if (isolatedDisplay && app.isPackaged && process.env.ORBITCHAT_PACKAGE_INPUT === "1") {
    const preferences = (
      window.webContents as typeof window.webContents & {
        getLastWebPreferences(): {
          sandbox?: boolean;
          contextIsolation?: boolean;
          nodeIntegration?: boolean;
          webSecurity?: boolean;
        };
      }
    ).getLastWebPreferences();
    console.info(
      "ORBITCHAT_PACKAGE_INPUT_READY " +
        JSON.stringify({
          packaged: app.isPackaged,
          hidden: !window.isVisible(),
          sandbox: preferences.sandbox,
          contextIsolation: preferences.contextIsolation,
          nodeIntegration: preferences.nodeIntegration,
          webSecurity: preferences.webSecurity,
          testMode,
          rendererLoaded: isTrustedRendererUrl(window.webContents.getURL(), trustedEntries),
        }),
    );
  }
  return window;
}

async function start(): Promise<void> {
  app.setAppUserModelId("com.orbitchat.desktop");
  if (!developmentUrl)
    protocol.handle(
      packagedRendererScheme,
      createPackagedRendererHandler(packagedRendererRoot, (fileUrl) => net.fetch(fileUrl)),
    );
  await desktopPreferences.load();
  await updateController.cleanupStaleStaging();
  updateController.startAutomaticChecks();
  initializeTray();
  session.defaultSession.setPermissionRequestHandler(
    (webContents, permission, callback, details) => {
      callback(
        isAllowedRendererPermission({
          permission,
          requestingUrl: details.requestingUrl || webContents.getURL(),
          isMainFrame: details.isMainFrame,
          testMode,
          syntheticMedia,
          isolatedDisplay,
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
      syntheticMedia,
      isolatedDisplay,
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
      syntheticMedia,
      isolatedDisplay,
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
    getGpuDiagnostics: createGpuDiagnosticsReader(app, currentDesktopPlatform()),
    ipcMain,
    trustedEntries,
    nativeServices,
    tokenVault,
    desktopPreferences,
    isTrayAvailable,
    updateDesktopState,
    acknowledgePushToTalkRelease,
    updateController,
    broadcastUpdateState: (state) => {
      for (const window of BrowserWindow.getAllWindows()) {
        if (!window.webContents.isDestroyed())
          window.webContents.send(ipcChannels.updateState, state);
      }
    },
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
app.on("before-quit", () => desktopLifecycle.beforeQuit());
app.on("activate", () => {
  if (packageStartupSmokeMode) return;
  const window = BrowserWindow.getAllWindows()[0];
  if (window) desktopLifecycle.openWindow(window);
  else void createWindow();
});

if (!hasSingleInstanceLock) {
  app.quit();
} else {
  app.on("second-instance", () => {
    if (testMode || packageStartupSmokeMode) return;
    openOrCreateWindow();
  });
  void app
    .whenReady()
    .then(() => {
      if (app.isPackaged && packageStartupSmokeRequested && !packageStartupSmokeMode)
        throw new Error("Packaged startup smoke request rejected by runtime guards");
      if (
        packageStartupSmokeMode &&
        !isPackageStartupSmokeProfileIdentityUnchanged(
          app.getPath("userData"),
          productionUserDataPath,
          packageStartupSmokeProfileIdentity,
        )
      )
        throw new Error("Packaged startup smoke profile changed before app startup");
      return start();
    })
    .catch((error: unknown) => {
      const summary =
        error instanceof Error ? `${error.name}: ${error.message}` : "Unknown startup failure";
      console.error(`[main] OrbitChat startup failed: ${summary}`);
      app.exit(1);
    });
}
