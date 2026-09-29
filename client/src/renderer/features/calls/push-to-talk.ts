import type { PushToTalkShortcut } from "../../domain/models";
import { pushToTalkShortcutSchema } from "../../services/livekit/microphone-processing";

export interface PushToTalkRuntimeState {
  enabled: boolean;
  callActive: boolean;
  microphoneEnabled: boolean;
  mediaAvailable: boolean;
  deafened: boolean;
}

export function formatPushToTalkShortcut(shortcut: PushToTalkShortcut): string {
  const modifiers = [
    ...(shortcut.control ? ["Ctrl"] : []),
    ...(shortcut.shift ? ["Shift"] : []),
    ...(shortcut.alt ? ["Alt"] : []),
    ...(shortcut.meta ? ["Meta"] : []),
  ];
  const key =
    shortcut.code === "Space"
      ? "Space"
      : shortcut.code.startsWith("Key")
        ? shortcut.code.slice(3)
        : shortcut.code.startsWith("Digit")
          ? shortcut.code.slice(5)
          : shortcut.code;
  return [...modifiers, key].join(" + ");
}

export function pushToTalkShortcutFromEvent(event: KeyboardEvent): PushToTalkShortcut | undefined {
  if (event.repeat) return undefined;
  const parsed = pushToTalkShortcutSchema.safeParse({
    code: event.code,
    control: event.ctrlKey,
    shift: event.shiftKey,
    alt: event.altKey,
    meta: event.metaKey,
  });
  return parsed.success ? parsed.data : undefined;
}

function isEditableTarget(target: EventTarget | null): boolean {
  if (!target || typeof (target as Element).closest !== "function") return false;
  return (
    (target as Element).closest(
      'input, textarea, select, [role="textbox"], [contenteditable]:not([contenteditable="false"])',
    ) !== null
  );
}

function matchesShortcut(event: KeyboardEvent, shortcut: PushToTalkShortcut): boolean {
  return (
    event.code === shortcut.code &&
    event.ctrlKey === shortcut.control &&
    event.shiftKey === shortcut.shift &&
    event.altKey === shortcut.alt &&
    event.metaKey === shortcut.meta
  );
}

export function attachPushToTalkListeners(
  shortcut: PushToTalkShortcut,
  getState: () => PushToTalkRuntimeState,
  setActive: (active: boolean) => void | Promise<void>,
  targetWindow: Window = window,
  targetDocument: Document = document,
  subscribeToNativeBlur?: (listener: () => void) => () => void,
): () => void {
  let held = false;
  const publish = (active: boolean) => {
    void Promise.resolve(setActive(active)).catch(() => undefined);
  };
  const release = () => {
    if (!held) return;
    held = false;
    publish(false);
  };
  const isEligible = () => {
    const state = getState();
    return (
      state.enabled &&
      state.callActive &&
      state.microphoneEnabled &&
      state.mediaAvailable &&
      !state.deafened &&
      !targetDocument.hidden &&
      targetDocument.visibilityState === "visible" &&
      targetDocument.hasFocus()
    );
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (!isEligible()) {
      release();
      return;
    }
    if (!matchesShortcut(event, shortcut)) return;
    if (isEditableTarget(event.target)) {
      release();
      return;
    }
    if (event.repeat || held) return;
    event.preventDefault();
    held = true;
    publish(true);
  };
  const onKeyUp = (event: KeyboardEvent) => {
    if (held && event.code === shortcut.code) {
      event.preventDefault();
      release();
    }
  };
  const onBlur = () => release();
  const removeNativeBlurListener = subscribeToNativeBlur?.(onBlur);
  const onVisibilityChange = () => {
    if (targetDocument.hidden || targetDocument.visibilityState !== "visible") release();
  };

  targetWindow.addEventListener("keydown", onKeyDown, true);
  targetWindow.addEventListener("keyup", onKeyUp, true);
  targetWindow.addEventListener("blur", onBlur);
  targetDocument.addEventListener("visibilitychange", onVisibilityChange);
  return () => {
    targetWindow.removeEventListener("keydown", onKeyDown, true);
    targetWindow.removeEventListener("keyup", onKeyUp, true);
    targetWindow.removeEventListener("blur", onBlur);
    targetDocument.removeEventListener("visibilitychange", onVisibilityChange);
    removeNativeBlurListener?.();
    release();
  };
}
