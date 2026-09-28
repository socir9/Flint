import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { App } from "../../src/renderer/App";
import { createMockServices } from "../../src/renderer/services/context";
import type { PinnedMessageResult, PinnedMessagesPage } from "../../src/renderer/services/ports";

describe("pinned messages", () => {
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(700);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(800);
  });
  afterEach(() => vi.restoreAllMocks());

  it("pins from the message menu, lists context and navigates through the reveal target", async () => {
    window.location.hash = "#/auth";
    const services = createMockServices();
    const user = userEvent.setup();
    render(<App services={services} />);
    await user.type(await screen.findByLabelText("Email or username"), "ada");
    await user.type(screen.getByLabelText("Password"), "orbit-demo");
    await user.click(
      screen
        .getAllByRole("button", { name: /^Sign in$/u })
        .find((button) => button.classList.contains("auth-submit"))!,
    );
    await screen.findByRole("heading", { name: /All friends/u });
    await user.click(screen.getByRole("link", { name: /Niko Vale/u }));

    await screen.findByRole("region", { name: "Message history" });
    await waitFor(() => expect(document.querySelector("[data-message-id]")).not.toBeNull());
    const message = document.querySelector<HTMLElement>("[data-message-id]");
    expect(message).not.toBeNull();
    const messageId = message!.dataset.messageId!;
    const messageText = message!.querySelector(".message__body p")?.textContent ?? "";
    await user.click(within(message!).getByRole("button", { name: /Actions for message from/u }));
    await user.click(screen.getByRole("menuitem", { name: "Pin message" }));
    await waitFor(() => expect(message).toHaveAttribute("data-message-id", messageId));

    await user.click(screen.getByRole("button", { name: "Show pinned messages" }));
    const panel = await screen.findByRole("region", { name: "Pinned messages" });
    const pinned = await within(panel).findByRole("button", {
      name: /Open pinned message from Niko Vale/u,
    });
    expect(pinned).toHaveTextContent("Niko Vale");
    expect(pinned).toHaveTextContent(messageText.trim().slice(0, 30));
    expect(pinned.querySelector("time")).toBeInTheDocument();

    await user.click(pinned);
    expect(screen.queryByRole("region", { name: "Pinned messages" })).not.toBeInTheDocument();
    await waitFor(() => {
      const target = document.querySelector<HTMLElement>(`[data-message-id="${messageId}"]`);
      expect(target).toHaveClass("message--highlighted");
    });
  });

  it("refreshes on reconnect and ignores a stale duplicate pagination page", async () => {
    window.location.hash = "#/auth";
    const services = createMockServices();
    const user = userEvent.setup();
    const baseTime = Date.parse("2026-09-28T10:00:00.000Z");
    const items: PinnedMessageResult[] = Array.from({ length: 51 }, (_value, index) => ({
      messageId: `pin-${index}`,
      scope: { kind: "conversation", id: "dm-niko" },
      scopeName: "Niko Vale",
      authorId: null,
      author: null,
      createdAt: new Date(baseTime + index).toISOString(),
      content: `Pinned context ${index}`,
      deletedAt: null,
      pinnedAt: new Date(baseTime + index).toISOString(),
    }));
    let resolveNextPage!: (page: PinnedMessagesPage) => void;
    const nextPage = new Promise<PinnedMessagesPage>((resolve) => {
      resolveNextPage = resolve;
    });
    const listPinned = vi
      .spyOn(services.messages, "listPinnedMessages")
      .mockImplementation(async (_scope, cursor) =>
        cursor ? nextPage : { items: items.slice(0, 50), nextCursor: "next-page" },
      );
    render(<App services={services} />);
    await user.type(await screen.findByLabelText("Email or username"), "ada");
    await user.type(screen.getByLabelText("Password"), "orbit-demo");
    await user.click(
      screen
        .getAllByRole("button", { name: /^Sign in$/u })
        .find((button) => button.classList.contains("auth-submit"))!,
    );
    await screen.findByRole("heading", { name: /All friends/u });
    await user.click(screen.getByRole("link", { name: /Niko Vale/u }));
    await user.click(await screen.findByRole("button", { name: "Show pinned messages" }));
    const panel = await screen.findByRole("region", { name: "Pinned messages" });
    await waitFor(() => expect(within(panel).getAllByRole("listitem")).toHaveLength(50));

    await user.click(within(panel).getByRole("button", { name: "Load more pinned messages" }));
    await waitFor(() => expect(listPinned).toHaveBeenCalledTimes(2));
    await services.scenario?.simulateReconnect();
    await waitFor(() => expect(listPinned).toHaveBeenCalledTimes(3));
    await act(async () => {
      resolveNextPage({ items: [items[0]!, items[50]!] });
    });

    expect(within(panel).getAllByRole("listitem")).toHaveLength(50);
    expect(within(panel).getByText("Pinned context 0")).toBeInTheDocument();
    expect(within(panel).queryByText("Pinned context 50")).not.toBeInTheDocument();
  });
});
