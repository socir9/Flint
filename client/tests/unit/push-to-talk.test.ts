import { afterEach, describe, expect, it, vi } from "vitest";

import {
  attachPushToTalkListeners,
  formatPushToTalkShortcut,
  pushToTalkShortcutFromEvent,
} from "../../src/renderer/features/calls/push-to-talk";
import { defaultPushToTalkShortcut } from "../../src/renderer/services/livekit/microphone-processing";

afterEach(() => {
  vi.restoreAllMocks();
});

describe("push-to-talk shortcut", () => {
  it("formats supported keys and modifiers for accessible settings copy", () => {
    expect(formatPushToTalkShortcut(defaultPushToTalkShortcut)).toBe("V");
    expect(
      formatPushToTalkShortcut({
        code: "Space",
        control: true,
        shift: true,
        alt: false,
        meta: false,
      }),
    ).toBe("Ctrl + Shift + Space");
  });

  it("captures only supported physical keys and preserves modifiers", () => {
    expect(
      pushToTalkShortcutFromEvent(
        new KeyboardEvent("keydown", { code: "Digit4", ctrlKey: true, shiftKey: true }),
      ),
    ).toEqual({ code: "Digit4", control: true, shift: true, alt: false, meta: false });
    expect(pushToTalkShortcutFromEvent(new KeyboardEvent("keydown", { code: "Escape" }))).toBe(
      undefined,
    );
    expect(
      pushToTalkShortcutFromEvent(new KeyboardEvent("keydown", { code: "KeyV", repeat: true })),
    ).toBeUndefined();
  });

  it("opens only for the exact focused shortcut and closes on keyup", () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    const setActive = vi.fn();
    const cleanup = attachPushToTalkListeners(
      defaultPushToTalkShortcut,
      () => ({
        enabled: true,
        callActive: true,
        microphoneEnabled: true,
        mediaAvailable: true,
        deafened: false,
      }),
      setActive,
    );
    const wrongKey = new KeyboardEvent("keydown", {
      code: "KeyB",
      bubbles: true,
      cancelable: true,
    });
    window.dispatchEvent(wrongKey);
    expect(setActive).not.toHaveBeenCalled();

    const keyDown = new KeyboardEvent("keydown", {
      code: "KeyV",
      bubbles: true,
      cancelable: true,
    });
    window.dispatchEvent(keyDown);
    expect(keyDown.defaultPrevented).toBe(true);
    expect(setActive).toHaveBeenLastCalledWith(true);

    const keyUp = new KeyboardEvent("keyup", { code: "KeyV", bubbles: true, cancelable: true });
    window.dispatchEvent(keyUp);
    expect(keyUp.defaultPrevented).toBe(true);
    expect(setActive).toHaveBeenLastCalledWith(false);
    cleanup();
  });

  it("ignores editable targets and repeats and releases on blur and unmount", () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    const setActive = vi.fn();
    const cleanup = attachPushToTalkListeners(
      defaultPushToTalkShortcut,
      () => ({
        enabled: true,
        callActive: true,
        microphoneEnabled: true,
        mediaAvailable: true,
        deafened: false,
      }),
      setActive,
    );
    const input = document.createElement("input");
    document.body.append(input);
    input.dispatchEvent(
      new KeyboardEvent("keydown", { code: "KeyV", bubbles: true, cancelable: true }),
    );
    expect(setActive).not.toHaveBeenCalled();

    window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyV", cancelable: true }));
    window.dispatchEvent(
      new KeyboardEvent("keydown", { code: "KeyV", repeat: true, cancelable: true }),
    );
    expect(setActive.mock.calls).toEqual([[true]]);
    window.dispatchEvent(new Event("blur"));
    expect(setActive.mock.calls).toEqual([[true], [false]]);
    cleanup();
    input.remove();
  });

  it("releases held PTT on native window blur and removes the subscription", () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    const setActive = vi.fn();
    const removeNativeBlurListener = vi.fn();
    let notifyNativeBlur: () => void = () => undefined;
    const subscribeToNativeBlur = vi.fn((listener: () => void) => {
      notifyNativeBlur = listener;
      return removeNativeBlurListener;
    });
    const cleanup = attachPushToTalkListeners(
      defaultPushToTalkShortcut,
      () => ({
        enabled: true,
        callActive: true,
        microphoneEnabled: true,
        mediaAvailable: true,
        deafened: false,
      }),
      setActive,
      window,
      document,
      subscribeToNativeBlur,
    );

    window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyV", cancelable: true }));
    notifyNativeBlur();
    notifyNativeBlur();

    expect(setActive.mock.calls).toEqual([[true], [false]]);
    cleanup();
    expect(removeNativeBlurListener).toHaveBeenCalledOnce();
  });

  it("fails closed when focus, call, microphone, or deafen state is unsafe", () => {
    const setActive = vi.fn();
    const state = {
      enabled: true,
      callActive: true,
      microphoneEnabled: true,
      mediaAvailable: true,
      deafened: false,
    };
    const focused = vi.spyOn(document, "hasFocus").mockReturnValue(false);
    const cleanup = attachPushToTalkListeners(defaultPushToTalkShortcut, () => state, setActive);
    window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyV" }));
    expect(setActive).not.toHaveBeenCalled();

    focused.mockReturnValue(true);
    state.deafened = true;
    window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyV" }));
    expect(setActive).not.toHaveBeenCalled();
    cleanup();
  });

  it("fails closed while microphone media monitoring is unavailable", () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    const setActive = vi.fn();
    const state = {
      enabled: true,
      callActive: true,
      microphoneEnabled: true,
      mediaAvailable: false,
      deafened: false,
    };
    const cleanup = attachPushToTalkListeners(defaultPushToTalkShortcut, () => state, setActive);

    window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyV", cancelable: true }));
    expect(setActive).not.toHaveBeenCalled();

    state.mediaAvailable = true;
    window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyV", cancelable: true }));
    expect(setActive).toHaveBeenLastCalledWith(true);
    cleanup();
  });

  it("releases immediately when the document becomes hidden", () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    const setActive = vi.fn();
    const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(false);
    const cleanup = attachPushToTalkListeners(
      defaultPushToTalkShortcut,
      () => ({
        enabled: true,
        callActive: true,
        microphoneEnabled: true,
        mediaAvailable: true,
        deafened: false,
      }),
      setActive,
    );
    window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyV", cancelable: true }));
    hidden.mockReturnValue(true);
    document.dispatchEvent(new Event("visibilitychange"));
    expect(setActive.mock.calls).toEqual([[true], [false]]);
    cleanup();
  });

  it("releases a held key during call-view cleanup", () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    const setActive = vi.fn();
    const cleanup = attachPushToTalkListeners(
      defaultPushToTalkShortcut,
      () => ({
        enabled: true,
        callActive: true,
        microphoneEnabled: true,
        mediaAvailable: true,
        deafened: false,
      }),
      setActive,
    );

    window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyV", cancelable: true }));
    cleanup();

    expect(setActive.mock.calls).toEqual([[true], [false]]);
  });
});
