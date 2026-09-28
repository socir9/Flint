import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { MessageComposer } from "../../src/renderer/features/messages/MessageComposer";
import { messageDraftStore } from "../../src/renderer/features/messages/draft-store";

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

function composer(scopeId: string, accountId: string | null = "account-a", canSend = true) {
  const workspace = mocks.workspace.current;
  const previousState = workspace.state as Record<string, unknown>;
  mocks.workspace.current = {
    ...workspace,
    state: {
      ...previousState,
      session: accountId ? { user: { id: accountId } } : null,
    },
  };
  return (
    <MessageComposer
      key={`${accountId}:${scopeId}`}
      scopeId={scopeId}
      label={scopeId}
      canSend={canSend}
      canAttach={false}
    />
  );
}

describe("message composer drafts", () => {
  beforeEach(() => {
    mocks.sendMessage.mockReset();
    mocks.sendTyping.mockReset();
    mocks.workspace.current = {
      state: { uploads: [], replyTo: null, typingUsers: {}, slowmodeWaits: {} },
      sendMessage: mocks.sendMessage,
      setReply: vi.fn(),
    };
    for (const accountId of ["account-a", "account-b"])
      for (const scopeId of ["channel-a", "channel-b", "channel-send", "channel-account"])
        messageDraftStore.clear(accountId, scopeId);
  });

  afterEach(() => vi.restoreAllMocks());

  it("restores drafts across scope switches without crossing accounts", async () => {
    const user = userEvent.setup();
    const view = render(composer("channel-a"));
    await user.type(screen.getByRole("textbox", { name: "Message channel-a" }), "alpha draft");

    view.rerender(composer("channel-b"));
    expect(screen.getByRole("textbox", { name: "Message channel-b" })).toHaveValue("");
    await user.type(screen.getByRole("textbox", { name: "Message channel-b" }), "beta draft");

    view.rerender(composer("channel-a"));
    expect(screen.getByRole("textbox", { name: "Message channel-a" })).toHaveValue("alpha draft");
    view.rerender(composer("channel-a", "account-b"));
    expect(screen.getByRole("textbox", { name: "Message channel-a" })).toHaveValue("");
  });

  it("clears only after successful send or explicit removal and retains failed sends", async () => {
    const user = userEvent.setup();
    const view = render(composer("channel-send"));
    const textbox = screen.getByRole("textbox", { name: "Message channel-send" });
    await user.type(textbox, "Keep on failure");
    mocks.sendMessage.mockResolvedValueOnce("failed");
    await user.click(screen.getByRole("button", { name: "Send message" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("draft and reply are preserved");
    expect(textbox).toHaveValue("Keep on failure");

    mocks.sendMessage.mockResolvedValueOnce("sent");
    await user.click(screen.getByRole("button", { name: "Send message" }));
    expect(textbox).toHaveValue("");
    view.rerender(composer("channel-send"));
    expect(screen.getByRole("textbox", { name: "Message channel-send" })).toHaveValue("");

    await user.type(screen.getByRole("textbox", { name: "Message channel-send" }), "Remove me");
    await user.click(screen.getByRole("button", { name: "Clear draft" }));
    expect(screen.getByRole("textbox", { name: "Message channel-send" })).toHaveValue("");
  });

  it("preserves drafts across logout and account changes without exposing them", async () => {
    const user = userEvent.setup();
    const view = render(composer("channel-account"));
    await user.type(
      screen.getByRole("textbox", { name: "Message channel-account" }),
      "account A draft",
    );

    view.rerender(composer("channel-account", null, false));
    expect(screen.getByRole("note")).toBeInTheDocument();
    view.rerender(composer("channel-account", "account-b"));
    expect(screen.getByRole("textbox", { name: "Message channel-account" })).toHaveValue("");
    view.rerender(composer("channel-account", "account-a"));
    expect(screen.getByRole("textbox", { name: "Message channel-account" })).toHaveValue(
      "account A draft",
    );
  });

  it("does not send or log draft text before Send and excludes it from realtime typing", async () => {
    const user = userEvent.setup();
    const sentinel = "ORBIT_PRIVATE_DRAFT_DO_NOT_SEND_91F";
    const log = vi.spyOn(console, "log").mockImplementation(() => undefined);
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const error = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const fetchRequest = vi.spyOn(globalThis, "fetch");
    render(composer("channel-private"));
    await user.type(screen.getByRole("textbox", { name: "Message channel-private" }), sentinel);

    expect(mocks.sendMessage).not.toHaveBeenCalled();
    expect(JSON.stringify(mocks.sendTyping.mock.calls)).not.toContain(sentinel);
    expect(JSON.stringify([log.mock.calls, warn.mock.calls, error.mock.calls])).not.toContain(
      sentinel,
    );
    expect(fetchRequest).not.toHaveBeenCalled();
  });

  it("retains drafts after a send timeout and while the composer is disabled", async () => {
    const user = userEvent.setup();
    const view = render(composer("channel-timeout"));
    const textbox = screen.getByRole("textbox", { name: "Message channel-timeout" });
    await user.type(textbox, "Keep after timeout");
    mocks.sendMessage.mockRejectedValueOnce(new Error("request timed out"));
    await user.click(screen.getByRole("button", { name: "Send message" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("draft and reply are preserved");
    expect(textbox).toHaveValue("Keep after timeout");

    view.rerender(composer("channel-timeout", "account-a", false));
    expect(screen.getByRole("note")).toBeInTheDocument();
    view.rerender(composer("channel-timeout"));
    expect(screen.getByRole("textbox", { name: "Message channel-timeout" })).toHaveValue(
      "Keep after timeout",
    );
  });
});
