import * as slint from "slint-ui";
import assert from "node:assert/strict";
import { NativeController } from "./controller";
import { bindWindow, type NativeWindow } from "./presenter";
import { FilePreferences } from "./storage";
import { createNativeServices } from "./services";
import { DirectCallController } from "../../src/renderer/features/calls/direct-call-controller";

const smoke = process.argv.includes("--smoke");
if (smoke && process.env.ORBITCHAT_ISOLATED_DISPLAY !== "1")
  throw new Error("Smoke runs require an isolated test display");
const components = slint.loadFile(new URL("./ui/app.slint", import.meta.url)) as {
  OrbitChat: new () => NativeWindow;
};
const window = new components.OrbitChat();
// Start the native event loop before awaiting storage or networking so startup
// and error states render while asynchronous initialization is in flight.
const running = window.run();
let controller: NativeController;
let unbind = () => {};
let preferences: FilePreferences | undefined;
let services: Awaited<ReturnType<typeof createNativeServices>> | undefined;
let media: Awaited<ReturnType<(typeof import("./calls"))["createNativeCalls"]>> | undefined;
let mediaLoading: Promise<void> | undefined;
let directCalls: DirectCallController | undefined;
let stopCallState = () => {};
async function ensureMedia() {
  if (!services || smoke) throw new Error("Real media is disabled in native UI smoke tests.");
  const userId = controller.state.session?.user.id;
  if (!userId) throw new Error("Sign in before joining a call.");
  if (!media) {
    const nativeServices = services;
    mediaLoading ??= (async () => {
      const { createNativeCalls } = await import("./calls");
      media = await createNativeCalls(nativeServices.api, nativeServices.platform);
      media.calls.subscribe((state) => {
        window.call_status = state.status;
        window.microphone_on = state.microphoneEnabled;
        if (state.networkWarning) controller.report(new Error(state.networkWarning));
      });
    })();
    try {
      await mediaLoading;
    } catch (error) {
      mediaLoading = undefined;
      throw error;
    }
  }
  if (!media || userId !== controller.state.session?.user.id)
    throw new Error("The signed-in account changed.");
  media.calls.setAccount(userId);
  return media;
}
try {
  if (smoke) {
    const { DeterministicMockClient } =
      await import("../../src/renderer/services/mock/DeterministicMockClient");
    const mock = new DeterministicMockClient({ latencyMs: 0 });
    const data = new Map<string, string>();
    controller = new NativeController(
      mock,
      mock,
      {
        getItem: (key) => data.get(key) ?? null,
        setItem: (key, value) => {
          data.set(key, value);
        },
        removeItem: (key) => {
          data.delete(key);
        },
      },
      async () => undefined,
    );
  } else {
    services = await createNativeServices();
    const nativeServices = services;
    preferences = new FilePreferences(undefined, (error) => controller.report(error));
    controller = new NativeController(
      services.api,
      services.realtime,
      preferences,
      async () => {
        await media?.calls.leave();
        await nativeServices.platform.clearSession();
      },
      async () => {
        await directCalls?.endDirectCall();
      },
    );
  }
  directCalls = new DirectCallController(
    controller.api,
    controller.realtime,
    {
      join: async (id, type) => {
        const room = await ensureMedia();
        await room.calls.join(id, type);
      },
      leave: async () => {
        await mediaLoading?.catch(() => undefined);
        await media?.calls.leave();
      },
      getSnapshot: () => media?.calls.getSnapshot() ?? { status: "idle" },
    },
    () => controller.state,
    (action) => controller.dispatch(action),
  );
  stopCallState = controller.subscribe(() => {
    directCalls!.setAccount(controller.state.session?.user.id);
    directCalls!.syncState();
    const call = media?.calls.getSnapshot();
    if (
      controller.state.authStatus === "ready" &&
      call?.resourceType === "voice_channel" &&
      call.resourceId &&
      call.status !== "idle"
    ) {
      const accessible = controller.state.snapshot.servers.some((server) =>
        server.channels.some((channel) => channel.id === call.resourceId),
      );
      if (!accessible) void media!.calls.leave().catch((error) => controller.report(error));
    }
  });
  unbind = bindWindow(window, controller, async (action) => {
    if (action === "attach") {
      if (!services || smoke) throw new Error("File dialogs are disabled in UI smoke tests.");
      const scopeId = controller.scopeId;
      const session = controller.state.session;
      const selected = await services.platform.pickFiles({
        multiple: true,
        purpose: "attachment",
        accept: [],
      });
      if (session !== controller.state.session || scopeId !== controller.scopeId) return true;
      await Promise.all(
        selected.map((file) =>
          controller.queueUpload({
            name: file.name,
            contentType: file.type,
            size: file.size,
            purpose: "attachment",
            targetId: scopeId,
            source: { kind: "native-handle", handleId: file.id },
          }),
        ),
      );
      return true;
    }
    if (action.startsWith("download:")) {
      if (!services || smoke) throw new Error("File dialogs are disabled in UI smoke tests.");
      const id = action.slice(9);
      const attachment = controller.state.snapshot.messagesByScope[controller.scopeId]
        ?.flatMap((message) => message.attachments)
        .find((item) => item.id === id);
      if (!attachment) throw new Error("Attachment is no longer available.");
      const session = controller.state.session;
      const bytes = await services.api.download(id);
      if (session === controller.state.session)
        await services.platform.saveFile({
          suggestedName: attachment.filename,
          bytes: new Uint8Array(bytes),
        });
      return true;
    }
    if (action === "start-direct-call") {
      await directCalls!.startDirectCall(controller.scopeId);
      return true;
    }
    if (action === "accept-call") {
      const id = await directCalls!.acceptIncomingCall();
      if (id) controller.selectScope(id);
      return true;
    }
    if (action === "decline-call") {
      directCalls!.declineIncomingCall();
      return true;
    }
    if (action === "leave-call" && controller.state.activeDirectCallId) {
      await directCalls!.endDirectCall();
      return true;
    }
    if (!["join-voice", "leave-call", "toggle-microphone"].includes(action)) return false;
    const { calls } = await ensureMedia();
    if (action === "join-voice") {
      const channel = controller.state.snapshot.servers
        .flatMap((server) => server.channels)
        .find((item) => item.id === controller.scopeId);
      if (!channel || channel.kind !== "voice" || !channel.permissions.connectVoice)
        throw new Error("This voice channel is not available.");
      if (controller.state.activeDirectCallId) await directCalls!.endDirectCall();
      await calls.join(channel.id);
    } else if (action === "leave-call") await calls.leave();
    else await calls.setMicrophone(!calls.getSnapshot().microphoneEnabled);
    return true;
  });
  await controller.start();
  if (smoke) {
    await controller.authenticate({ identifier: "ada", password: "orbit-demo" });
    assert.equal(controller.state.authStatus, "ready");
    const dm = controller.state.snapshot.conversations[0]!;
    controller.selectScope(dm.id);
    controller.setDraft("Native smoke message");
    assert.equal(await controller.send("Native smoke message"), true);
    assert.equal(controller.draft(), "");
    assert.ok(
      controller.state.snapshot.messagesByScope[dm.id]?.some(
        (message) => message.content === "Native smoke message" && message.delivery === "confirmed",
      ),
    );

    window.show();
    window.window.logicalPosition = { x: 0, y: 0 };
    window.window.logicalSize = { width: 1280, height: 800 };
    console.log(
      JSON.stringify({
        width: window.window.logicalSize.width,
        height: window.window.logicalSize.height,
        x: window.window.logicalPosition.x,
        y: window.window.logicalPosition.y,
        visible: window.window.visible,
      }),
    );
    await new Promise((resolve) => setTimeout(resolve, 100));
    window.window.dispatchEvent({
      type: "pointer-pressed",
      position: { x: 600, y: 744 },
      button: "left",
    });
    window.window.dispatchEvent({
      type: "pointer-released",
      position: { x: 600, y: 744 },
      button: "left",
    });
    for (const text of "Keyboard smoke") {
      window.window.dispatchEvent({ type: "key-pressed", text });
      window.window.dispatchEvent({ type: "key-released", text });
    }
    assert.equal(window.draft, "Keyboard smoke", "Native TextEdit must accept keyboard input");
    window.window.dispatchEvent({ type: "key-pressed", text: "\n" });
    window.window.dispatchEvent({ type: "key-released", text: "\n" });
    const deadline = performance.now() + 2000;
    while (window.draft && performance.now() < deadline)
      await new Promise((resolve) => setTimeout(resolve, 10));
    assert.equal(window.draft, "", "Enter must send and clear the native composer");
    assert.ok(
      controller.state.snapshot.messagesByScope[dm.id]?.some(
        (message) => message.content === "Keyboard smoke" && message.delivery === "confirmed",
      ),
    );
    const waitForDialog = async () => {
      const deadline = performance.now() + 2000;
      while (window.dialog_busy && performance.now() < deadline)
        await new Promise((resolve) => setTimeout(resolve, 10));
      assert.equal(window.dialog_busy, false);
      assert.equal(controller.state.error, null);
    };
    window.action("add-community");
    window.field_value = "Native smoke community";
    window.dialog_action("Create community");
    await waitForDialog();
    const server = controller.state.snapshot.servers.find(
      (item) => item.name === "Native smoke community",
    );
    assert.ok(server);
    window.action("Create channel");
    window.field_value = "native-test";
    window.dialog_action("Create text channel");
    await waitForDialog();
    assert.ok(
      controller.state.snapshot.servers
        .find((item) => item.id === server.id)
        ?.channels.some((channel) => channel.name === "native-test"),
    );
    window.action("Invitations");
    window.dialog_action("Create invitation");
    await waitForDialog();
    assert.match(window.dialog_description, /Invitation code:/);
    window.close_dialog();
    controller.selectScope(dm.id);
    console.log("NATIVE_READY");
    // A small, reproducible idle sample, not a production performance benchmark.
    await new Promise((resolve) => setTimeout(resolve, 1000));
    const idleCpu = process.cpuUsage();
    const idleStarted = performance.now();
    await new Promise((resolve) => setTimeout(resolve, 2000));
    const used = process.cpuUsage(idleCpu);
    console.log(
      JSON.stringify({
        mockIdleSampleMs: Math.round(performance.now() - idleStarted),
        cpuMs: (used.user + used.system) / 1000,
        rssMiB: Math.round(process.memoryUsage().rss / 1048576),
      }),
    );
    slint.quitEventLoop();
  }
  await running;
} finally {
  slint.quitEventLoop();
  unbind();
  stopCallState();
  await directCalls?.endDirectCall();
  directCalls?.stop();
  await controller!?.dispose();
  await mediaLoading?.catch(() => undefined);
  await media?.dispose();
  preferences?.flush();
}
