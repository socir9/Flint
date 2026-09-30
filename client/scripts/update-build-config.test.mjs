import assert from "node:assert/strict";
import { generateKeyPairSync } from "node:crypto";
import test from "node:test";

import { createUpdateBuildConfig, renderUpdateBuildConfig } from "./update-build-config.mjs";

function publicKeyBase64(type = "ed25519") {
  const { publicKey } = generateKeyPairSync(type, type === "rsa" ? { modulusLength: 2048 } : {});
  return publicKey.export({ format: "der", type: "spki" }).toString("base64");
}

test("update checks are disabled by default when deployment configuration is absent", () => {
  assert.deepEqual(createUpdateBuildConfig({}), { sourceUrl: null, trustedKeys: {} });
});

test("accepts a credential-free HTTPS deployment source and trusted Ed25519 key map", () => {
  const key = publicKeyBase64();
  const config = createUpdateBuildConfig({
    ORBITCHAT_UPDATE_SOURCE_URL: "https://updates.orbitchat.example/releases",
    ORBITCHAT_UPDATE_TRUSTED_KEYS_JSON: JSON.stringify({ "release-2026": key }),
  });
  assert.deepEqual(config, {
    sourceUrl: "https://updates.orbitchat.example/releases/",
    trustedKeys: { "release-2026": key },
  });
  assert.match(renderUpdateBuildConfig(config), /release-2026/);
});

test("rejects partial configuration and non-HTTPS or credential-bearing sources", () => {
  const key = publicKeyBase64();
  assert.throws(
    () => createUpdateBuildConfig({ ORBITCHAT_UPDATE_SOURCE_URL: "https://updates.example.test" }),
    /configured together/,
  );
  for (const sourceUrl of [
    "http://updates.example.test/",
    "https://user:password@updates.example.test/",
    "https://updates.example.test/?token=secret",
    "https://updates.example.test/#fragment",
  ])
    assert.throws(
      () =>
        createUpdateBuildConfig({
          ORBITCHAT_UPDATE_SOURCE_URL: sourceUrl,
          ORBITCHAT_UPDATE_TRUSTED_KEYS_JSON: JSON.stringify({ key }),
        }),
      /credential-free HTTPS/,
    );
});

test("rejects malformed, empty, non-Ed25519, and excessive trusted-key sets", () => {
  const key = publicKeyBase64();
  const source = "https://updates.example.test/";
  const withKeys = (keys) =>
    createUpdateBuildConfig({
      ORBITCHAT_UPDATE_SOURCE_URL: source,
      ORBITCHAT_UPDATE_TRUSTED_KEYS_JSON: keys,
    });

  assert.throws(() => withKeys("{"), /valid JSON/);
  assert.throws(() => withKeys("{}"), /between one and eight/);
  assert.throws(() => withKeys(JSON.stringify({ key: "not-base64" })), /canonical base64/);
  assert.throws(() => withKeys(JSON.stringify({ rsa: publicKeyBase64("rsa") })), /Ed25519/);
  assert.throws(
    () =>
      withKeys(
        JSON.stringify({
          one: key,
          two: key,
          three: key,
          four: key,
          five: key,
          six: key,
          seven: key,
          eight: key,
          nine: key,
        }),
      ),
    /between one and eight/,
  );
});
