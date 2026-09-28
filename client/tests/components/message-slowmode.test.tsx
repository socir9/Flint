import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { MessageComposer } from "../../src/renderer/features/messages/MessageComposer";

const mocks = vi.hoisted(() => {
  const workspace: { current: Record<string, unknown> } = { current: {} };
  return { workspace, sendMessage: vi.fn(), sendTyping: vi.fn() };
});
vi.mock("../../src/renderer/state/workspace", () => ({
  useWorkspace: () => mocks.workspace.current,
}));
vi.mock("../../src/renderer/services/context", () => ({
  useServices: () => ({ realtime: { sendTyping: mocks.sendTyping } }),
}));

describe("slowmode message composer", () => {
  beforeEach(() => {
    mocks.sendMessage.mockReset();
    mocks.sendTyping.mockReset();
    mocks.workspace.current = {
      state: {
        uploads: [],
        replyTo: null,
        typingUsers: {},
        slowmodeWaits: {},
      },
      sendMessage: mocks.sendMessage,
      setReply: vi.fn(),
    };
  });

  it("preserves a rate-limited draft and counts down without a generic failure", async () => {
    const user = userEvent.setup();
    mocks.sendMessage.mockResolvedValue("slowmode");
    const view = render(
      <MessageComposer
        scopeId="channel-1"
        label="#general"
        canSend
        canAttach={false}
        slowmodeSeconds={30}
      />,
    );
    const draft = screen.getByRole("textbox", { name: "Message #general" });
    await user.type(draft, "Keep this draft");
    await user.click(screen.getByRole("button", { name: "Send message" }));
    expect(mocks.sendMessage).toHaveBeenCalledWith("channel-1", "Keep this draft", []);
    expect(draft).toHaveValue("Keep this draft");
    expect(screen.queryByText(/Message could not be sent/u)).toBeNull();

    mocks.workspace.current = {
      ...mocks.workspace.current,
      state: {
        ...(mocks.workspace.current.state as object),
        slowmodeWaits: {
          "channel-1": { deadline: performance.now() + 30_000, intervalSeconds: 30 },
        },
      },
    };
    view.rerender(
      <MessageComposer
        scopeId="channel-1"
        label="#general"
        canSend
        canAttach={false}
        slowmodeSeconds={30}
      />,
    );
    expect(await screen.findByRole("status", { name: /Slowmode/u })).toHaveTextContent(
      /30 seconds/u,
    );
    expect(screen.getByRole("button", { name: "Send message" })).toBeDisabled();

    view.rerender(
      <MessageComposer
        scopeId="channel-1"
        label="#general"
        canSend
        canAttach={false}
        slowmodeSeconds={0}
      />,
    );
    expect(screen.queryByRole("status", { name: /Slowmode/u })).toBeNull();
    expect(screen.getByRole("button", { name: "Send message" })).toBeEnabled();
  });
});
