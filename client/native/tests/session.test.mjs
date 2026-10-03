import test from "node:test";
import assert from "node:assert/strict";
import { SessionTransport } from "../dist/test-exports.mjs";

test("cookie rotation, path scoping, protected restart and clear", async () => {
  let stored;
  const calls = [];
  const secrets = {
    read: async () => stored,
    write: async (value) => {
      stored = value;
    },
    clear: async () => {
      stored = undefined;
    },
  };
  const fake = async (input, init) => {
    calls.push({ url: String(input), headers: new Headers(init.headers), redirect: init.redirect });
    return new Response("{}", {
      headers:
        calls.length === 1
          ? { "set-cookie": "refresh=first; Secure; HttpOnly; Path=/api/v1/auth" }
          : calls.length === 2
            ? { "set-cookie": "refresh=second; Secure; HttpOnly; Path=/api/v1/auth" }
            : {},
    });
  };
  const transport = new SessionTransport("https://chat.example/api/v1/", secrets, fake);
  await transport.restore();
  await transport.fetch("https://chat.example/api/v1/auth/login");
  await transport.fetch("https://chat.example/api/v1/auth/refresh");
  assert.equal(calls[1].headers.get("cookie"), "refresh=first");
  const restored = new SessionTransport("https://chat.example/api/v1/", secrets, fake);
  await restored.restore();
  await restored.fetch("https://chat.example/api/v1/auth/refresh");
  assert.equal(calls[2].headers.get("cookie"), "refresh=second");
  await restored.fetch("https://chat.example/api/v1/users/me");
  assert.equal(calls[3].headers.get("cookie"), null);
  assert.equal(calls[3].headers.get("origin"), "orbitchat://app");
  assert.equal(calls[3].redirect, "error");
  await assert.rejects(restored.fetch("https://other.example/api/v1/"), /origin/);
  await restored.clear();
  assert.equal(stored, undefined);
});

test("a late response cannot recreate cookies after session clear", async () => {
  let release;
  let writes = 0;
  const transport = new SessionTransport(
    "https://chat.example/",
    {
      read: async () => undefined,
      write: async () => {
        writes++;
      },
      clear: async () => {},
    },
    async () => {
      await new Promise((resolve) => {
        release = resolve;
      });
      return new Response("{}", { headers: { "set-cookie": "refresh=late; Secure; Path=/" } });
    },
  );
  const request = transport.fetch("https://chat.example/auth/refresh");
  while (!release) await new Promise((resolve) => setTimeout(resolve, 1));
  await transport.clear();
  release();
  await request;
  assert.equal(writes, 0);
});

test("network failures identify the server without including credentials or request contents", async () => {
  const failure = new TypeError("fetch failed");
  const transport = new SessionTransport(
    "https://chat.example/api/v1/",
    { read: async () => undefined, write: async () => {}, clear: async () => {} },
    async () => {
      throw failure;
    },
  );
  await assert.rejects(
    transport.fetch("https://chat.example/api/v1/auth/login", {
      method: "POST",
      body: '{"password":"private-test-value"}',
    }),
    (error) => {
      assert.match(error.message, /Could not connect to https:\/\/chat.example/);
      assert.ok(!error.message.includes("private-test-value"));
      assert.equal(error.cause, failure);
      return true;
    },
  );
});
