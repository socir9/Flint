import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, writeFile, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { NativeFiles } from "../dist/test-exports.mjs";

test("native handles allow bounded reads, save exact bytes, and expire on logout", async (t) => {
  const directory = await mkdtemp(join(tmpdir(), "orbitchat-files-"));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const source = join(directory, "hello.txt"),
    destination = join(directory, "saved.txt");
  await writeFile(source, "hello world");
  const files = new NativeFiles(async (save) => [save ? destination : source]);
  const [file] = await files.pickFiles({ multiple: true, accept: [], purpose: "attachment" });
  assert.equal(file.name, "hello.txt");
  assert.equal(file.type, "text/plain");
  assert.equal(file.size, 11);
  assert.equal(
    Buffer.from(await files.readFileChunk({ id: file.id, offset: 6, length: 5 })).toString(),
    "world",
  );
  await assert.rejects(files.readFileChunk({ id: source, offset: 0, length: 5 }));
  await assert.rejects(files.readFileChunk({ id: file.id, offset: -1, length: 5 }));
  assert.equal(
    (await files.saveFile({ suggestedName: file.name, bytes: new TextEncoder().encode("saved") }))
      .status,
    "saved",
  );
  assert.equal(await readFile(destination, "utf8"), "saved");
  files.clear();
  await assert.rejects(files.readFileChunk({ id: file.id, offset: 0, length: 5 }), /Unknown/);
});

test("cancelled file selection creates no handle or output", async () => {
  const files = new NativeFiles(async () => []);
  assert.deepEqual(
    await files.pickFiles({ multiple: false, accept: [], purpose: "attachment" }),
    [],
  );
  assert.deepEqual(
    await files.saveFile({ suggestedName: "cancel.txt", bytes: new Uint8Array([1]) }),
    { status: "cancelled" },
  );
});

test("draft preference writes are coalesced and flushed on shutdown", async (t) => {
  const { FilePreferences } = await import("../dist/test-exports.mjs");
  const directory = await mkdtemp(join(tmpdir(), "orbitchat-preferences-"));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const path = join(directory, "preferences.json");
  const preferences = new FilePreferences(path);
  preferences.setItem("draft", "first");
  preferences.setItem("draft", "latest");
  assert.equal(preferences.getItem("draft"), "latest");
  await assert.rejects(readFile(path), { code: "ENOENT" });
  preferences.flush();
  assert.equal(new FilePreferences(path).getItem("draft"), "latest");
});
