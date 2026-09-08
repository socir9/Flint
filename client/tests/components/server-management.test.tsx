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
  it("hides management actions when capabilities are absent", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("link", { name: "Drift Lab" }));
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "Create channel" })).not.toBeInTheDocument(),
    );
    expect(screen.queryByRole("button", { name: "Invitations" })).not.toBeInTheDocument();
  });
});
