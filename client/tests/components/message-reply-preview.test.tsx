import { render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ChatMessage } from "../../src/renderer/domain/models";
import { OverlayProvider } from "../../src/renderer/components/Overlay";
import { MessageTimeline } from "../../src/renderer/features/messages/MessageTimeline";

vi.mock("../../src/renderer/state/workspace", () => ({
  useWorkspace: () => ({
    deleteMessage: vi.fn(),
    editMessage: vi.fn(),
    loadEarlier: vi.fn(),
    retryMessage: vi.fn(),
    setReply: vi.fn(),
    toggleReaction: vi.fn(),
    state: { session: { user: { id: "me" } }, snapshot: { servers: [] } },
  }),
}));
vi.mock("../../src/renderer/services/context", () => ({ useServices: () => ({}) }));

const author = {
  id: "ada",
  username: "ada",
  displayName: "Ada",
  initials: "AD",
  bio: "",
  status: "online" as const,
};
function message(id: string, content: string, replyTo?: ChatMessage["replyTo"]): ChatMessage {
  return {
    id,
    scopeId: "channel",
    author,
    content,
    createdAt: "2026-09-26T10:00:00.000Z",
    ...(replyTo ? { replyTo } : {}),
    reactions: [],
    attachments: [],
    delivery: "confirmed",
  };
}

describe("reply preview", () => {
  afterEach(() => vi.restoreAllMocks());

  it("renders author and a plain-text excerpt, and disables unavailable originals", () => {
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(700);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(800);
    const { container } = render(
      <OverlayProvider>
        <MessageTimeline
          scopeId="channel"
          messages={[
            message("original", "Original text"),
            message("reply", "A reply", {
              id: "original",
              authorName: "Grace",
              excerpt: "<img src=x onerror=alert(1)> safe excerpt",
            }),
            message("orphan", "Reply to deleted", {
              id: "deleted",
              authorName: "Unavailable",
              excerpt: "Original message unavailable",
              unavailable: true,
            }),
          ]}
        />
      </OverlayProvider>,
    );
    const [available, unavailable] =
      container.querySelectorAll<HTMLButtonElement>(".reply-reference");
    expect(within(available!).getByText("Grace")).toBeVisible();
    expect(available).toHaveTextContent("<img src=x onerror=alert(1)> safe excerpt");
    expect(available!.querySelector("img")).toBeNull();
    expect(available).toBeEnabled();
    expect(unavailable).toHaveTextContent("Original message unavailable");
    expect(unavailable).toBeDisabled();
    expect(screen.getByText("Reply to deleted")).toBeVisible();
  });
});
