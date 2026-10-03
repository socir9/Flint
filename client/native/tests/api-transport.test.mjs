import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { ApiClient } from "../dist/test-exports.mjs";

test("native upload injection preserves prepare, checksum, scope, complete and download contracts", async () => {
  const requests = [],
    transfers = [],
    progress = [];
  const prepared = {
    id: "upload-one",
    filename: "note.txt",
    claimed_content_type: "text/plain",
    detected_content_type: null,
    expected_size: 4,
    actual_size: null,
    voice: null,
    upload_method: "POST",
    upload_url: "https://storage.example/object",
    upload_fields: { key: "object" },
  };
  const client = new ApiClient({
    baseUrl: "https://api.example/api/v1/",
    platform: {},
    fetchImplementation: async (input, init) => {
      const path = new URL(String(input)).pathname;
      requests.push({ path, body: init.body ? JSON.parse(init.body) : undefined });
      if (path.endsWith("/prepare")) return Response.json(prepared);
      if (path.endsWith("/complete"))
        return Response.json({
          ...prepared,
          state: "ready",
          actual_size: 4,
          detected_content_type: "text/plain",
        });
      if (path.endsWith("/content")) return new Response(new Uint8Array([1, 2, 3]));
      throw new Error(`Unexpected API request ${path}`);
    },
    uploadImplementation: async (grant, blob, filename, report, signal) => {
      signal.throwIfAborted();
      transfers.push({ grant, bytes: await blob.text(), filename });
      report(0.5);
    },
  });
  const result = await client.upload(
    {
      name: "note.txt",
      contentType: "text/plain",
      size: 4,
      purpose: "attachment",
      targetId: "conversation-one",
      source: { kind: "blob", blob: new Blob(["test"]) },
    },
    (value) => progress.push(value),
    new AbortController().signal,
  );
  assert.equal(transfers.length, 1);
  assert.equal(transfers[0].bytes, "test");
  assert.equal(transfers[0].filename, "note.txt");
  assert.equal(requests[0].body.checksum_sha256, createHash("sha256").update("test").digest("hex"));
  assert.equal(requests[0].body.conversation_id, "conversation-one");
  assert.equal(requests[0].body.purpose, "attachment");
  assert.equal(requests[1].path, "/api/v1/uploads/upload-one/complete");
  assert.equal(result.id, "upload-one");
  assert.equal(result.kind, "file");
  assert.equal(progress.at(-1), 1);
  assert.deepEqual(await client.download(result.id), new Uint8Array([1, 2, 3]));
  const abort = new AbortController();
  abort.abort();
  await assert.rejects(
    client.upload(
      {
        name: "note.txt",
        contentType: "text/plain",
        size: 4,
        purpose: "attachment",
        targetId: "conversation-one",
        source: { kind: "blob", blob: new Blob(["test"]) },
      },
      () => {},
      abort.signal,
    ),
  );
  assert.equal(transfers.length, 1);
});
