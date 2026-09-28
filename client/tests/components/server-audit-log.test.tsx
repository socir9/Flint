import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { OverlayProvider } from "../../src/renderer/components/Overlay";
import { ServerAuditLogDialog } from "../../src/renderer/features/servers/ServerAuditLogDialog";
import type { ServerAuditPage } from "../../src/renderer/services/ports";

const services = vi.hoisted(() => ({ listAuditLogs: vi.fn() }));
vi.mock("../../src/renderer/services/context", () => ({
  useServices: () => ({ servers: services }),
}));

const kick = {
  id: "audit-kick",
  server_id: "server-1",
  actor_id: "moderator-id",
  actor_username: "ada",
  action: "member.kicked",
  target_type: "server_member",
  target_id: "member-id",
  occurred_at: "2026-07-13T10:00:00Z",
  metadata_safe: { reason: "Repeated spam", fields: ["state"], secret: "never render this" },
};
const channelChange = {
  ...kick,
  id: "audit-channel",
  action: "channel.updated",
  target_type: "channel",
  target_id: "channel-id",
  metadata_safe: { slowmode_seconds: 30, previous_slowmode_seconds: 0 },
};
function page(items: ServerAuditPage["items"], nextCursor: string | null = null): ServerAuditPage {
  return { items, next_cursor: nextCursor };
}

describe("server audit log", () => {
  beforeEach(() => services.listAuditLogs.mockReset());

  it("loads safe details, paginates and filters action and actor", async () => {
    const user = userEvent.setup();
    services.listAuditLogs.mockImplementation(
      async (
        _serverId: string,
        filters: { action?: string; actorId?: string } = {},
        cursor?: string,
      ) => {
        if (filters.action === "channel.updated") return page([channelChange]);
        return cursor ? page([channelChange]) : page([kick], "next-audit");
      },
    );
    render(
      <OverlayProvider>
        <ServerAuditLogDialog
          serverId="server-1"
          members={[
            {
              id: "moderator-id",
              username: "ada",
              displayName: "Ada",
              initials: "AD",
              bio: "",
              status: "online",
            },
          ]}
          onClose={() => undefined}
        />
      </OverlayProvider>,
    );
    expect(await screen.findByText("Repeated spam")).toBeVisible();
    expect(screen.queryByText("never render this")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Load more activity" }));
    expect(await screen.findByText(/30 seconds/u)).toBeVisible();
    expect(services.listAuditLogs).toHaveBeenCalledWith("server-1", {}, "next-audit");

    await user.selectOptions(screen.getByLabelText("Action"), "channel.updated");
    await user.selectOptions(screen.getByLabelText("Actor"), "moderator-id");
    await waitFor(() =>
      expect(services.listAuditLogs).toHaveBeenCalledWith("server-1", {
        action: "channel.updated",
        actorId: "moderator-id",
      }),
    );
    expect(screen.queryByText("Repeated spam")).toBeNull();
    expect(await screen.findByText(/30 seconds/u)).toBeVisible();
  });

  it("keeps a retryable error visible when permission or loading fails", async () => {
    const user = userEvent.setup();
    services.listAuditLogs.mockRejectedValueOnce(new Error("Audit log access denied"));
    services.listAuditLogs.mockResolvedValue(page([]));
    render(
      <OverlayProvider>
        <ServerAuditLogDialog serverId="server-1" members={[]} onClose={() => undefined} />
      </OverlayProvider>,
    );
    expect(await screen.findByRole("alert")).toHaveTextContent("Audit log access denied");
    await user.click(screen.getByRole("button", { name: "Retry activity" }));
    expect(await screen.findByText("No activity found.")).toBeVisible();
  });

  it("ignores an older page when an action filter changes", async () => {
    const user = userEvent.setup();
    let resolveOldPage!: (value: ServerAuditPage) => void;
    const oldPage = new Promise<ServerAuditPage>((resolve) => {
      resolveOldPage = resolve;
    });
    services.listAuditLogs.mockImplementation(
      async (_serverId: string, filters: { action?: string } = {}, cursor?: string) => {
        if (filters.action) return page([channelChange]);
        return cursor ? oldPage : page([kick], "old-cursor");
      },
    );
    render(
      <OverlayProvider>
        <ServerAuditLogDialog serverId="server-1" members={[]} onClose={() => undefined} />
      </OverlayProvider>,
    );
    await screen.findByText("Repeated spam");
    await user.click(screen.getByRole("button", { name: "Load more activity" }));
    await user.selectOptions(screen.getByLabelText("Action"), "channel.updated");
    await screen.findByText(/30 seconds/u);
    await act(async () => resolveOldPage(page([kick], "stale-cursor")));
    expect(screen.queryByText("Repeated spam")).toBeNull();
    expect(screen.queryByRole("button", { name: "Load more activity" })).toBeNull();
  });
});
