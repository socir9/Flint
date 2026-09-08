import { test } from "node:test";
import assert from "node:assert/strict";
import { verifyMetadata } from "./arch-metadata.mjs";
const pkg = { version: "0.1.0-rc.0", homepage: "https://orbitchat.example", license: "UNLICENSED" };
const config = { pacman: { depends: ["gtk3", "nss"] } };
const metadata = `pkgname = orbitchat
pkgver = 0.1.0_rc.0-1
arch = x86_64
pkgdesc = OrbitChat desktop chat client
url = https://orbitchat.example
license = UNLICENSED
size = 100
depend = gtk3
depend = nss
`;
test("validates Arch-normalized prerelease version and exact metadata", () => {
  assert.equal(verifyMetadata(metadata, pkg, config).pkgname[0], "orbitchat");
});
test("rejects invalid architecture, version, dependencies, multiline description and empty package", () => {
  for (const [before, after] of [
    ["x86_64", "amd64"],
    ["0.1.0_rc.0-1", "0.1.0-1"],
    ["depend = gtk3", "depend = libgtk-3-0"],
    ["size = 100", "size = 0"],
    ["pkgdesc = OrbitChat desktop chat client", "pkgdesc = OrbitChat\n invalid continuation"],
  ])
    assert.throws(() => verifyMetadata(metadata.replace(before, after), pkg, config));
  assert.throws(() => verifyMetadata(metadata + "arch = x86_64\n", pkg, config));
});
