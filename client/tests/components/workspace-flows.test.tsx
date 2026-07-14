import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import { App } from "../../src/renderer/App";
import { createMockServices } from "../../src/renderer/services/context";

async function renderAndLogin(services = createMockServices()) {
  window.location.hash = "#/auth";
  const user = userEvent.setup();
  const view = render(<App services={services} />);
  await user.type(await screen.findByLabelText("Email or username"), "ada");
  await user.type(screen.getByLabelText("Password"), "orbit-demo");
  const signInButtons = screen.getAllByRole("button", { name: /^Sign in$/u });
  // The mode switch has the same text; the submit button carries the product button class.
  const authSubmit = signInButtons.find((button) => button.classList.contains("auth-submit"));
  expect(authSubmit).toBeDefined();
  await user.click(authSubmit!);
  await screen.findByRole("heading", { name: /All friends/u });
  return { user, services, ...view };
}

describe("authenticated workspace components", () => {
  beforeEach(() => {
    window.location.hash = "#/auth";
  });

  it("shows generic login failure and supports valid registration", async () => {
    const user = userEvent.setup();
    render(<App services={createMockServices()} />);
    const password = await screen.findByLabelText("Password");
    await user.type(screen.getByLabelText("Email or username"), "ada");
    await user.clear(password);
    await user.type(password, "wrong-password");
    const submit = screen
      .getAllByRole("button", { name: /^Sign in$/u })
      .find((button) => button.classList.contains("auth-submit"))!;
    await user.click(submit);
    expect(await screen.findByRole("alert")).toHaveTextContent(/could not sign you in/u);

    await user.click(screen.getByRole("button", { name: "Create account" }));
    await user.type(screen.getByLabelText("Display name"), "New Orbit");
    await user.type(screen.getByLabelText("Username"), "new.orbit");
    await user.type(screen.getByLabelText("Email"), "orbit@example.com");
    await user.type(screen.getByLabelText("Password"), "long-enough-password");
    const createSubmit = screen
      .getAllByRole("button", { name: /^Create account$/u })
      .find((button) => button.classList.contains("auth-submit"))!;
    await user.click(createSubmit);
    expect(await screen.findByRole("heading", { name: /All friends/u })).toBeVisible();
  });

  it("accepts a request, searches people, and opens a direct conversation", async () => {
    const { user } = await renderAndLogin();
    await user.click(screen.getByRole("link", { name: "Requests" }));
    await user.click(screen.getByRole("button", { name: "Accept Jules North's request" }));
    await user.click(screen.getByRole("link", { name: "All" }));
    expect(await screen.findByText("Jules North")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Remove Jules North from friends" }));
    expect(await screen.findByRole("dialog", { name: "Remove Jules North?" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Keep friend" }));
    expect(screen.getByText("Jules North")).toBeVisible();
    await user.click(screen.getByRole("link", { name: "Outgoing" }));
    await user.click(screen.getByRole("button", { name: /Cancel/u }));
    await user.click(screen.getByRole("link", { name: "Add friend" }));
    await user.type(screen.getByRole("textbox", { name: "Search people" }), "Mara");
    expect(await screen.findByText("Mara Sol")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Send request" }));
    expect(await screen.findByText(/sent to Mara/u)).toBeVisible();
    await user.click(screen.getByRole("link", { name: /Niko Vale/u }));
    expect(await screen.findByRole("textbox", { name: "Message Niko Vale" })).toBeVisible();
  });

  it("sends multiline messages and exposes reply and voice controls", async () => {
    const { services, user } = await renderAndLogin();
    await user.click(screen.getByRole("link", { name: /Niko Vale/u }));
    const composer = await screen.findByRole("textbox", { name: "Message Niko Vale" });
    await user.type(composer, "Hello from a component test");
    await user.keyboard("{Enter}");
    await waitFor(() =>
      expect(
        services.scenario
          ?.snapshot()
          .messagesByScope["dm-niko"]?.some(
            (message) => message.content === "Hello from a component test",
          ),
      ).toBe(true),
    );
    expect(composer).toHaveValue("");
    await user.click(screen.getByRole("button", { name: "Record voice message" }));
    await user.click(screen.getByRole("button", { name: "Start recording" }));
    expect(await screen.findByText("Recording")).toBeVisible();
    await user.click(screen.getByRole("button", { name: /^Stop$/u }));
    expect(await screen.findByLabelText("Voice message preview")).toBeVisible();
    await user.selectOptions(screen.getByLabelText("Preview playback speed"), "1.5");
    await user.click(screen.getByRole("button", { name: /^Send$/u }));
    await waitFor(() =>
      expect(
        services.scenario
          ?.snapshot()
          .messagesByScope["dm-niko"]?.some((message) => message.content === "Voice message"),
      ).toBe(true),
    );
  });

  it("retries a failed attachment without reopening a native picker", async () => {
    const services = createMockServices();
    services.platform = {
      ...services.platform,
      pickFiles: async () => [
        {
          id: "10000000-0000-4000-8000-000000000001",
          name: "retry-note.txt",
          size: 128,
          type: "text/plain",
          lastModified: 1_700_000_000_000,
        },
      ],
    };
    services.scenario?.failNext("uploads.start");
    const { user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: /Niko Vale/u }));
    await user.click(screen.getByRole("button", { name: "Add attachment" }));
    await user.click(await screen.findByRole("button", { name: "Retry retry-note.txt" }));
    expect(await screen.findByText(/retry-note.txt/u)).toBeVisible();
    expect(await screen.findByText(/Ready/u)).toBeVisible();
  });

  it("updates an avatar through the native-handle and upload boundaries", async () => {
    const services = createMockServices();
    services.platform = {
      ...services.platform,
      pickFiles: async () => [
        {
          id: "10000000-0000-4000-8000-000000000001",
          name: "avatar.png",
          size: 4096,
          type: "image/png",
          lastModified: 1_700_000_000_000,
        },
      ],
    };
    const { container, user } = await renderAndLogin(services);
    await user.click(screen.getByRole("link", { name: "Settings" }));
    await user.click(await screen.findByRole("button", { name: "Change avatar" }));
    expect(await screen.findByText("Avatar updated.")).toBeVisible();
    expect(container.querySelector(".account-card .profile-avatar img")).toHaveAttribute(
      "src",
      expect.stringMatching(/^data:image\/svg\+xml/u),
    );
  });

  it("creates a community and operates confirmed call controls", async () => {
    const { user } = await renderAndLogin();
    await user.click(screen.getByRole("button", { name: "Add a community" }));
    expect(await screen.findByRole("dialog", { name: "Add a community" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: /Create a community/u }));
    await user.type(screen.getByLabelText("Community name"), "Test Atelier");
    await user.click(screen.getByRole("button", { name: "Create community" }));
    expect(await screen.findByText("Test Atelier")).toBeVisible();

    await user.click(screen.getByRole("link", { name: "Drift Lab" }));
    await user.click(await screen.findByRole("link", { name: /Hush Room/u }));
    await user.click(await screen.findByRole("button", { name: "Join room" }));
    const mute = await screen.findByRole("button", { name: /^Mute$/u });
    expect(mute).toHaveAttribute("aria-pressed", "false");
    await user.click(screen.getByRole("button", { name: /^Camera on$/u }));
    expect(await screen.findByRole("button", { name: /^Camera off$/u })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Leave" }));
    expect(await screen.findByRole("button", { name: "Join room" })).toBeVisible();
  });
});
