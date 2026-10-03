import test from "node:test";
import assert from "node:assert/strict";
import {
  DirectCallController,
  NativeController,
  DeterministicMockClient,
} from "../dist/test-exports.mjs";

async function fixture(t) {
  const api = new DeterministicMockClient({ latencyMs: 0 });
  const controller = new NativeController(
    api,
    api,
    { getItem: () => null, setItem() {}, removeItem() {} },
    async () => {},
  );
  await controller.start();
  await controller.authenticate({ identifier: "ada", password: "orbit-demo" });
  const joins = [];
  let leaves = 0;
  const signaling = new DirectCallController(
    api,
    api,
    {
      join: async (...args) => {
        joins.push(args);
      },
      leave: async () => {
        leaves++;
      },
      getSnapshot: () => ({ status: "connected" }),
    },
    () => controller.state,
    (action) => controller.dispatch(action),
  );
  const off = controller.subscribe(() => {
    signaling.setAccount(controller.state.session?.user.id);
    signaling.syncState();
  });
  t.after(async () => {
    off();
    signaling.stop();
    await controller.dispose();
  });
  return { api, controller, signaling, joins, leaves: () => leaves };
}

test("shared direct-call policy sends start/end commands and uses the direct-call media resource", async (t) => {
  const { controller, signaling, joins, leaves } = await fixture(t);
  const id = controller.state.snapshot.conversations[0].id;
  await signaling.startDirectCall(id);
  assert.equal(controller.state.activeDirectCallId, id);
  assert.deepEqual(joins, [[id, "direct_call"]]);
  await signaling.endDirectCall();
  assert.equal(controller.state.activeDirectCallId, null);
  assert.ok(leaves() > 0);
});

test("late invitation acceptance cannot join media after account logout", async (t) => {
  const { api, controller, signaling, joins } = await fixture(t);
  const command = api.commandDirectCall.bind(api);
  let release;
  api.commandDirectCall = async (id, input) => {
    const result = await command(id, input);
    if (input.action === "start")
      await new Promise((resolve) => {
        release = resolve;
      });
    return result;
  };
  const pending = signaling.startDirectCall(controller.state.snapshot.conversations[0].id);
  while (!release) await new Promise((resolve) => setTimeout(resolve, 1));
  await controller.logout();
  release();
  await pending;
  assert.deepEqual(joins, []);
  assert.equal(controller.state.activeDirectCallId, null);
  assert.equal(controller.state.session, null);
});
