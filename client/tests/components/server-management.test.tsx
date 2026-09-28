import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { App } from "../../src/renderer/App";
import { createMockServices } from "../../src/renderer/services/context";

async function setup() {
  window.location.hash = "#/auth";
  const services = createMockServices();
  const user = userEvent.setup();
  await services.auth.login({ identifier: "ada", password: "orbit-demo" });
  const server = await services.servers.createServer("Management test");
  render(<App services={services} />);
  await screen.findByRole("heading", { name: /All friends/u });
  await user.click(await screen.findByRole("link", { name: "Management test" }));
  await screen.findByRole("button", { name: "Create channel" });
  return { user, services, server };
}
describe("server management", () => {
  it("creates both channel kinds, shows immediate state, and revokes an invitation", async () => {
    const { user, services, server } = await setup();
    for (const kind of ["text", "voice"]) {
      await user.click(screen.getByRole("button", { name: "Create channel" }));
      await user.type(screen.getByLabelText("Channel name"), `${kind}-new`);
      await user.selectOptions(screen.getByLabelText("Channel type"), kind);
      await user.click(screen.getByRole("button", { name: "Create" }));
      expect(await screen.findByText("Channel created.")).toBeVisible();
      expect(await screen.findByRole("link", { name: `${kind}-new` })).toBeVisible();
      await user.keyboard("{Escape}");
    }
    await user.click(screen.getByRole("button", { name: "Invitations" }));
    await user.selectOptions(screen.getByLabelText("Invitation expiry"), "3600");
    await user.click(screen.getByRole("button", { name: "Create invitation" }));
    expect(await screen.findByLabelText("Invitation code")).toBeVisible();
    const invites = await services.servers.listInvitations(server.id);
    expect(invites).toHaveLength(1);
    await user.click(screen.getByRole("button", { name: "Revoke invitation" }));
    await waitFor(() => expect(screen.queryByLabelText("Invitation code")).not.toBeInTheDocument());
    expect(await services.servers.listInvitations(server.id)).toEqual([]);
  });
  it("opens the authorized ban list from server management", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: "Server bans" }));
    const list = await screen.findByRole("dialog", { name: "Server bans" });
    expect(list).toHaveTextContent("No active bans found.");
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Server bans" })).toBeNull();
  });
  it("opens the protected server audit log", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: "Server audit log" }));
    expect(await screen.findByRole("dialog", { name: "Server audit log" })).toHaveTextContent(
      "No activity found.",
    );
  });
  it("configures slowmode for a text channel and refreshes the displayed interval", async () => {
    const { user, services, server } = await setup();
    await user.click(screen.getByRole("button", { name: "Channel slowmode" }));
    const dialog = screen.getByRole("dialog", { name: "Channel slowmode" });
    await user.selectOptions(screen.getByLabelText("Text channel"), server.channels[0]!.id);
    await user.clear(screen.getByLabelText("Wait between messages"));
    await user.type(screen.getByLabelText("Wait between messages"), "30");
    await user.type(screen.getByLabelText(/Reason/u), "Raid mitigation");
    await user.click(screen.getByRole("button", { name: "Save slowmode" }));
    expect(await screen.findByText("Slowmode updated.")).toBeVisible();
    expect((await services.channels.listChannels(server.id))[0]?.slowmodeSeconds).toBe(30);
    expect(dialog).toHaveTextContent("30 seconds");
    await user.keyboard("{Escape}");
    await user.click(screen.getByRole("button", { name: "Channel slowmode" }));
    expect(screen.getByLabelText("Wait between messages")).toHaveValue(30);
    await user.clear(screen.getByLabelText("Wait between messages"));
    await user.type(screen.getByLabelText("Wait between messages"), "37");
    await user.click(screen.getByRole("button", { name: "Save slowmode" }));
    await waitFor(async () =>
      expect((await services.channels.listChannels(server.id))[0]?.slowmodeSeconds).toBe(37),
    );
  });
  it("hides management actions when capabilities are absent", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("link", { name: "Drift Lab" }));
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "Create channel" })).not.toBeInTheDocument(),
    );
    expect(screen.queryByRole("button", { name: "Invitations" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Server bans" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Server audit log" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Channel slowmode" })).not.toBeInTheDocument();
  });
});
