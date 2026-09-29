import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ChatMessage, CommunityServer, UserProfile } from "../../src/renderer/domain/models";
import { OverlayProvider } from "../../src/renderer/components/Overlay";
import { MessageTimeline } from "../../src/renderer/features/messages/MessageTimeline";
import { MemberPanel } from "../../src/renderer/features/servers/MemberPanel";
import { useUiStore } from "../../src/renderer/state/ui";

const workspace = vi.hoisted(() => {
  const holder: { value: Record<string, unknown> } = { value: {} };
  return holder;
});
const serversService = vi.hoisted(() => ({
  kickMember: vi.fn(),
  banMember: vi.fn(),
  timeoutMember: vi.fn(),
  removeMemberTimeout: vi.fn(),
}));

vi.mock("../../src/renderer/state/workspace", () => ({ useWorkspace: () => workspace.value }));
vi.mock("../../src/renderer/services/context", () => ({
  useServices: () => ({ servers: serversService }),
}));

function person(id: string, displayName: string): UserProfile {
  return {
    id,
    username: id,
    displayName,
    initials: displayName.slice(0, 2),
    bio: "",
    status: "online",
  };
}
const me = person("me", "Moderator Me");
const bob = person("bob", "Bob");
const owner = person("owner", "Owner Olga");

function community(overrides: Partial<CommunityServer> = {}): CommunityServer {
  return {
    id: "server",
    name: "Moderated",
    initials: "MO",
    accent: "mint",
    ownerId: owner.id,
    channels: [
      {
        id: "channel",
        serverId: "server",
        name: "chat",
        kind: "text",
        categoryId: null,
        position: 0,
        unreadCount: 0,
        muted: false,
        permissions: {
          viewChannel: true,
          sendMessages: true,
          attachFiles: true,
          manageMessages: true,
          connectVoice: true,
          shareVideo: true,
          shareScreen: true,
        },
      },
    ],
    members: [me, bob, owner],
    memberships: [
      { memberId: "m-me", userId: me.id },
      { memberId: "m-bob", userId: bob.id },
      { memberId: "m-owner", userId: owner.id },
    ],
    capabilities: {
      create_invites: true,
      manage_channels: false,
      manage_roles: false,
      manage_invites: false,
      manage_messages: true,
      manage_messages_channel_ids: ["channel"],
      kick_members: true,
      ban_members: true,
      moderate_members: true,
      view_audit_log: true,
      timeout_until: null,
      server_time: "2026-09-28T10:00:00.000Z",
    },
    ...overrides,
  };
}

const refreshServers = vi.fn(() => Promise.resolve());
const moderatorDeleteMessage = vi.fn(() => Promise.resolve());

function setWorkspace(server: CommunityServer) {
  workspace.value = {
    deleteMessage: vi.fn(),
    editMessage: vi.fn(),
    loadEarlier: vi.fn(),
    moderatorDeleteMessage,
    openConversation: vi.fn(),
    refreshServers,
    retryMessage: vi.fn(),
    setReply: vi.fn(),
    toggleReaction: vi.fn(),
    state: { session: { user: me }, snapshot: { servers: [server] } },
  };
}

function renderPanel(server: CommunityServer) {
  setWorkspace(server);
  return render(
    <MemoryRouter>
      <OverlayProvider>
        <MemberPanel label="Moderated members" members={server.members} server={server} />
      </OverlayProvider>
    </MemoryRouter>,
  );
}

async function openProfile(user: ReturnType<typeof userEvent.setup>, name: string) {
  await user.click(screen.getByRole("button", { name: new RegExp(name, "u") }));
  return screen.getByRole("dialog", { name: `${name} profile` });
}

