import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const source = readFileSync(new URL("../ui/widgets.slint", import.meta.url), "utf8");
const rgb = (hex) =>
  hex
    .slice(1)
    .match(/../g)
    .map((channel) => parseInt(channel, 16));
const luminance = (hex) =>
  rgb(hex)
    .map((value) => value / 255)
    .map((value) => (value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4))
    .reduce((sum, value, i) => sum + value * [0.2126, 0.7152, 0.0722][i], 0);
const contrast = (a, b) =>
  (Math.max(luminance(a), luminance(b)) + 0.05) / (Math.min(luminance(a), luminance(b)) + 0.05);
function darkToken(name) {
  const line = source
    .split("\n")
    .find((line) => new RegExp(`property <color> ${name}:`).test(line));
  assert.ok(line, `Missing shared token ${name}`);
  return line.match(/#[\da-f]{6}/gi).at(-1);
}
function token(name, theme) {
  const line = source
    .split("\n")
    .find((line) => new RegExp(`property <color> ${name}:`).test(line));
  assert.ok(line, `Missing shared token ${name}`);
  const values = line.match(/#[\da-f]{6}/gi);
  return theme === "light"
    ? values[0]
    : theme === "navy" && values.length === 3
      ? values[1]
      : values.at(-1);
}

test("default large dark surfaces are neutral, rather than blue-tinted", () => {
  for (const name of ["canvas", "rail", "sidebar", "surface", "hover", "border"]) {
    const channels = rgb(darkToken(name));
    assert.ok(Math.max(...channels) - Math.min(...channels) <= 5, `${name} must be neutral`);
  }
});
test("all normal text and auxiliary text have 4.5:1 contrast on readable surfaces", () => {
  for (const name of ["text", "secondary", "muted"]) {
    for (const surface of ["canvas", "sidebar", "surface", "hover"]) {
      assert.ok(
        contrast(darkToken(name), darkToken(surface)) >= 4.5,
        `${name} on ${surface} needs 4.5:1`,
      );
    }
  }
});
test("pressed, focus, error and warning states have shared semantic tokens", () => {
  for (const name of ["pressed", "focus", "error", "warning", "disabled-text"]) darkToken(name);
  assert.notEqual(darkToken("pressed"), darkToken("hover"));
  assert.ok(contrast(darkToken("focus"), darkToken("surface")) >= 3);
});

test("all selectable themes preserve readable text and visible keyboard focus", () => {
  for (const theme of ["dark", "light", "navy"]) {
    for (const foreground of ["text", "secondary", "muted"]) {
      for (const background of ["canvas", "sidebar", "surface", "hover"]) {
        assert.ok(
          contrast(token(foreground, theme), token(background, theme)) >= 4.5,
          `${theme}: ${foreground} on ${background}`,
        );
      }
    }
    assert.ok(
      contrast(token("focus", theme), token("surface", theme)) >= 3,
      `${theme}: keyboard focus`,
    );
  }
});
