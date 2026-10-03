import test from "node:test";
import assert from "node:assert/strict";
import { nativeServiceConfig } from "../dist/test-exports.mjs";

test("normal desktop startup uses the hosted API and matching media origins", () => {
  const config = nativeServiceConfig({});
  assert.equal(config.baseUrl, "https://ghostdrive.zapto.org/api/v1/");
  assert.equal(config.mode, "production");
  assert.ok(config.mediaOrigins.has("wss://ghostdrive.zapto.org:9447"));
});

test("local development remains explicit and custom HTTPS endpoints are preserved", () => {
  assert.equal(
    nativeServiceConfig({ NODE_ENV: "development" }).baseUrl,
    "http://127.0.0.1:8000/api/v1/",
  );
  const custom = nativeServiceConfig({
    ORBITCHAT_API_BASE_URL: "https://staging.example/api/v1",
    ORBITCHAT_PUBLIC_CONNECT_ORIGINS_JSON: '["wss://media.staging.example"]',
  });
  assert.equal(custom.baseUrl, "https://staging.example/api/v1/");
  assert.deepEqual([...custom.mediaOrigins], ["wss://media.staging.example"]);
  assert.throws(
    () => nativeServiceConfig({ ORBITCHAT_API_BASE_URL: "http://127.0.0.1:8000/api/v1/" }),
    /HTTPS/,
  );
});
