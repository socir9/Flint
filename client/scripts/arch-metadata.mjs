import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import yaml from "js-yaml";

export function verifyMetadata(text, pkg, config) {
  const fields = new Map();
  for (const line of text.split(/\r?\n/)) {
    if (!line || line.startsWith("#")) continue;
    const match = line.match(/^([a-z][a-z0-9_]*) = (.+)$/);
    assert.ok(match, "Malformed .PKGINFO line");
    const [, key, value] = match;
    fields.set(key, [...(fields.get(key) ?? []), value]);
  }
  for (const [key, expected] of Object.entries({
    pkgname: "orbitchat",
    pkgver: `${pkg.version.replaceAll("-", "_")}-1`,
    arch: "x86_64",
    pkgdesc: "OrbitChat desktop chat client",
    url: pkg.homepage,
    license: pkg.license,
  }))
    assert.deepEqual(fields.get(key), [expected], `Invalid ${key}`);
  assert.deepEqual(fields.get("depend")?.sort(), [...config.pacman.depends].sort());
  assert.ok(Number(fields.get("size")?.[0]) > 0, "Package must not be empty");
  return Object.fromEntries(fields);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  verifyMetadata(
    readFileSync(0, "utf8"),
    JSON.parse(readFileSync("package.json", "utf8")),
    yaml.load(readFileSync("electron-builder.yml", "utf8")),
  );
}
