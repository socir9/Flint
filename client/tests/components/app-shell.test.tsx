import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { App } from "../../src/renderer/App";
import { createMockServices } from "../../src/renderer/services/context";
import type { UpdateState } from "../../src/shared/update";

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

  it("shows update state and uses the typed Windows restart action", async () => {
    const user = userEvent.setup();
    const services = createMockServices();
    await services.auth.login({ identifier: "ada", password: "orbit-demo" });
    let state: UpdateState = {
      status: "available",
      currentVersion: "0.1.0-rc.0",
      availableVersion: "0.1.0-rc.1",
      distribution: "windows-nsis",
      lastCheckedAt: "2026-09-29T12:00:00.000Z",
    };
    const listeners = new Set<(next: UpdateState) => void>();
    const applyUpdate = vi.fn(async () => {
      state = {
        status: "applying",
        currentVersion: "0.1.0-rc.0",
        availableVersion: "0.1.0-rc.1",
        distribution: "windows-nsis",
        lastCheckedAt: state.lastCheckedAt,
      };
      listeners.forEach((listener) => listener(state));
      return state;
    });
    services.platform = {
      ...services.platform,
      getUpdateState: async () => state,
      checkForUpdates: async () => state,
      downloadUpdate: async () => {
        state = {
          status: "ready-to-apply",
          currentVersion: "0.1.0-rc.0",
          availableVersion: "0.1.0-rc.1",
          distribution: "windows-nsis",
          lastCheckedAt: state.lastCheckedAt,
          size: 1024,
          applyAction: "restart-and-install",
          instruction: "OrbitChat will close and install the verified update, then restart.",
        };
        listeners.forEach((listener) => listener(state));
        return state;
      },
      applyUpdate,
      onUpdateState: (listener) => {
        listeners.add(listener);
        return () => listeners.delete(listener);
      },
    };
    window.location.hash = "#/app/settings/about";
    render(<App services={services} />);

    expect(await screen.findByRole("heading", { name: "About OrbitChat" })).toBeVisible();
    expect(await screen.findByText("Version 0.1.0-rc.1 is available.")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Download" }));
    expect(await screen.findByText(/verified update, then restart/u)).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Restart and install" }));

    expect(
      await screen.findByText("Restarting OrbitChat to apply the verified update…"),
    ).toBeVisible();
    expect(applyUpdate).toHaveBeenCalledOnce();
  });
});
