import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, describe, expect, it, vi } from "vitest";

import { App } from "../../src/renderer/App";
import { createMockServices } from "../../src/renderer/services/context";

const wcag = {
  runOnly: { type: "tag" as const, values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] },
  rules: { "color-contrast": { enabled: false } },
};

describe("workspace accessibility", () => {
  afterEach(() => vi.restoreAllMocks());

  it("has no automated WCAG A/AA violations on authentication", async () => {
    window.location.hash = "#/auth";
    const { container } = render(<App services={createMockServices()} />);
    await screen.findByRole("heading", { name: "Sign in to your space" });
    expect((await axe.run(container, wcag)).violations).toEqual([]);
  });

  it("has no automated WCAG A/AA violations in friends and call views", async () => {
    window.location.hash = "#/auth";
    const user = userEvent.setup();
    const { container } = render(<App services={createMockServices()} />);
    await user.type(await screen.findByLabelText("Email or username"), "ada");
    await user.type(screen.getByLabelText("Password"), "orbit-demo");
    const submit = (await screen.findAllByRole("button", { name: /^Sign in$/u })).find((button) =>
      button.classList.contains("auth-submit"),
    )!;
    await user.click(submit);
    await screen.findByRole("heading", { name: /All friends/u });
    expect((await axe.run(container, wcag)).violations).toEqual([]);

    await user.click(screen.getByRole("link", { name: "Drift Lab" }));
    await user.click(await screen.findByRole("link", { name: /Hush Room/u }));
    await user.click(await screen.findByRole("button", { name: "Join room" }));
    await screen.findByRole("button", { name: /^Mute$/u });
    expect((await axe.run(container, wcag)).violations).toEqual([]);
  });

  it("keeps moderation controls and confirmation keyboard accessible", async () => {
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(700);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(800);
    window.location.hash = "#/auth";
    const services = createMockServices();
    await services.auth.login({ identifier: "ada", password: "orbit-demo" });
    await services.servers.joinInvitation("ORBIT-2026");
    const user = userEvent.setup();
    render(<App services={services} />);
    await screen.findByRole("heading", { name: /All friends/u });
    await user.click(screen.getByRole("link", { name: "Signal Commons" }));
    const members = await screen.findByRole("complementary", { name: "Signal Commons members" });
    await user.click(within(members).getByRole("button", { name: /Luma Rowan/u }));
    const profile = screen.getByRole("dialog", { name: "Luma Rowan profile" });
    expect((await axe.run(document.body, wcag)).violations).toEqual([]);
    await user.click(within(profile).getByRole("button", { name: "Time out" }));
    const dialog = screen.getByRole("dialog", { name: "Time out Luma Rowan" });
    expect(dialog).toContainElement(document.activeElement as HTMLElement);
    expect((await axe.run(document.body, wcag)).violations).toEqual([]);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Time out Luma Rowan" })).toBeNull();
  });

  it("keeps ban, audit, and slowmode dialogs accessible at minimum desktop width", async () => {
    window.innerWidth = 720;
    window.location.hash = "#/auth";
    const services = createMockServices();
    await services.auth.login({ identifier: "ada", password: "orbit-demo" });
    await services.servers.joinInvitation("ORBIT-2026");
    const user = userEvent.setup();
    render(<App services={services} />);
    await screen.findByRole("heading", { name: /All friends/u });
    await user.click(screen.getByRole("link", { name: "Signal Commons" }));
    for (const name of ["Server bans", "Server audit log", "Channel slowmode"]) {
      await user.click(await screen.findByRole("button", { name }));
      expect(await screen.findByRole("dialog", { name })).toContainElement(
        document.activeElement as HTMLElement,
      );
      expect((await axe.run(document.body, wcag)).violations).toEqual([]);
      await user.keyboard("{Escape}");
      expect(screen.queryByRole("dialog", { name })).toBeNull();
    }
  });
});
