import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { OverlayProvider } from "../../src/renderer/components/Overlay";
import { ServerBanListDialog } from "../../src/renderer/features/servers/ServerBanListDialog";
import type { ServerBanPage } from "../../src/renderer/services/ports";

const services = vi.hoisted(() => ({
  listBans: vi.fn(),
  unbanMember: vi.fn(),
}));

vi.mock("../../src/renderer/services/context", () => ({
  useServices: () => ({ servers: services }),
}));

const bob = {
  id: "ban-bob",
  server_id: "server-1",
  user: { id: "bob-id", username: "bob", display_name: "Bob" },
  moderator: { id: "mod-id", username: "ada", display_name: "Ada" },
  reason: "Repeated spam",
  created_at: "2026-07-13T10:00:00Z",
};
const alice = {
  ...bob,
  id: "ban-alice",
  user: { id: "alice-id", username: "alice", display_name: "Alice" },
  reason: null,
};

function page(items: ServerBanPage["items"], nextCursor: string | null = null): ServerBanPage {
  return { items, next_cursor: nextCursor };
}

describe("server ban list", () => {
  beforeEach(() => {
    services.listBans.mockReset();
    services.unbanMember.mockReset();
  });

  it("paginates, searches, and confirms an unban with a private optional reason", async () => {
    const user = userEvent.setup();
    let released = false;
    services.listBans.mockImplementation(
      async (_serverId: string, search: string, cursor?: string) => {
        if (released) return page([]);
        if (search) return page([bob]);
        return cursor ? page([alice]) : page([bob], "next-page");
      },
    );
    services.unbanMember.mockImplementation(async () => {
      released = true;
    });
    render(
      <OverlayProvider>
        <ServerBanListDialog serverId="server-1" onClose={() => undefined} />
      </OverlayProvider>,
    );

    expect(await screen.findByText("Bob")).toBeVisible();
    expect(screen.getByText("Repeated spam")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Load more bans" }));
    expect(await screen.findByText("Alice")).toBeVisible();
    expect(services.listBans).toHaveBeenCalledWith("server-1", "", "next-page");

    await user.type(screen.getByRole("searchbox", { name: "Search bans" }), "bob");
    await user.click(screen.getByRole("button", { name: "Search" }));
    await waitFor(() => expect(screen.queryByText("Alice")).not.toBeInTheDocument());
    expect(services.listBans).toHaveBeenCalledWith("server-1", "bob");

    await user.click(screen.getByRole("button", { name: "Unban Bob" }));
    const confirmation = screen.getByRole("dialog", { name: "Unban Bob" });
    await user.type(within(confirmation).getByLabelText(/Reason/u), "Appeal accepted");
    await user.click(within(confirmation).getByRole("button", { name: "Unban member" }));
    await waitFor(() =>
      expect(services.unbanMember).toHaveBeenCalledWith("server-1", "bob-id", "Appeal accepted"),
    );
    expect(await screen.findByText("No active bans found.")).toBeVisible();
  });

  it("shows loading failures and allows an explicit retry", async () => {
    const user = userEvent.setup();
    services.listBans.mockRejectedValueOnce(new Error("Service unavailable"));
    services.listBans.mockResolvedValue(page([bob]));
    render(
      <OverlayProvider>
        <ServerBanListDialog serverId="server-1" onClose={() => undefined} />
      </OverlayProvider>,
    );
    expect(await screen.findByRole("alert")).toHaveTextContent("Service unavailable");
    await user.click(screen.getByRole("button", { name: "Retry bans" }));
    expect(await screen.findByText("Bob")).toBeVisible();
  });

  it("ignores an older page after the search changes", async () => {
    const user = userEvent.setup();
    let resolveOldPage!: (value: ServerBanPage) => void;
    const oldPage = new Promise<ServerBanPage>((resolve) => {
      resolveOldPage = resolve;
    });
    services.listBans.mockImplementation(
      async (_serverId: string, search: string, cursor?: string) => {
        if (search) return page([alice]);
        return cursor ? oldPage : page([bob], "old-cursor");
      },
    );
    render(
      <OverlayProvider>
        <ServerBanListDialog serverId="server-1" onClose={() => undefined} />
      </OverlayProvider>,
    );
    await screen.findByText("Bob");
    await user.click(screen.getByRole("button", { name: "Load more bans" }));
    await user.type(screen.getByRole("searchbox", { name: "Search bans" }), "alice");
    await user.click(screen.getByRole("button", { name: "Search" }));
    await screen.findByText("Alice");
    await act(async () => resolveOldPage(page([bob], "stale-cursor")));
    expect(screen.queryByText("Bob")).toBeNull();
    expect(screen.queryByRole("button", { name: "Load more bans" })).toBeNull();
  });
});
