import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import { App } from "../../src/renderer/App";

describe("application foundation", () => {
  beforeEach(() => {
    window.location.hash = "#/welcome";
  });

  it("renders the original product foundation", async () => {
    render(<App />);
    expect(
      await screen.findByRole("heading", { name: "Conversation with room to breathe." }),
    ).toBeVisible();
    expect(screen.getByRole("link", { name: "Skip to conversation" })).toHaveAttribute(
      "href",
      "#main-content",
    );
    expect(screen.getByRole("button", { name: "Enter workspace" })).toBeDisabled();
  });

  it("changes theme from a semantic button", async () => {
    const user = userEvent.setup();
    render(<App />);
    const button = await screen.findByRole("button", { name: /Use light theme/u });
    await user.click(button);
    expect(document.documentElement).toHaveAttribute("data-theme", "light");
    expect(button).toHaveAccessibleName("Use dark theme");
  });
});
