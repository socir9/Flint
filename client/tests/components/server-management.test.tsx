import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { App } from "../../src/renderer/App";
import { ROLE_PERMISSION_REGISTRY } from "../../src/renderer/features/servers/role-permissions";
import { ApiClientError } from "../../src/renderer/services/api/ApiClient";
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
    const { user, services } = await setup();
    await user.click(screen.getByRole("link", { name: "Drift Lab" }));
    const driftLab = (await services.servers.listServers()).find(
      (item) => item.id === "server-drift",
    );
    expect(driftLab?.capabilities?.manage_channels).not.toBe(true);
    expect(screen.getByRole("navigation", { name: "Drift Lab channels" })).toBeVisible();
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "Create channel" })).not.toBeInTheDocument(),
    );
    expect(screen.queryByRole("button", { name: "Invitations" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Server bans" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Server audit log" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Channel slowmode" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Roles & permissions" })).not.toBeInTheDocument();
  });

  it("creates, renames, collapses, assigns, and deletes categories without deleting child channels", async () => {
    const { user, services, server } = await setup();
    await user.click(screen.getByRole("button", { name: "Manage categories" }));
    await user.type(screen.getByLabelText("New category name"), "Voice");
    await user.click(screen.getByRole("button", { name: "Create category" }));
    expect(await screen.findByText("Category created.")).toBeVisible();
    const category = (await services.channels.listChannels(server.id)).find(
      (channel) => channel.kind === "category",
    );
    expect(category).toBeDefined();
    if (!category) throw new Error("Expected the server to create a category");

    const categoryName = screen.getByRole("textbox", { name: "Name for Voice" });
    await user.clear(categoryName);
    await user.type(categoryName, "Operations");
    await user.click(screen.getByRole("button", { name: "Save category" }));
    expect(await screen.findByText("Category renamed.")).toBeVisible();
    await user.keyboard("{Escape}");

    await user.click(screen.getByRole("button", { name: "Create channel" }));
    await user.type(screen.getByLabelText("Channel name"), "briefing");
    await user.selectOptions(screen.getByLabelText("Channel type"), "voice");
    await user.selectOptions(screen.getByLabelText("Category"), category.id);
    await user.click(screen.getByRole("button", { name: "Create" }));
    expect(await screen.findByRole("link", { name: "briefing" })).toBeVisible();
    expect(
      (await services.channels.listChannels(server.id)).find(
        (channel) => channel.name === "briefing",
      )?.categoryId,
    ).toBe(category.id);

    const collapsed = screen.getByRole("button", { name: "Collapse category Operations" });
    expect(collapsed).toHaveAttribute("aria-expanded", "true");
    await user.click(collapsed);
    expect(screen.getByRole("button", { name: "Expand category Operations" })).toHaveAttribute(
      "aria-expanded",
      "false",
    );
    expect(screen.queryByRole("link", { name: "briefing" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Expand category Operations" }));

    await user.click(screen.getByRole("button", { name: "Manage categories" }));
    await user.click(screen.getByRole("button", { name: "Delete category" }));
    expect(
      await screen.findByText("Category deleted. Its channels are now uncategorized."),
    ).toBeVisible();
    const channels = await services.channels.listChannels(server.id);
    expect(channels.some((channel) => channel.id === category.id)).toBe(false);
    expect(channels.find((channel) => channel.name === "briefing")).toMatchObject({
      kind: "voice",
      categoryId: null,
    });
    await user.keyboard("{Escape}");
    expect(await screen.findByRole("link", { name: "briefing" })).toBeVisible();
  });

  it("supports keyboard reordering and leaves canonical order unchanged after a rejected move", async () => {
    const { user, services, server } = await setup();
    await user.click(screen.getByRole("button", { name: "Create channel" }));
    await user.type(screen.getByLabelText("Channel name"), "second");
    await user.selectOptions(screen.getByLabelText("Channel type"), "text");
    await user.click(screen.getByRole("button", { name: "Create" }));
    expect(await screen.findByRole("link", { name: "second" })).toBeVisible();
    const names = async () =>
      (await services.channels.listChannels(server.id))
        .sort((left, right) => left.position - right.position)
        .map((channel) => channel.name);

    await user.click(screen.getByRole("button", { name: "Move welcome down" }));
    await waitFor(async () => expect(await names()).toEqual(["second", "welcome"]));

    const update = vi
      .spyOn(services.channels, "updateChannel")
      .mockRejectedValueOnce(new Error("permission denied"));
    await user.click(screen.getByRole("button", { name: "Move welcome up" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("could not save this order");
    expect(await names()).toEqual(["second", "welcome"]);
    expect(update).toHaveBeenCalledOnce();
    update.mockRestore();
  });

  it("moves channels between categories and reorders categories with drag-and-drop", async () => {
    window.location.hash = "#/auth";
    const services = createMockServices();
    const user = userEvent.setup();
    await services.auth.login({ identifier: "ada", password: "orbit-demo" });
    const server = await services.servers.createServer("Drag order");
    const firstCategory = await services.channels.createChannel(server.id, {
      name: "Voice",
      kind: "category",
    });
    const secondCategory = await services.channels.createChannel(server.id, {
      name: "Text",
      kind: "category",
    });
    await services.channels.createChannel(server.id, {
      name: "Announcements",
      kind: "category",
    });
    const alpha = await services.channels.createChannel(server.id, {
      name: "alpha",
      kind: "voice",
      categoryId: firstCategory.id,
    });
    const beta = await services.channels.createChannel(server.id, {
      name: "beta",
      kind: "voice",
      categoryId: firstCategory.id,
    });
    render(<App services={services} />);
    await screen.findByRole("heading", { name: /All friends/u });
    await user.click(await screen.findByRole("link", { name: "Drag order" }));
    const navigation = await screen.findByRole("navigation", { name: "Drag order channels" });
    const updateChannel = vi.spyOn(services.channels, "updateChannel");
    const data = new Map<string, string>();
    const dataTransfer = {
      effectAllowed: "all",
      setData: (type: string, value: string) => data.set(type, value),
      getData: (type: string) => data.get(type) ?? "",
    } as unknown as DataTransfer;
    const setRect = (element: Element) => {
      Object.defineProperty(element, "getBoundingClientRect", {
        configurable: true,
        value: () => ({
          top: 0,
          right: 100,
          bottom: 40,
          left: 0,
          width: 100,
          height: 40,
          x: 0,
          y: 0,
          toJSON: () => ({}),
        }),
      });
    };
    const row = (name: string) => {
      const element = screen.getByRole("link", { name }).closest<HTMLElement>(".channel-nav__row");
      if (!element) throw new Error(`Missing channel row ${name}`);
      return element;
    };
    const orderedCategories = async () =>
      (await services.channels.listChannels(server.id))
        .filter((channel) => channel.kind === "category")
        .sort((left, right) => left.position - right.position)
        .map((channel) => channel.name);

    const betaRow = row("beta");
    const alphaRow = row("alpha");
    setRect(alphaRow);
    fireEvent.dragStart(betaRow, { dataTransfer });
    fireEvent.dragOver(alphaRow, { dataTransfer });
    fireEvent.drop(alphaRow, { dataTransfer, clientY: 1 });
    await waitFor(async () => {
      const children = (await services.channels.listChannels(server.id))
        .filter((channel) => channel.categoryId === firstCategory.id)
        .sort((left, right) => left.position - right.position);
      expect(children.map((channel) => channel.name)).toEqual(["beta", "alpha"]);
    });
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Move beta down" })).toBeEnabled(),
    );

    const secondHeading = screen.getByRole("button", {
      name: "Collapse category Text",
    }).parentElement;
    if (!(secondHeading instanceof HTMLElement)) throw new Error("Missing second category heading");
    setRect(secondHeading);
    fireEvent.dragStart(row("beta"), { dataTransfer });
    fireEvent.dragOver(secondHeading, { dataTransfer });
    fireEvent.drop(secondHeading, { dataTransfer, clientY: 39 });
    await waitFor(() =>
      expect(updateChannel).toHaveBeenLastCalledWith(
        beta.id,
        expect.objectContaining({ categoryId: secondCategory.id }),
      ),
    );
    await waitFor(async () =>
      expect(
        (await services.channels.listChannels(server.id)).find((channel) => channel.id === beta.id)
          ?.categoryId,
      ).toBe(secondCategory.id),
    );
    await waitFor(() =>
      expect(screen.getByRole("combobox", { name: "Move beta to category" })).toHaveValue(
        secondCategory.id,
      ),
    );

    const uncategorized = navigation.querySelector<HTMLElement>(".channel-nav__group:last-child");
    if (!uncategorized) throw new Error("Missing uncategorized group");
    fireEvent.dragStart(row("beta"), { dataTransfer });
    fireEvent.dragOver(uncategorized, { dataTransfer });
    fireEvent.drop(uncategorized, { dataTransfer, clientY: 1 });
    await waitFor(async () =>
      expect(
        (await services.channels.listChannels(server.id)).find((channel) => channel.id === beta.id)
          ?.categoryId,
      ).toBeNull(),
    );
    await waitFor(() =>
      expect(screen.getByRole("combobox", { name: "Move beta to category" })).toHaveValue(""),
    );

    const firstHeading = screen.getByRole("button", {
      name: "Collapse category Voice",
    }).parentElement;
    if (!(firstHeading instanceof HTMLElement)) throw new Error("Missing first category heading");
    fireEvent.dragStart(firstHeading, { dataTransfer });
    fireEvent.dragOver(secondHeading, { dataTransfer });
    fireEvent.drop(secondHeading, { dataTransfer, clientY: 39 });
    await waitFor(async () =>
      expect(await orderedCategories()).toEqual(["Text", "Voice", "Announcements"]),
    );
    expect(alpha.categoryId).toBe(firstCategory.id);
  });

  it("groups role permissions, saves exact bits, refreshes role.updated, and explains Administrator", async () => {
    const { user, services, server } = await setup();
    const listRoles = vi.spyOn(services.roles, "listRoles");
    await user.click(screen.getByRole("button", { name: "Roles & permissions" }));
    await screen.findByRole("navigation", { name: "Server roles" });
    await user.click(await screen.findByRole("button", { name: "Community member" }));

    for (const group of [
      "General",
      "Messages",
      "Channels",
      "Voice & Video",
      "Member Moderation",
      "Management",
      "Advanced",
    ])
      expect(screen.getByRole("group", { name: group })).toBeVisible();

    const sendMessages = ROLE_PERMISSION_REGISTRY.find(
      (permission) => permission.key === "SEND_MESSAGES",
    )!;
    const sendCheckbox = screen.getByRole("checkbox", { name: /Send messages and attachments/u });
    expect(sendCheckbox).not.toBeChecked();
    await user.click(sendCheckbox);
    await user.click(screen.getByRole("button", { name: "Save permissions" }));
    expect(await screen.findByText("Saved permissions for Community member.")).toBeVisible();
    await waitFor(() => expect(listRoles).toHaveBeenCalledTimes(2));
    const saved = (await services.roles.listRoles(server.id)).find(
      (role) => role.name === "Community member",
    );
    expect(saved?.permissions).toBe(sendMessages.bit);

    await user.click(screen.getByRole("checkbox", { name: /Administrator/u }));
    expect(
      screen.getByText(
        /Administrator grants every capability and bypasses ordinary permission checks/u,
      ),
    ).toBeVisible();
  });

  it("keeps managed and at-or-above-hierarchy roles read-only", async () => {
    const { user, services, server } = await setup();
    const roles = await services.roles.listRoles(server.id);
    const memberRole = roles.find((role) => role.name === "Community member");
    expect(memberRole).toBeDefined();
    if (!memberRole) throw new Error("Expected a mock community member role");

    await user.click(screen.getByRole("button", { name: "Roles & permissions" }));
    await screen.findByRole("navigation", { name: "Server roles" });
    await user.click(screen.getByRole("button", { name: /^@everyone/u }));
    expect(screen.getByText("This managed role is read-only.")).toBeVisible();
    expect(
      screen.getAllByRole("checkbox").every((checkbox) => (checkbox as HTMLInputElement).disabled),
    ).toBe(true);

    const actorId = server.ownerId;
    if (!actorId) throw new Error("Expected owner identity on the server");
    const elevated = {
      ...server,
      ownerId: "another-owner",
      memberships: [{ memberId: "actor-member", userId: actorId, roleIds: [memberRole.id] }],
    };
    const listServers = vi.spyOn(services.servers, "listServers").mockResolvedValue([elevated]);
    services.scenario?.emitDuplicate({
      id: "member-role-changed",
      type: "member.updated",
      sequence: 900,
      data: { server_id: server.id, member_id: "actor-member" },
    });
    await waitFor(() => expect(listServers).toHaveBeenCalled());
    await user.click(screen.getByRole("button", { name: "Community member" }));
    expect(
      screen.getByText("This role is at or above your highest role and is read-only."),
    ).toBeVisible();
    expect(screen.getByRole("button", { name: "Save permissions" })).toBeDisabled();
  });

  it("keeps rejected permission drafts visible as errors without changing canonical role state", async () => {
    const { user, services, server } = await setup();
    await user.click(screen.getByRole("button", { name: "Roles & permissions" }));
    await screen.findByRole("navigation", { name: "Server roles" });
    await user.click(screen.getByRole("button", { name: "Community member" }));
    await user.click(screen.getByRole("checkbox", { name: /Send messages and attachments/u }));
    vi.spyOn(services.roles, "updateRole").mockRejectedValueOnce(
      new ApiClientError("Permission escalation denied", 403, "permission_escalation_denied"),
    );
    await user.click(screen.getByRole("button", { name: "Save permissions" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The server rejected permissions you do not hold.",
    );
    const canonical = (await services.roles.listRoles(server.id)).find(
      (role) => role.name === "Community member",
    );
    expect(canonical?.permissions).toBe(0);
    expect(screen.getByRole("checkbox", { name: /Send messages and attachments/u })).toBeChecked();
  });
});
