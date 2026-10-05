import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "vitest";

import { FilePreferences } from "../fixtures/native-legacy-preferences";

// Retained requirement/reference. Passing this does not prove Rust draft persistence.
test("legacy native draft writes coalesce and survive an orderly restart", async () => {
  const directory = await mkdtemp(join(tmpdir(), "orbitchat-retained-draft-"));
  try {
    const path = join(directory, "preferences.json");
    const preferences = new FilePreferences(path);
    preferences.setItem("draft", "first");
    preferences.setItem("draft", "latest");
    expect(preferences.getItem("draft")).toBe("latest");
    await expect(readFile(path)).rejects.toMatchObject({ code: "ENOENT" });
    preferences.flush();
    expect(new FilePreferences(path).getItem("draft")).toBe("latest");
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});
