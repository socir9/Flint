import type { BrowserWindow } from "electron";

/** Read-only observations, called only in the marked isolated packaged test. */
export function observePackageInput(window: BrowserWindow): void {
  let busy = false;
  let previous = "";
  const timer = setInterval(() => {
    if (busy || window.isDestroyed()) return;
    busy = true;
    void window.webContents
      .executeJavaScript(
        `(() => {
        const input = document.querySelector('input[name="identifier"]');
        const registration = document.querySelector('input[name="displayName"]');
        return {
          formReady: !!input,
          keyboard: input?.value === 'orbit-wayland-keyboard',
          mouse: !!registration,
          validation: !!input?.matches(':user-invalid'),
          focused: document.activeElement === input
        };
      })()`,
      )
      .then((observation: unknown) => {
        const next = JSON.stringify(observation);
        if (next !== previous) console.info("ORBITCHAT_INPUT_STATE " + next);
        previous = next;
      })
      .catch(() => undefined)
      .finally(() => {
        busy = false;
      });
  }, 200);
  timer.unref();
  window.once("closed", () => clearInterval(timer));
}
