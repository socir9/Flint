import test from "node:test";
import assert from "node:assert/strict";
import { NativeController, DeterministicMockClient } from "../dist/test-exports.mjs";

async function fixture(t) {
  const mock = new DeterministicMockClient({ latencyMs: 0 });
  const values = new Map();
  const controller = new NativeController(
    mock,
    mock,
    {
      getItem: (key) => values.get(key) ?? null,
      setItem: (key, value) => values.set(key, value),
      removeItem: (key) => values.delete(key),
    },
    async () => {},
  );
  t.after(() => controller.dispose());
  await controller.start();
  await controller.authenticate({ identifier: "ada", password: "orbit-demo" });
  assert.equal(controller.state.authStatus, "ready");
  controller.selectScope(controller.state.snapshot.conversations[0].id);
  return { mock, controller };
}

test("uses the existing API adapter semantics for login, send, realtime confirmation and logout", async (t) => {
  const { controller } = await fixture(t);
  controller.setDraft("Native test");
  assert.equal(await controller.send("Native test"), true);
  const sent = controller.state.snapshot.messagesByScope[controller.scopeId].filter(
    (item) => item.content === "Native test",
  );
  assert.equal(sent.length, 1);
  assert.equal(sent[0].delivery, "confirmed");
  assert.equal(controller.draft(), "");
  await controller.logout();
  assert.equal(controller.state.authStatus, "anonymous");
  assert.equal(controller.state.session, null);
});

test("preserves a failed draft and retries with the original nonce", async (t) => {
  const { mock, controller } = await fixture(t);
  mock.failNext("messages.send");
  controller.setDraft("Keep this draft");
  assert.equal(await controller.send("Keep this draft"), false);
  assert.equal(controller.draft(), "Keep this draft");
  const failed = controller.state.snapshot.messagesByScope[controller.scopeId].find(
    (item) => item.content === "Keep this draft",
  );
  assert.equal(failed.delivery, "failed");
  await controller.retry(failed);
  const confirmed = controller.state.snapshot.messagesByScope[controller.scopeId].find(
    (item) => item.clientNonce === failed.clientNonce,
  );
  assert.equal(confirmed.delivery, "confirmed");
});

test("a pending send cannot overwrite another scope's draft", async (t) => {
  const { mock, controller } = await fixture(t);
  const send = mock.sendMessage.bind(mock);
  let release;
  mock.sendMessage = async (input) => {
    await new Promise((resolve) => {
      release = resolve;
    });
    return send(input);
  };
  const original = controller.scopeId;
  controller.setDraft("First scope");
  const pending = controller.send("First scope");
  controller.selectScope(controller.state.snapshot.conversations[1].id);
  controller.setDraft("Second scope");
  release();
  await pending;
  assert.equal(controller.draft(), "Second scope");
  controller.selectScope(original);
  assert.equal(controller.draft(), "");
});

test("late message completion after logout cannot restore authenticated state", async (t) => {
  const { mock, controller } = await fixture(t);
  const send = mock.sendMessage.bind(mock);
  let release;
  mock.sendMessage = async (input) => {
    const result = await send(input);
    await new Promise((resolve) => {
      release = resolve;
    });
    return result;
  };
  controller.setDraft("Delayed");
  const pending = controller.send("Delayed");
  while (!release) await new Promise((resolve) => setTimeout(resolve, 1));
  await controller.logout();
  release();
  await pending;
  assert.equal(controller.state.session, null);
  assert.deepEqual(controller.state.snapshot.messagesByScope, {});
});

test("completed attachments stay in their scope and support attachment-only sends", async (t) => {
  const { mock, controller } = await fixture(t);
  const original = controller.scopeId;
  mock.upload = async () => ({
    id: "file-test",
    filename: "test.txt",
    contentType: "text/plain",
    size: 4,
    kind: "file",
  });
  await controller.queueUpload({
    name: "test.txt",
    contentType: "text/plain",
    size: 4,
    purpose: "attachment",
    targetId: original,
  });
  assert.equal(controller.pendingUploads()[0].status, "completed");
  controller.selectScope(controller.state.snapshot.conversations[1].id);
  assert.equal(controller.pendingUploads().length, 0);
  assert.equal(await controller.send(""), false);
  controller.selectScope(original);
  let input;
  const send = mock.sendMessage.bind(mock);
  mock.sendMessage = async (value) => {
    input = value;
    return send(value);
  };
  assert.equal(await controller.send(""), true);
  assert.deepEqual(input.attachmentIds, ["file-test"]);
  assert.equal(controller.pendingUploads().length, 0);
});

test("cancelled upload cannot reappear after late completion", async (t) => {
  const { mock, controller } = await fixture(t);
  let release;
  mock.upload = async () => {
    await new Promise((resolve) => {
      release = resolve;
    });
    return { id: "late", filename: "test.txt", contentType: "text/plain", size: 4, kind: "file" };
  };
  const pending = controller.queueUpload({
    name: "test.txt",
    contentType: "text/plain",
    size: 4,
    purpose: "attachment",
    targetId: controller.scopeId,
  });
  controller.removeUpload(controller.pendingUploads()[0].id);
  release();
  await pending;
  assert.equal(controller.pendingUploads().length, 0);
  assert.equal(controller.state.uploads.length, 0);
});
