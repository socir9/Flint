import { render, screen, waitFor, fireEvent } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { OverlayProvider } from "../../src/renderer/components/Overlay";
import { ReactionPill } from "../../src/renderer/features/messages/ReactionPill";

const { list, toggle } = vi.hoisted(() => ({ list: vi.fn(), toggle: vi.fn() }));
vi.mock("../../src/renderer/state/workspace", () => ({
  useWorkspace: () => ({ toggleReaction: toggle }),
}));
vi.mock("../../src/renderer/services/context", () => ({
  useServices: () => services,
}));
const services = { messages: { listReactionUsers: list } };
const profile = {
  id: "a",
  username: "alice",
  displayName: "Alice",
  initials: "AL",
  bio: "",
  status: "offline" as const,
};
function view(own = false, count = 2) {
  return (
    <OverlayProvider>
      <ReactionPill
        messageId="m"
        reaction={{
          emoji: "👍",
          count,
          reactedByMe: own,
        }}
      />
    </OverlayProvider>
  );
}
describe("reaction inspection", () => {
  beforeEach(() => {
    toggle.mockReset().mockResolvedValue(undefined);
    list.mockReset().mockResolvedValue({
      items: [
        { userId: "a", user: profile },
        { userId: "gone", user: null },
      ],
    });
  });
  it("renders counts and own state, supports keyboard toggle and safe profile fallbacks", async () => {
    const user = userEvent.setup();
    const rendered = render(view(true));
    const pill = screen.getByRole("button", { name: "👍, 2 reactions" });
    expect(pill).toHaveAttribute("aria-pressed", "true");
    pill.focus();
    await user.keyboard("{Enter}");
    expect(toggle).toHaveBeenCalledWith("m", "👍");
    rendered.rerender(view(false, 1));
    expect(screen.getByRole("button", { name: "👍, 1 reaction" })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    const inspect = screen.getByRole("button", { name: "Who reacted with 👍" });
    inspect.focus();
    await user.keyboard("{Enter}");
    expect(await screen.findByText("Alice")).toBeVisible();
    expect(screen.getByText("Unavailable user")).toBeVisible();
    expect(screen.getByRole("dialog")).toBeVisible();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(inspect).toHaveFocus());
    await user.click(inspect);
    fireEvent.pointerDown(document.body);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
  it("keeps large lists paginated and replaces each page", async () => {
    const user = userEvent.setup();
    list
      .mockResolvedValueOnce({
        items: Array.from({ length: 25 }, (_, i) => ({
          userId: String(i),
          user: { ...profile, id: String(i), displayName: `Person ${i}` },
        })),
        nextCursor: "next",
      })
      .mockResolvedValueOnce({
        items: [{ userId: "26", user: { ...profile, displayName: "Last person" } }],
      });
    render(view(false, 1000));
    await user.click(screen.getByRole("button", { name: "Who reacted with 👍" }));
    await screen.findByText("Person 24");
    expect(screen.getAllByRole("listitem")).toHaveLength(25);
    await user.click(screen.getByRole("button", { name: "Next page" }));
    expect(await screen.findByText("Last person")).toBeVisible();
    expect(screen.getAllByRole("listitem")).toHaveLength(1);
    expect(list).toHaveBeenLastCalledWith("m", "👍", "next");
  });
  it("handles an unavailable message without crashing", async () => {
    list.mockRejectedValue(new Error("unavailable"));
    const user = userEvent.setup();
    render(view());
    await user.click(screen.getByRole("button", { name: "Who reacted with 👍" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("unavailable");
  });
});
