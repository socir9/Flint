import type { BrowserWindow } from "electron";

/** Passive test telemetry only; never changes permissions or accepts commands. */
export function shouldObservePackagedShare(
  env: NodeJS.ProcessEnv,
  platform: NodeJS.Platform,
  marker: boolean,
): boolean {
  return (
    platform === "linux" &&
    marker &&
    env.CI === "1" &&
    env.ELECTRON_TEST_MODE === "0" &&
    env.ORBITCHAT_PACKAGE_SCREEN_SHARE === "1" &&
    env.ORBITCHAT_TEST_DISPLAY === "isolated-wayland" &&
    env.XDG_SESSION_TYPE === "wayland" &&
    /^wayland-[0-9]+$/.test(env.WAYLAND_DISPLAY ?? "") &&
    !env.DISPLAY
  );
}

export function observePackagedShare(window: BrowserWindow): void {
  let busy = false;
  const preferences = (
    window.webContents as typeof window.webContents & {
      getLastWebPreferences(): {
        sandbox?: boolean;
        contextIsolation?: boolean;
        nodeIntegration?: boolean;
      };
    }
  ).getLastWebPreferences();
  console.info(
    "ORBITCHAT_SHARE_SECURITY " +
      JSON.stringify({
        sandbox: preferences.sandbox,
        contextIsolation: preferences.contextIsolation,
        nodeIntegration: preferences.nodeIntegration,
      }),
  );
  const timer = setInterval(() => {
    if (busy || window.isDestroyed()) return;
    busy = true;
    void window.webContents
      .executeJavaScript(
        `(() => {
      const controls = {};
      const rect = (key, el) => {
        if (!el || el.disabled) return;
        const r = el.getBoundingClientRect();
        if (r.width && r.height) controls[key] = [r.x + r.width / 2, r.y + r.height / 2];
      };
      rect("identifier", document.querySelector('input[name="identifier"]'));
      rect("password", document.querySelector('input[name="password"]'));
      rect("login", document.querySelector('.auth-submit'));
      rect("server", document.querySelector('[aria-label="Portal verification"]'));
      rect("voice", [...document.querySelectorAll('.channel-nav a')].find(x => x.textContent.trim() === "portal-room"));
      for (const [key, text] of Object.entries({
        join: "Join room", share: "Share screen", stop: "Stop sharing", start: "Start sharing"
      })) rect(key, [...document.querySelectorAll("button")].find(x => x.textContent.trim() === text));
      rect("source", document.querySelector('.source-grid [role="radio"]'));
      const video = document.querySelector(".screen-share-stage video");
      let hash = 0, decoded = 0;
      if (video && video.readyState >= 2) {
        decoded = video.getVideoPlaybackQuality().totalVideoFrames;
        const canvas = document.createElement("canvas");
        canvas.width = canvas.height = 32;
        const ctx = canvas.getContext("2d", {willReadFrequently: true});
        ctx.drawImage(video, 0, 0, 32, 32);
        for (const value of ctx.getImageData(0, 0, 32, 32).data) hash = ((hash * 31) + value) >>> 0;
      }
      return {
        controls, video: !!video, decoded, hash,
        error: [...document.querySelectorAll('[role="alert"]')].some(x => /cancelled or denied|could not start|PipeWire|portal/i.test(x.textContent)),
        liveTrack: !!video?.srcObject?.getVideoTracks().some(x => x.readyState === "live")
      };
    })()`,
      )
      .then((result: unknown) => console.info("ORBITCHAT_SHARE_STATE " + JSON.stringify(result)))
      .catch(() => undefined)
      .finally(() => {
        busy = false;
      });
  }, 250);
  timer.unref();
  window.once("closed", () => clearInterval(timer));
}