describe("member moderation controls", () => {
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(700);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(800);
    Object.values(serversService).forEach((mock) => mock.mockReset());
    refreshServers.mockClear();
    moderatorDeleteMessage.mockClear();
  });
  afterEach(() => vi.restoreAllMocks());

  it("shows actions only for moderatable members and never for self or the owner", async () => {
    const user = userEvent.setup();
    renderPanel(community());
    const card = await openProfile(user, "Bob");
    const group = within(card).getByRole("group", { name: "Moderation" });
    for (const name of ["Time out", "Kick", "Ban"])
      expect(within(group).getByRole("button", { name })).toBeEnabled();
    await user.keyboard("{Escape}");
    for (const name of ["Owner Olga", "Moderator Me"]) {
      const profile = await openProfile(user, name);
      expect(within(profile).queryByRole("group", { name: "Moderation" })).toBeNull();
      await user.keyboard("{Escape}");
    }
  });

  it("hides every action when the server grants no moderation capability", async () => {
    const user = userEvent.setup();
    renderPanel(
      community({
        capabilities: {
          ...community().capabilities!,
          kick_members: false,
          ban_members: false,
          moderate_members: false,
        },
      }),
    );
    const card = await openProfile(user, "Bob");
    expect(within(card).queryByRole("group", { name: "Moderation" })).toBeNull();
  });

  it("confirms a kick with a reason, shows loading, then refreshes and announces", async () => {
    const user = userEvent.setup();
    let resolve!: () => void;
    serversService.kickMember.mockReturnValue(new Promise<void>((done) => (resolve = done)));
    renderPanel(community());
    await user.click(within(await openProfile(user, "Bob")).getByRole("button", { name: "Kick" }));
    const dialog = screen.getByRole("dialog", { name: "Kick Bob" });
    await user.type(within(dialog).getByLabelText(/Reason/u), "  Spam links ");
    await user.click(within(dialog).getByRole("button", { name: "Kick member" }));
    expect(within(dialog).getByRole("button", { name: "Kicking…" })).toBeDisabled();
    expect(within(dialog).getByRole("button", { name: "Cancel" })).toBeDisabled();
    expect(serversService.kickMember).toHaveBeenCalledWith("server", "m-bob", "Spam links");
    resolve();
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Kick Bob" })).toBeNull());
    expect(refreshServers).toHaveBeenCalled();
    expect(useUiStore.getState().announcement).toBe("Bob was kicked from the server.");
  });

  it("keeps the dialog open with the server error when the backend denies the action", async () => {
    const user = userEvent.setup();
    serversService.banMember.mockRejectedValue(new Error("Role hierarchy denies this action"));
    renderPanel(community());
    await user.click(within(await openProfile(user, "Bob")).getByRole("button", { name: "Ban" }));
    const dialog = screen.getByRole("dialog", { name: "Ban Bob" });
    await user.click(within(dialog).getByRole("button", { name: "Ban member" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent(
      "Role hierarchy denies this action",
    );
    expect(serversService.banMember).toHaveBeenCalledWith("server", "m-bob", undefined);
    expect(within(dialog).getByRole("button", { name: "Ban member" })).toBeEnabled();
    expect(refreshServers).not.toHaveBeenCalled();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Ban Bob" })).toBeNull();
  });

  it("applies a selected timeout duration and offers removal for timed-out members", async () => {
    const user = userEvent.setup();
    serversService.timeoutMember.mockResolvedValue(undefined);
    const view = renderPanel(community());
    await user.click(
      within(await openProfile(user, "Bob")).getByRole("button", { name: "Time out" }),
    );
    const dialog = screen.getByRole("dialog", { name: "Time out Bob" });
    await user.selectOptions(within(dialog).getByLabelText("Duration"), "3600");
    await user.click(within(dialog).getByRole("button", { name: "Time out member" }));
    await waitFor(() =>
      expect(serversService.timeoutMember).toHaveBeenCalledWith("server", "m-bob", 3600, undefined),
    );
    view.unmount();

    serversService.removeMemberTimeout.mockResolvedValue(undefined);
    const timedOut = community({
      memberships: [
        { memberId: "m-me", userId: me.id },
        { memberId: "m-bob", userId: bob.id, timeoutUntil: "2099-01-01T00:00:00.000Z" },
        { memberId: "m-owner", userId: owner.id },
      ],
    });
    renderPanel(timedOut);
    expect(screen.getByLabelText(/Timed out until/u)).toBeInTheDocument();
    await user.click(
      within(await openProfile(user, "Bob")).getByRole("button", { name: "Remove timeout" }),
    );
    const removal = screen.getByRole("dialog", { name: "Remove timeout for Bob" });
    await user.type(within(removal).getByLabelText(/Reason/u), "Appeal accepted");
    await user.click(within(removal).getByRole("button", { name: "Remove timeout" }));
    await waitFor(() =>
      expect(serversService.removeMemberTimeout).toHaveBeenCalledWith(
        "server",
        "m-bob",
        "Appeal accepted",
      ),
    );
  });
});

function message(id: string, author: UserProfile, delivery: ChatMessage["delivery"] = "confirmed") {
  return {
    id,
    scopeId: "channel",
    author,
    content: `${author.displayName} says hi`,
    createdAt: "2026-09-28T10:00:00.000Z",
    reactions: [],
    attachments: [],
    delivery,
  } satisfies ChatMessage;
}

describe("moderator message deletion", () => {
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(700);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(800);
    moderatorDeleteMessage.mockClear();
  });
  afterEach(() => vi.restoreAllMocks());

  function renderTimeline(server: CommunityServer, messages: ChatMessage[]) {
    setWorkspace(server);
    render(
      <OverlayProvider>
        <MessageTimeline messages={messages} scopeId="channel" />
      </OverlayProvider>,
    );
  }

  it("offers moderator deletion for other members and confirms with a reason", async () => {
    const user = userEvent.setup();
    renderTimeline(community(), [message("bob-1", bob)]);
    await user.click(screen.getByRole("button", { name: "Actions for message from Bob" }));
    await user.click(screen.getByRole("menuitem", { name: "Delete as moderator" }));
    const dialog = screen.getByRole("dialog", { name: "Delete message from Bob" });
    await user.type(within(dialog).getByLabelText(/Reason/u), "Doxxing");
    await user.click(within(dialog).getByRole("button", { name: "Delete message" }));
    await waitFor(() => expect(moderatorDeleteMessage).toHaveBeenCalledWith("bob-1", "Doxxing"));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("does not offer moderator deletion for own, owner, pending or unauthorized messages", async () => {
    const user = userEvent.setup();
    renderTimeline(community(), [
      message("mine", me),
      message("owner", owner),
      message("pending", bob, "pending"),
    ]);
    for (const name of ["Moderator Me", "Owner Olga", "Bob"]) {
      await user.click(screen.getByRole("button", { name: `Actions for message from ${name}` }));
      expect(screen.queryByRole("menuitem", { name: "Delete as moderator" })).toBeNull();
      await user.keyboard("{Escape}");
    }
  });

  it("hides moderator deletion outside channels granting manage-messages", async () => {
    const user = userEvent.setup();
    renderTimeline(
      community({
        capabilities: {
          ...community().capabilities!,
          manage_messages: true,
          manage_messages_channel_ids: ["another-channel"],
        },
      }),
      [message("bob-1", bob)],
    );
    await user.click(screen.getByRole("button", { name: "Actions for message from Bob" }));
    expect(screen.queryByRole("menuitem", { name: "Delete as moderator" })).toBeNull();
  });
});
