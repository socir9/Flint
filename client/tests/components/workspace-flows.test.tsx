import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { App } from "../../src/renderer/App";
import type { DesktopAction } from "../../src/shared/ipc";
import { createMockServices } from "../../src/renderer/services/context";
import { LiveKitCallAdapter } from "../../src/renderer/services/livekit/LiveKitCallAdapter";
import { defaultMicrophoneProcessing } from "../../src/renderer/services/livekit/microphone-processing";
import { DeterministicMockClient } from "../../src/renderer/services/mock/DeterministicMockClient";
import {
  createFixtureSnapshot,
  currentUser,
  people,
} from "../../src/renderer/services/mock/fixtures";
import { readNotificationPolicies, useNotifications } from "../../src/renderer/state/notifications";

async function renderAndLogin(services = createMockServices()) {
  window.location.hash = "#/auth";
  const user = userEvent.setup();
  const view = render(<App services={services} />);
  await user.type(await screen.findByLabelText("Email or username"), "ada");
  await user.type(screen.getByLabelText("Password"), "orbit-demo");
  const signInButtons = screen.getAllByRole("button", { name: /^Sign in$/u });
  // The mode switch has the same text; the submit button carries the product button class.
  const authSubmit = signInButtons.find((button) => button.classList.contains("auth-submit"));
  expect(authSubmit).toBeDefined();
  await user.click(authSubmit!);
  await screen.findByRole("heading", { name: /All friends/u });
  return { user, services, ...view };
}

