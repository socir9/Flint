import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
describe("Electron security baseline", () => it("enables isolation and disables node integration", () => { const source = readFileSync(new URL("../src/main.ts", import.meta.url), "utf8"); expect(source).toContain("contextIsolation: true"); expect(source).toContain("nodeIntegration: false"); expect(source).toContain("sandbox: true"); }));
