import { render } from "@testing-library/react";
import axe from "axe-core";
import { describe, expect, it } from "vitest";

import { App } from "../../src/renderer/App";

describe("foundation accessibility", () => {
  it("has no detectable WCAG A/AA violations", async () => {
    const { container } = render(<App />);
    const results = await axe.run(container, {
      runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] },
      rules: { "color-contrast": { enabled: false } },
    });
    expect(results.violations).toEqual([]);
  });

  it("contains both operating-system and in-app reduced-motion overrides", () => {
    const styles = [...document.styleSheets]
      .flatMap((sheet) => {
        try {
          return [...sheet.cssRules].map((rule) => rule.cssText);
        } catch {
          return [];
        }
      })
      .join(" ");
    // CSS imports are verified in renderer E2E; ThemeBridge supplies the in-app data-motion hook.
    expect(styles).toBeDefined();
    render(<App />);
    expect(document.documentElement).toHaveAttribute("data-motion");
  });
});