describe("authenticated workspace components", () => {
  beforeEach(() => {
    window.location.hash = "#/auth";
  });

  it("configures private, persistent notification overrides per account and source", async () => {
    useNotifications.setState({ policies: {}, storageError: false });
    const { user } = await renderAndLogin();
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("link", { name: "Notifications" }));
    const enabled = await screen.findByRole("checkbox", {
      name: "Desktop notifications",
    });
    expect(enabled).not.toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Message previews" })).not.toBeChecked();
    await user.click(enabled);
    await user.selectOptions(screen.getByLabelText("Notification source"), "dm:dm-niko");
    await user.selectOptions(screen.getByLabelText("Notify for"), "none");
    expect(readNotificationPolicies()[currentUser.id]?.overrides["dm:dm-niko"]).toBe("none");
    await user.selectOptions(screen.getByLabelText("Notify for"), "inherit");
    expect(readNotificationPolicies()[currentUser.id]?.overrides["dm:dm-niko"]).toBeUndefined();
    act(() => useNotifications.setState({ storageError: true }));
    expect(screen.getByRole("alert")).toHaveTextContent("Settings could not be saved");
    useNotifications.setState({ policies: {}, storageError: false });
  });

  it("mutes and unmutes the selected notification source without changing its mode", async () => {
    useNotifications.setState({ policies: {}, storageError: false });
    const { user } = await renderAndLogin();
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("link", { name: "Notifications" }));
    await user.selectOptions(screen.getByLabelText("Notification source"), "dm:dm-niko");

    await user.click(screen.getByRole("button", { name: "Mute for 1 hour" }));
    let policy = readNotificationPolicies()[currentUser.id]!;
    expect(policy.mode).toBe("all");
    expect(policy.overrides["dm:dm-niko"]).toBeUndefined();
    expect(policy.mutes["dm:dm-niko"]?.until).toBeGreaterThan(Date.now());
    expect(screen.getByText(/^Muted until \d{2}:\d{2}$/u)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Unmute" }));
    policy = readNotificationPolicies()[currentUser.id]!;
    expect(policy.mutes["dm:dm-niko"]).toBeUndefined();

    await user.click(screen.getByRole("button", { name: "Mute until manually unmuted" }));
    expect(readNotificationPolicies()[currentUser.id]?.mutes["dm:dm-niko"]).toEqual({
      until: null,
    });
    expect(screen.getByText("Muted until manually unmuted")).toBeInTheDocument();
    useNotifications.setState({ policies: {}, storageError: false });
  });

  it("disables close-to-tray when the platform has no tray support", async () => {
    const { user } = await renderAndLogin();
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("link", { name: "Desktop" }));

    expect(
      await screen.findByRole("checkbox", { name: "Minimize to system tray on close" }),
    ).toBeDisabled();
    expect(
      screen.getByText("System tray support is unavailable; closing the window quits OrbitChat."),
    ).toBeInTheDocument();
  });

  it("persists the close-to-tray choice through Desktop settings", async () => {
    const services = createMockServices();
    let closeToTray = false;
    const getDesktopPreferences = vi.fn(async () => ({ closeToTray, trayAvailable: true }));
    const setCloseToTray = vi.fn(async (enabled: boolean) => {
      closeToTray = enabled;
      return { closeToTray, trayAvailable: true };
    });
    services.platform = {
      ...services.platform,
      getDesktopPreferences,
      setCloseToTray,
    };
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("link", { name: "Desktop" }));
    const closeToTrayToggle = await screen.findByRole("checkbox", {
      name: "Minimize to system tray on close",
    });
    expect(closeToTrayToggle).not.toBeChecked();

    await user.click(closeToTrayToggle);

    await waitFor(() => expect(closeToTrayToggle).toBeChecked());
    expect(getDesktopPreferences).toHaveBeenCalledOnce();
    expect(setCloseToTray).toHaveBeenCalledWith(true);
  });

  it("enables and disables push to talk and captures only supported non-repeated shortcuts", async () => {
    const { user, services } = await renderAndLogin();
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("link", { name: "Voice & audio" }));

    const enabled = await screen.findByRole("checkbox", { name: "Enable push to talk" });
    expect(enabled).not.toBeChecked();
    expect(screen.getByText("V")).toBeInTheDocument();

    await user.click(enabled);
    await waitFor(() => expect(enabled).toBeChecked());
    await waitFor(() =>
      expect(services.calls.getSnapshot().microphoneProcessing?.pushToTalkEnabled).toBe(true),
    );

    await user.click(screen.getByRole("button", { name: "Change shortcut" }));
    const capturePrompt = "Press a letter, number, function key, or Space. Escape cancels.";
    expect(screen.getByText(capturePrompt)).toBeInTheDocument();
    fireEvent.keyDown(window, { code: "ControlLeft", ctrlKey: true });
    fireEvent.keyDown(window, { code: "KeyB", repeat: true });
    expect(screen.getByText(capturePrompt)).toBeInTheDocument();

    fireEvent.keyDown(window, { code: "Digit4", ctrlKey: true });
    await waitFor(() => expect(screen.queryByText(capturePrompt)).not.toBeInTheDocument());
    expect(screen.getByText("Ctrl + 4")).toBeInTheDocument();
    expect(services.calls.getSnapshot().microphoneProcessing?.pushToTalkShortcut).toEqual({
      code: "Digit4",
      control: true,
      shift: false,
      alt: false,
      meta: false,
    });

    await user.click(screen.getByRole("button", { name: "Change shortcut" }));
    fireEvent.keyDown(window, { code: "Escape" });
    await waitFor(() => expect(screen.queryByText(capturePrompt)).not.toBeInTheDocument());
    expect(screen.getByText("Ctrl + 4")).toBeInTheDocument();

    await user.click(enabled);
    await waitFor(() => expect(enabled).not.toBeChecked());
    await waitFor(() =>
      expect(services.calls.getSnapshot().microphoneProcessing?.pushToTalkEnabled).toBe(false),
    );
  });

  it("restores the signed-in account's persisted push-to-talk preference", async () => {
    const key = "orbitchat.microphone-processing.v1";
    const shortcut = { code: "F8", control: false, shift: true, alt: false, meta: false };
    localStorage.setItem(
      key,
      JSON.stringify({
        [currentUser.id]: {
          ...defaultMicrophoneProcessing,
          pushToTalkEnabled: true,
          pushToTalkShortcut: shortcut,
        },
      }),
    );
    const services = createMockServices();
    services.calls = new LiveKitCallAdapter(
      services.mediaTokens,
      services.platform,
      undefined,
      undefined,
      services.mediaDevices,
    );
    try {
      const { user } = await renderAndLogin(services);
      await waitFor(() =>
        expect(services.calls.getSnapshot().microphoneProcessing).toMatchObject({
          pushToTalkEnabled: true,
          pushToTalkShortcut: shortcut,
        }),
      );
      await user.click(screen.getByRole("link", { name: "Settings" }));
      await user.click(await screen.findByRole("link", { name: "Voice & audio" }));
      expect(await screen.findByRole("checkbox", { name: "Enable push to talk" })).toBeChecked();
      expect(screen.getByText("Shift + F8")).toBeInTheDocument();
    } finally {
      localStorage.removeItem(key);
    }
  });

  it("closes held PTT on tray mute and close-to-tray without losing the active call", async () => {
    const services = createMockServices();
    const actions = new Set<(action: DesktopAction) => void>();
    const setDesktopState = vi.fn(async () => undefined);
    const acknowledgePushToTalkRelease = vi.fn(async () => true);
    services.platform = {
      ...services.platform,
      setDesktopState,
      acknowledgePushToTalkRelease,
      onDesktopAction: (listener) => {
        actions.add(listener);
        return () => actions.delete(listener);
      },
    };
    const emit = (action: DesktopAction) => {
      actions.forEach((listener) => listener(action));
    };
    const { unmount } = await renderAndLogin(services);
    expect(actions.size).toBe(1);
    await act(async () => {
      await services.calls.join("tray-voice");
      await services.calls.setMicrophoneProcessing?.({ pushToTalkEnabled: true });
      await services.calls.setPushToTalk(true);
    });
    expect(services.calls.getSnapshot()).toMatchObject({
      status: "connected",
      microphoneEnabled: true,
      gateActive: true,
      pushToTalkActive: true,
    });

    act(() => emit({ type: "toggle-microphone" }));
    await waitFor(() =>
      expect(services.calls.getSnapshot()).toMatchObject({
        microphoneEnabled: false,
        gateActive: false,
        pushToTalkActive: false,
      }),
    );
    await waitFor(() =>
      expect(setDesktopState).toHaveBeenLastCalledWith(
        expect.objectContaining({ callActive: true, microphoneEnabled: false }),
      ),
    );

    act(() => emit({ type: "toggle-microphone" }));
    await waitFor(() =>
      expect(services.calls.getSnapshot()).toMatchObject({
        microphoneEnabled: true,
        gateActive: false,
        pushToTalkActive: false,
      }),
    );
    await waitFor(() =>
      expect(setDesktopState).toHaveBeenLastCalledWith(
        expect.objectContaining({ callActive: true, microphoneEnabled: true }),
      ),
    );
    await act(async () => services.calls.setPushToTalk(true));
    expect(services.calls.getSnapshot().gateActive).toBe(true);

    act(() =>
      emit({
        type: "release-push-to-talk",
        requestId: "10000000-0000-4000-8000-000000000001",
      }),
    );
    await waitFor(() =>
      expect(services.calls.getSnapshot()).toMatchObject({
        status: "connected",
        gateActive: false,
        pushToTalkActive: false,
      }),
    );
    await waitFor(() =>
      expect(acknowledgePushToTalkRelease).toHaveBeenCalledWith(
        "10000000-0000-4000-8000-000000000001",
      ),
    );
    expect(setDesktopState).toHaveBeenLastCalledWith(
      expect.objectContaining({ callActive: true, microphoneEnabled: true }),
    );
    unmount();
    expect(actions.size).toBe(0);
  });

  it("shows generic login failure and supports valid registration", async () => {
    const user = userEvent.setup();
    render(<App services={createMockServices()} />);
    const password = await screen.findByLabelText("Password");
    await user.type(screen.getByLabelText("Email or username"), "ada");
    await user.clear(password);
    await user.type(password, "wrong-password");
    const submit = screen
      .getAllByRole("button", { name: /^Sign in$/u })
      .find((button) => button.classList.contains("auth-submit"))!;
    await user.click(submit);
    expect(await screen.findByRole("alert")).toHaveTextContent(/could not sign you in/u);

    await user.click(screen.getByRole("button", { name: "Create account" }));
    await user.type(screen.getByLabelText("Display name"), "New Orbit");
    await user.type(screen.getByLabelText("Username"), "new.orbit");
    expect(screen.queryByLabelText("Email")).not.toBeInTheDocument();
    await user.type(screen.getByLabelText("Password"), "long-enough-password");
    const createSubmit = screen
      .getAllByRole("button", { name: /^Create account$/u })
      .find((button) => button.classList.contains("auth-submit"))!;
    await user.click(createSubmit);
    expect(await screen.findByRole("heading", { name: /All friends/u })).toBeVisible();
  });

  it("accepts a request, searches people, and opens a direct conversation", async () => {
    const { user } = await renderAndLogin();
    await user.click(screen.getByRole("link", { name: "Requests" }));
    await user.click(screen.getByRole("button", { name: "Accept Jules North's request" }));
    await user.click(screen.getByRole("link", { name: "All" }));
    expect(await screen.findByText("Jules North")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Remove Jules North from friends" }));
    expect(await screen.findByRole("dialog", { name: "Remove Jules North?" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Keep friend" }));
    expect(screen.getByText("Jules North")).toBeVisible();
    await user.click(screen.getByRole("link", { name: "Outgoing" }));
    await user.click(screen.getByRole("button", { name: /Cancel/u }));
    await user.click(screen.getByRole("link", { name: "Add friend" }));
    await user.type(screen.getByRole("textbox", { name: "Search people" }), "Mara");
    expect(await screen.findByText("Mara Sol")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Send request" }));
    expect(await screen.findByText(/sent to Mara/u)).toBeVisible();
    await user.click(screen.getByRole("link", { name: /Niko Vale/u }));
    expect(await screen.findByRole("textbox", { name: "Message Niko Vale" })).toBeVisible();
  });

  it("shows an incoming friend request from realtime without remounting", async () => {
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const services = createMockServices(mock);
    let requests = structuredClone(createFixtureSnapshot().requests);
    const listRequests = vi
      .spyOn(mock, "listRequests")
      .mockImplementation(async () => structuredClone(requests));
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: "Requests" }));

    requests = [
      ...requests,
      {
        id: "request-live-mara",
        direction: "incoming",
        user: people.find((person) => person.id === "user-mara")!,
        createdAt: "2026-07-17T10:00:00.000Z",
      },
    ];
    act(() => {
      mock.emitDuplicate({
        id: "event-live-request",
        type: "friend.requested",
        sequence: 901,
        data: { request_id: "request-live-mara" },
      });
    });

    expect(await screen.findByText("Mara Sol")).toBeVisible();
    expect(listRequests).toHaveBeenCalledTimes(2);
  });

  it("declines a request and removes it from the request view immediately", async () => {
    const { user } = await renderAndLogin();
    await user.click(screen.getByRole("link", { name: "Requests" }));
    await user.click(screen.getByRole("button", { name: "Decline Jules North's request" }));
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: "Decline Jules North's request" }),
      ).not.toBeInTheDocument(),
    );
  });

  it("sends multiline messages and exposes reply and voice controls", async () => {
    const { services, user } = await renderAndLogin();
    const upload = vi.spyOn(services.uploads, "upload");
    await user.click(screen.getByRole("link", { name: /Niko Vale/u }));
    const composer = await screen.findByRole("textbox", { name: "Message Niko Vale" });
    await user.type(composer, "Hello from a component test");
    await user.keyboard("{Enter}");
    await waitFor(() =>
      expect(
        services.scenario
          ?.snapshot()
          .messagesByScope["dm-niko"]?.some(
            (message) => message.content === "Hello from a component test",
          ),
      ).toBe(true),
    );
    expect(composer).toHaveValue("");
    await user.click(screen.getByRole("button", { name: "Record voice message" }));
    await user.click(screen.getByRole("button", { name: "Start recording" }));
    expect(await screen.findByText("Recording")).toBeVisible();
    await user.click(screen.getByRole("button", { name: /^Stop$/u }));
    expect(await screen.findByLabelText("Voice message preview")).toBeVisible();
    await user.selectOptions(screen.getByLabelText("Preview playback speed"), "1.5");
    await user.click(screen.getByRole("button", { name: /^Send$/u }));
    await waitFor(() => expect(upload).toHaveBeenCalledOnce());
    const request = upload.mock.calls[0]![0];
    expect(request.source?.kind).toBe("blob");
    if (request.source?.kind !== "blob") throw new Error("Missing recorded Blob");
    expect(request.size).toBe(request.source.blob.size);
    expect(request.contentType).toBe(request.source.blob.type.split(";")[0]);
    await waitFor(() =>
      expect(
        services.scenario
          ?.snapshot()
          .messagesByScope["dm-niko"]?.some((message) => message.content === "Voice message"),
      ).toBe(true),
    );
  });

  it("does not create a playback URL after leaving during a voice download", async () => {
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(700);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(800);
    const services = createMockServices();
    const message = structuredClone(createFixtureSnapshot().messagesByScope["dm-niko"]![0]!);
    message.attachments = [
      {
        id: "synthetic-voice",
        filename: "synthetic-voice.webm",
        contentType: "audio/webm",
        size: 3,
        kind: "voice",
      },
    ];
    services.messages.listMessages = vi.fn(async () => ({ items: [message] }));
    let finishDownload!: (bytes: Uint8Array) => void;
    services.uploads.download = vi.fn(
      () =>
        new Promise<Uint8Array>((resolve) => {
          finishDownload = resolve;
        }),
    );
    const create = vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:late-playback");
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: /Niko Vale/u }));
    await screen.findByRole("textbox", { name: "Message Niko Vale" });
    const playback = await screen.findByRole("button", {
      name: "Load synthetic-voice.webm for playback",
    });
    await user.click(playback);
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await screen.findByRole("button", { name: "Change avatar" });
    await waitFor(() => expect(playback).not.toBeInTheDocument());
    await act(async () => {
      finishDownload(new Uint8Array([1, 2, 3]));
    });
    expect(create).not.toHaveBeenCalled();
  });

  it("retries a failed attachment without reopening a native picker", async () => {
    const services = createMockServices();
    services.platform = {
      ...services.platform,
      pickFiles: async () => [
        {
          id: "10000000-0000-4000-8000-000000000001",
          name: "retry-note.txt",
          size: 128,
          type: "text/plain",
          lastModified: 1_700_000_000_000,
        },
      ],
    };
    services.scenario?.failNext("uploads.start");
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: /Niko Vale/u }));
    await user.click(screen.getByRole("button", { name: "Add attachment" }));
    await user.click(await screen.findByRole("button", { name: "Retry retry-note.txt" }));
    expect(await screen.findByText(/retry-note.txt/u)).toBeVisible();
    expect(await screen.findByText(/Ready/u)).toBeVisible();
  });

  it("updates an avatar through the native-handle and upload boundaries", async () => {
    const services = createMockServices();
    services.platform = {
      ...services.platform,
      pickFiles: async () => [
        {
          id: "10000000-0000-4000-8000-000000000001",
          name: "avatar.png",
          size: 4096,
          type: "image/png",
          lastModified: 1_700_000_000_000,
        },
      ],
    };
    const { container, user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("button", { name: "Change avatar" }));
    expect(await screen.findByText("Avatar updated.")).toBeVisible();
    expect(container.querySelector(".account-card .profile-avatar img")).toHaveAttribute(
      "src",
      expect.stringMatching(/^data:image\/svg\+xml/u),
    );
  });

  it("explains rejected avatar files without uploading them", async () => {
    const services = createMockServices();
    const picks = [
      { name: "avatar.gif", size: 4096, type: "image/gif" },
      { name: "huge.png", size: 6 * 1024 * 1024, type: "image/png" },
    ];
    services.platform = {
      ...services.platform,
      pickFiles: async () => [
        {
          id: "10000000-0000-4000-8000-000000000002",
          lastModified: 1_700_000_000_000,
          ...picks.shift()!,
        },
      ],
    };
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("button", { name: "Change avatar" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Choose a PNG or JPEG image.");
    await user.click(screen.getByRole("button", { name: "Change avatar" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/up to 5 MiB/u);
  });

  it("reports microphone permission and device failures without claiming a running test", async () => {
    const services = createMockServices();
    const start = vi.spyOn(services.mediaDevices, "startMicrophoneTest");
    start.mockRejectedValueOnce(new DOMException("Permission denied", "NotAllowedError"));
    start.mockRejectedValueOnce(new DOMException("Missing input", "NotFoundError"));
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("link", { name: "Voice & audio" }));
    await user.click(screen.getByRole("button", { name: "Test microphone" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Microphone permission was denied");
    expect(screen.getByText("Test stopped")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Test microphone" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "selected microphone is unavailable",
    );
    expect(screen.queryByRole("button", { name: "Stop test" })).not.toBeInTheDocument();
    expect(services.calls.getSnapshot().status).not.toBe("connected");
  });

  it("stops a microphone session that resolves after closing settings", async () => {
    const services = createMockServices();
    const stop = vi.fn();
    let resolveStart!: (session: { kind: "stream"; stop: () => void }) => void;
    const start = vi.spyOn(services.mediaDevices, "startMicrophoneTest").mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveStart = resolve;
        }),
    );
    const join = vi.spyOn(services.calls, "join");
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("link", { name: "Voice & audio" }));
    await user.click(screen.getByRole("button", { name: "Test microphone" }));
    expect(screen.getByRole("button", { name: /Starting/ })).toBeDisabled();
    await user.click(screen.getByRole("link", { name: "Home and direct messages" }));
    await act(async () => resolveStart({ kind: "stream", stop }));
    expect(start).toHaveBeenCalledTimes(1);
    expect(stop).toHaveBeenCalledTimes(1);
    expect(join).not.toHaveBeenCalled();
  });

  it("repeatedly starts and stops microphone testing without retaining a session", async () => {
    const services = createMockServices();
    const stop = vi.fn();
    const start = vi
      .spyOn(services.mediaDevices, "startMicrophoneTest")
      .mockImplementation(async () => ({ kind: "stream", stop }));
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("link", { name: "Voice & audio" }));
    for (let attempt = 0; attempt < 3; attempt++) {
      await user.click(screen.getByRole("button", { name: "Test microphone" }));
      await user.click(await screen.findByRole("button", { name: "Stop test" }));
      expect(screen.getByText("Test stopped")).toBeVisible();
    }
    expect(start).toHaveBeenCalledTimes(3);
    expect(stop).toHaveBeenCalledTimes(3);
  });

  it("updates live sensitivity feedback without replacing the microphone test", async () => {
    const services = createMockServices();
    services.calls = new LiveKitCallAdapter(
      services.mediaTokens,
      services.platform,
      undefined,
      undefined,
      services.mediaDevices,
    );
    const stop = vi.fn();
    let onLevel: ((level: number | null) => void) | undefined;
    const start = vi
      .spyOn(services.mediaDevices, "startMicrophoneTest")
      .mockImplementation(async (_id, listener) => {
        onLevel = listener;
        return { kind: "stream", stop };
      });
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("link", { name: "Voice & audio" }));
    await user.click(screen.getByRole("button", { name: "Test microphone" }));
    await screen.findByRole("button", { name: "Stop test" });
    await user.selectOptions(screen.getByRole("combobox", { name: "Sensitivity mode" }), "manual");
    const threshold = screen.getByRole("slider", { name: "Activation threshold" });
    fireEvent.change(threshold, { target: { value: "50" } });
    await waitFor(() =>
      expect(services.calls.getSnapshot().microphoneProcessing?.threshold).toBe(0.5),
    );
    await act(async () => {
      onLevel?.(0.3);
      onLevel?.(0.3);
    });
    expect(screen.getByText("Voice not detected")).toBeVisible();
    fireEvent.change(threshold, { target: { value: "1" } });
    await waitFor(() =>
      expect(services.calls.getSnapshot().microphoneProcessing?.threshold).toBe(0.01),
    );
    await act(async () => {
      onLevel?.(0.3);
      onLevel?.(0.3);
    });
    expect(screen.getByText("Voice detected")).toBeVisible();
    expect(start).toHaveBeenCalledTimes(1);
    expect(stop).not.toHaveBeenCalled();
  });

  it("restarts the microphone test and persists verified DSP changes", async () => {
    localStorage.removeItem("orbitchat.microphone-processing.v1");
    const services = createMockServices();
    services.calls = new LiveKitCallAdapter(
      services.mediaTokens,
      services.platform,
      undefined,
      undefined,
      services.mediaDevices,
    );
    const stop = vi.fn();
    const start = vi
      .spyOn(services.mediaDevices, "startMicrophoneTest")
      .mockImplementation(async () => ({
        kind: "stream",
        stop,
        processingSupport: { noiseSuppression: true, echoCancellation: true },
        processingApplied: { noiseSuppression: true, echoCancellation: true },
      }));
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("link", { name: "Voice & audio" }));
    await user.click(screen.getByRole("button", { name: "Test microphone" }));
    const noise = await screen.findByRole("checkbox", { name: "Noise suppression" });
    expect(noise).toBeChecked();
    await user.click(noise);
    await waitFor(() =>
      expect(services.calls.getSnapshot().microphoneProcessing?.noiseSuppression).toBe(false),
    );
    expect(noise).not.toBeChecked();
    expect(start).toHaveBeenCalledTimes(2);
    expect(start.mock.calls[1]?.[2]?.noiseSuppression).toBe(false);
    expect(stop).toHaveBeenCalledTimes(1);
    const stored = JSON.parse(
      localStorage.getItem("orbitchat.microphone-processing.v1") ?? "{}",
    ) as Record<string, { noiseSuppression: boolean }>;
    expect(stored[currentUser.id]?.noiseSuppression).toBe(false);
    await user.click(screen.getByRole("button", { name: "Stop test" }));
    expect(stop).toHaveBeenCalledTimes(2);
  });

  it("rolls back DSP that the microphone reports supported but cannot apply", async () => {
    localStorage.removeItem("orbitchat.microphone-processing.v1");
    const services = createMockServices();
    services.calls = new LiveKitCallAdapter(
      services.mediaTokens,
      services.platform,
      undefined,
      undefined,
      services.mediaDevices,
    );
    const stops = [vi.fn(), vi.fn(), vi.fn()];
    const start = vi
      .spyOn(services.mediaDevices, "startMicrophoneTest")
      .mockImplementation(async (_id, _listener, requested) => ({
        kind: "stream",
        stop: stops[start.mock.calls.length - 1]!,
        processingSupport: { noiseSuppression: true, echoCancellation: true },
        processingApplied: {
          noiseSuppression: requested?.noiseSuppression !== false,
          echoCancellation: true,
        },
      }));
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("link", { name: "Voice & audio" }));
    await user.click(screen.getByRole("button", { name: "Test microphone" }));
    const noise = await screen.findByRole("checkbox", { name: "Noise suppression" });
    await user.click(noise);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Microphone processing is unavailable",
    );
    expect(noise).toBeChecked();
    expect(services.calls.getSnapshot().microphoneProcessing?.noiseSuppression).toBe(true);
    expect(start).toHaveBeenCalledTimes(3);
    expect(stops[0]).toHaveBeenCalledTimes(1);
    expect(stops[1]).toHaveBeenCalledTimes(1);
    expect(stops[2]).not.toHaveBeenCalled();
    const stored = JSON.parse(
      localStorage.getItem("orbitchat.microphone-processing.v1") ?? "{}",
    ) as Record<string, { noiseSuppression: boolean }>;
    expect(stored[currentUser.id]?.noiseSuppression).toBe(true);
    await user.click(screen.getByRole("button", { name: "Stop test" }));
    expect(stops[2]).toHaveBeenCalledTimes(1);
  });

  it("does not restart a microphone test after leaving during a DSP change", async () => {
    localStorage.removeItem("orbitchat.microphone-processing.v1");
    const services = createMockServices();
    services.calls = new LiveKitCallAdapter(
      services.mediaTokens,
      services.platform,
      undefined,
      undefined,
      services.mediaDevices,
    );
    const originalSet = services.calls.setMicrophoneProcessing!.bind(services.calls);
    let resolveChange!: () => void;
    vi.spyOn(services.calls, "setMicrophoneProcessing").mockImplementation(async (patch) => {
      if ("noiseSuppression" in patch)
        await new Promise<void>((resolve) => {
          resolveChange = resolve;
        });
      await originalSet(patch);
    });
    const stop = vi.fn();
    const start = vi
      .spyOn(services.mediaDevices, "startMicrophoneTest")
      .mockImplementation(async () => ({
        kind: "stream",
        stop,
        processingSupport: { noiseSuppression: true, echoCancellation: true },
        processingApplied: { noiseSuppression: true, echoCancellation: true },
      }));
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("link", { name: "Voice & audio" }));
    await user.click(screen.getByRole("button", { name: "Test microphone" }));
    await user.click(await screen.findByRole("checkbox", { name: "Noise suppression" }));
    expect(stop).toHaveBeenCalledTimes(1);
    expect(start).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("combobox", { name: "Sensitivity mode" })).toBeDisabled();
    await user.click(screen.getByRole("link", { name: "Home and direct messages" }));
    await act(async () => resolveChange());
    expect(start).toHaveBeenCalledTimes(1);
  });

  it("starts a private call from a DM and operates deterministic media controls", async () => {
    const services = createMockServices();
    services.platform = {
      ...services.platform,
      listScreenSources: async () => [
        {
          id: "screen:color-bars",
          name: "Synthetic color bars",
          kind: "screen",
          thumbnailDataUrl: "",
          systemAudio: "unavailable",
        },
      ],
      selectScreenSource: async () => true,
    };
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: /Niko Vale/u }));
    await user.click(await screen.findByRole("button", { name: "Start a call with Niko Vale" }));

    const mute = await screen.findByRole("button", { name: /^Mute$/u });
    expect(mute).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByText("2 in room")).toBeVisible();
    await user.click(mute);
    expect(await screen.findByRole("button", { name: /^Unmute$/u })).toBeVisible();
    await user.click(screen.getByRole("button", { name: /^Camera on$/u }));
    expect(await screen.findByRole("button", { name: /^Camera off$/u })).toBeVisible();

    await user.click(screen.getByRole("button", { name: "Call device settings" }));
    expect(await screen.findByRole("dialog", { name: "Call devices" })).toBeVisible();
    await user.selectOptions(screen.getByLabelText("Microphone"), "fake-microphone");
    await user.selectOptions(screen.getByLabelText("Output"), "fake-speaker");
    await user.selectOptions(screen.getByLabelText("Camera"), "fake-camera");
    await user.click(screen.getByRole("button", { name: "Done" }));

    await user.click(screen.getByRole("button", { name: "Share screen" }));
    expect(await screen.findByRole("dialog", { name: "Share a screen or window" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Start sharing" }));
    expect(await screen.findByRole("button", { name: "Stop sharing" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Stop sharing" }));
    await user.click(screen.getByRole("button", { name: "Hang up" }));
    expect(await screen.findByRole("textbox", { name: "Message Niko Vale" })).toBeVisible();
  });

  it("renders incoming private calls and supports decline and accept", async () => {
    const services = createMockServices();
    const { user } = await renderAndLogin(services);
    act(() => {
      services.scenario?.emitDuplicate({
        id: "incoming-call-decline",
        type: "call.state_changed",
        sequence: 800,
        data: {
          resource_type: "direct_call",
          conversation_id: "dm-niko",
          user_id: "user-niko",
          state: "joined",
          call: {
            conversation_id: "dm-niko",
            call_id: "call-test",
            caller_id: "user-niko",
            state: "ringing",
            expires_at: new Date(Date.now() + 90000).toISOString(),
          },
        },
      });
    });
    expect(await screen.findByRole("dialog", { name: "Niko Vale is calling" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Decline" }));
    await waitFor(() =>
      expect(
        screen.queryByRole("dialog", { name: "Niko Vale is calling" }),
      ).not.toBeInTheDocument(),
    );

    act(() => {
      services.scenario?.emitDuplicate({
        id: "incoming-call-accept",
        type: "call.state_changed",
        sequence: 801,
        data: {
          resource_type: "direct_call",
          conversation_id: "dm-niko",
          user_id: "user-niko",
          state: "joined",
          call: {
            conversation_id: "dm-niko",
            call_id: "call-test-next",
            caller_id: "user-niko",
            state: "ringing",
            expires_at: new Date(Date.now() + 90000).toISOString(),
          },
        },
      });
    });
    await user.click(await screen.findByRole("button", { name: "Accept" }));
    expect(await screen.findByRole("button", { name: "Hang up" })).toBeVisible();
    expect(window.location.hash).toContain("/app/dm/dm-niko");
  });

  it("creates a community and operates confirmed call controls", async () => {
    const { user } = await renderAndLogin();
    await user.click(screen.getByRole("button", { name: "Add a community" }));
    expect(await screen.findByRole("dialog", { name: "Add a community" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: /Create a community/u }));
    await user.type(screen.getByLabelText("Community name"), "Test Atelier");
    await user.click(screen.getByRole("button", { name: "Create community" }));
    expect(await screen.findByText("Test Atelier")).toBeVisible();

    await user.click(screen.getByRole("link", { name: "Drift Lab" }));
    await user.click(await screen.findByRole("link", { name: /Hush Room/u }));
    await user.click(await screen.findByRole("button", { name: "Join room" }));
    const mute = await screen.findByRole("button", { name: /^Mute$/u });
    expect(mute).toHaveAttribute("aria-pressed", "false");
    await user.click(screen.getByRole("button", { name: /^Camera on$/u }));
    expect(await screen.findByRole("button", { name: /^Camera off$/u })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Leave" }));
    expect(await screen.findByRole("button", { name: "Join room" })).toBeVisible();
  });

  it("preserves reply and draft on failure, then clears both after success", async () => {
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(700);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(800);
    const { user, services } = await renderAndLogin();
    await user.click(screen.getByRole("link", { name: /Niko Vale/u }));
    const composer = await screen.findByRole("textbox", { name: "Message Niko Vale" });
    const actions = await screen.findAllByRole("button", { name: /Actions for message from/u });
    await user.click(actions[0]!);
    await user.click(screen.getByRole("menuitem", { name: "Reply" }));
    expect(screen.getByRole("button", { name: "Cancel reply" })).toBeVisible();
    const target = actions[0]!.getAttribute("aria-label")!.replace("Actions for message from ", "");
    expect(screen.getByText(/Replying to/u)).toHaveTextContent(`Replying to ${target}`);
    await user.click(screen.getByRole("button", { name: "Cancel reply" }));
    expect(screen.queryByRole("button", { name: "Cancel reply" })).not.toBeInTheDocument();
    await user.click(actions[0]!);
    await user.click(screen.getByRole("menuitem", { name: "Reply" }));
    const send = vi
      .spyOn(services.messages, "sendMessage")
      .mockRejectedValueOnce(new Error("offline"));
    await user.type(composer, "Reply retained after failure");
    await user.click(screen.getByRole("button", { name: "Send message" }));
    expect(await screen.findByText(/Your draft and reply are preserved/u)).toBeVisible();
    expect(composer).toHaveValue("Reply retained after failure");
    expect(screen.getByRole("button", { name: "Cancel reply" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Send message" }));
    await waitFor(() => expect(composer).toHaveValue(""));
    expect(screen.queryByRole("button", { name: "Cancel reply" })).not.toBeInTheDocument();
    expect(send.mock.calls[0]?.[0].replyToId).toBeTruthy();
    expect(send.mock.calls[1]?.[0].replyToId).toBe(send.mock.calls[0]?.[0].replyToId);
  });
});
