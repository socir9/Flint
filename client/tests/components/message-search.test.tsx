import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { App } from "../../src/renderer/App";
import { ApiClientError } from "../../src/renderer/services/api/ApiClient";
import { createMockServices } from "../../src/renderer/services/context";

async function openSearch(services = createMockServices()) {
  window.location.hash = "#/auth";
  const user = userEvent.setup();
  const view = render(<App services={services} />);
  await user.type(await screen.findByLabelText("Email or username"), "ada");
  await user.type(screen.getByLabelText("Password"), "orbit-demo");
  await user.click(
    screen
      .getAllByRole("button", { name: /^Sign in$/u })
      .find((button) => button.classList.contains("auth-submit"))!,
  );
  await screen.findByRole("heading", { name: /All friends/u });
  await user.click(screen.getByRole("link", { name: /Niko Vale/u }));
  await user.click(await screen.findByRole("button", { name: "Search messages" }));
  const panel = await screen.findByRole("region", { name: "Message search" });
  return { user, services, panel, ...view };
}

describe("message search", () => {
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(700);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(800);
  });
  afterEach(() => vi.restoreAllMocks());

  it("searches the current conversation, then all accessible scopes, with keyboard entry", async () => {
    const { user, services, panel } = await openSearch();
    const search = vi.spyOn(services.messages, "searchMessages");
    const text = within(panel).getByRole("searchbox", { name: "Search text" });
    expect(text).toHaveFocus();
    await user.selectOptions(within(panel).getByLabelText("In"), "all");
    expect(within(panel).getByRole("button", { name: "Search" })).toBeDisabled();
    await user.selectOptions(within(panel).getByLabelText("In"), "conversation:dm-niko");
    await user.type(text, "room{Enter}");
    const results = await within(panel).findByRole("list", { name: "Search results" });
    const [only] = within(results).getAllByRole("button");
    expect(within(results).getAllByRole("button")).toHaveLength(1);
    expect(only).toHaveTextContent("Niko Vale");
    expect(only).toHaveTextContent("Morning, Ada. I tried the quieter room tone.");
    expect(only!.querySelector("time")).toHaveAttribute("dateTime", "2026-07-13T08:02:00.000Z");
    expect(search).toHaveBeenLastCalledWith({
      query: "room",
      scope: { kind: "conversation", id: "dm-niko" },
    });

    await user.selectOptions(within(panel).getByLabelText("In"), "all");
    await user.click(within(panel).getByRole("button", { name: "Search" }));
    await waitFor(() =>
      expect(
        within(panel)
          .getAllByRole("listitem")
          .map((item) => item.textContent),
      ).toEqual([
        expect.stringContaining("Drift Lab · #landing-pad"),
        expect.stringContaining("quieter room tone"),
      ]),
    );
    expect(within(panel).getByRole("status")).toHaveTextContent("2 matching messages");
  });

  it("combines an unambiguous author, scope and inclusive local date range", async () => {
    const { user, services, panel } = await openSearch();
    const search = vi.spyOn(services.messages, "searchMessages");
    await user.selectOptions(within(panel).getByLabelText("In"), "channel:channel-lobby");
    const from = within(panel).getByRole("combobox", { name: "From" });
    await user.type(from, "@nik");
    const option = within(panel).getByRole("option", { name: /Niko Vale @niko/u });
    expect(option).toHaveAttribute("aria-selected", "true");
    await user.keyboard("{Enter}");
    expect(within(panel).getByText("Niko Vale", { selector: ".filter-chip" })).toBeVisible();
    await user.type(within(panel).getByRole("searchbox", { name: "Search text" }), "space");
    await user.click(within(panel).getByRole("button", { name: "Search" }));
    const results = await within(panel).findByRole("list", { name: "Search results" });
    const excerpts = within(results)
      .getAllByRole("button")
      .map((item) => item.textContent);
    expect(excerpts.length).toBeGreaterThan(0);
    expect(excerpts.every((item) => item?.includes("Niko Vale") && item.includes("space"))).toBe(
      true,
    );
    expect(search).toHaveBeenLastCalledWith({
      query: "space",
      authorId: "user-niko",
      scope: { kind: "channel", id: "channel-lobby" },
    });

    expect(
      within(panel).getByText(/Date range, inclusive · .+ \(UTC[+−]\d{2}:\d{2}\)/u),
    ).toBeVisible();
    await user.type(within(panel).getByLabelText("On or after"), "2026-07-14");
    await user.click(within(panel).getByRole("button", { name: "Search" }));
    expect(await within(panel).findByText("No matching messages.")).toBeVisible();
    expect(search).toHaveBeenLastCalledWith(
      expect.objectContaining({ after: new Date(2026, 6, 14).toISOString() }),
    );
    await user.type(within(panel).getByLabelText("On or before"), "2026-07-13");
    expect(within(panel).getByRole("alert")).toHaveTextContent(
      "The start date must be on or before the end date.",
    );
    expect(within(panel).getByRole("button", { name: "Search" })).toBeDisabled();

    await user.click(within(panel).getByRole("button", { name: "Remove author filter Niko Vale" }));
    expect(within(panel).getByRole("combobox", { name: "From" })).toHaveValue("");
  });

  it("allows attachment-only searches without text or another filter", async () => {
    const { user, services, panel } = await openSearch();
    const search = vi.spyOn(services.messages, "searchMessages");
    await user.selectOptions(within(panel).getByLabelText("In"), "all");
    const submit = within(panel).getByRole("button", { name: "Search" });
    expect(submit).toBeDisabled();
    await user.click(
      within(panel).getByRole("checkbox", { name: "Only messages with attachments" }),
    );
    expect(submit).toBeEnabled();
    await user.click(submit);
    await waitFor(() => expect(search).toHaveBeenCalledWith({ hasAttachments: true }));
  });

  it("reports failures and navigates to a result, highlighting the message", async () => {
    const { user, services, panel } = await openSearch();
    services.scenario?.failNext("messages.search");
    await user.selectOptions(within(panel).getByLabelText("In"), "all");
    await user.type(
      within(panel).getByRole("searchbox", { name: "Search text" }),
      "Field note 3:{Enter}",
    );
    expect(await within(panel).findByRole("alert")).toHaveTextContent(/Search failed/u);
    await user.click(within(panel).getByRole("button", { name: "Search" }));
    const result = await within(panel).findByRole("button", { name: /Field note 3:/u });
    await user.click(result);
    await waitFor(() =>
      expect(window.location.hash).toMatch(
        /^#\/app\/server\/server-drift\/channel-lobby\?message=msg-lobby-003&at=/u,
      ),
    );
    expect(screen.queryByRole("region", { name: "Message search" })).not.toBeInTheDocument();
    const target = await waitFor(() => {
      const article = document.querySelector<HTMLElement>('[data-message-id="msg-lobby-003"]');
      expect(article).toHaveClass("message--highlighted");
      return article!;
    });
    await waitFor(() => expect(target).toHaveFocus());
  });

  it("pages large result sets", async () => {
    const { user, panel } = await openSearch();
    await user.selectOptions(within(panel).getByLabelText("In"), "channel:channel-lobby");
    await user.type(
      within(panel).getByRole("searchbox", { name: "Search text" }),
      "Field note{Enter}",
    );
    await waitFor(() =>
      expect(within(panel).getByRole("status")).toHaveTextContent("25+ matching messages"),
    );
    await user.click(within(panel).getByRole("button", { name: "Load more results" }));
    await waitFor(() => expect(within(panel).getAllByRole("listitem")).toHaveLength(50));
  });

  it("closes with Escape", async () => {
    const { user } = await openSearch();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("region", { name: "Message search" })).not.toBeInTheDocument();
  });

  it("loads older history beyond twenty pages and reports unavailable messages", async () => {
    const { services, user } = await openSearch();
    await user.keyboard("{Escape}");
    const original = services.messages.listMessages.bind(services.messages);
    const firstMessage = (await original("dm-niko")).items[0]!;
    let loadedPages = 0;
    const older = vi
      .spyOn(services.messages, "listMessages")
      .mockImplementation(async (scopeId, cursor) => {
        if (cursor !== "older") return original(scopeId, cursor);
        loadedPages += 1;
        const archivedMessage = {
          ...firstMessage,
          id: `msg-n-${loadedPages === 21 ? 0 : loadedPages}`,
          content: "An older archived note",
          createdAt: new Date(Date.UTC(2026, 0, 1) - loadedPages * 60_000).toISOString(),
        };
        return { items: [archivedMessage], nextCursor: "older" };
      });
    window.location.hash = "#/app/dm/dm-niko?message=msg-n-0&at=1";
    await waitFor(
      () =>
        expect(document.querySelector('[data-message-id="msg-n-0"]')).toHaveClass(
          "message--highlighted",
        ),
      { timeout: 5_000 },
    );
    expect(loadedPages).toBe(21);
    expect(older).toHaveBeenCalledWith("dm-niko", "older");
    older.mockImplementation(async (scopeId, cursor) =>
      cursor === "older" ? { items: [] } : original(scopeId, cursor),
    );
    window.location.hash = "#/app/dm/dm-niko?message=msg-absent&at=2";
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The selected message is no longer available.",
    );
  });

  it("keeps history failures retryable but treats non-disclosing 403/404 as unavailable", async () => {
    const { services, user } = await openSearch();
    await user.keyboard("{Escape}");
    const original = services.messages.listMessages.bind(services.messages);
    let unavailable = false;
    const older = vi
      .spyOn(services.messages, "listMessages")
      .mockImplementation(async (scopeId, cursor) => {
        if (cursor === "older") {
          if (!unavailable)
            throw new ApiClientError("Temporary service failure", 503, "service_unavailable");
          throw new ApiClientError("Not found", 404, "not_found");
        }
        return original(scopeId, cursor);
      });
    window.location.hash = "#/app/dm/dm-niko?message=missing-target&at=retry-1";

    const retryError = await screen.findByRole("alert");
    expect(retryError).toHaveTextContent("could not be loaded");
    expect(retryError).not.toHaveTextContent("no longer available");
    expect(screen.getByRole("button", { name: "Retry" })).toBeVisible();

    unavailable = true;
    await user.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The selected message is no longer available.",
    );
    expect(older).toHaveBeenCalledTimes(2);
  });

  it("does not focus a stale target after its history request finishes in another scope", async () => {
    const { services, user } = await openSearch();
    await user.keyboard("{Escape}");
    const original = services.messages.listMessages.bind(services.messages);
    let resolveOlder!: (page: Awaited<ReturnType<typeof services.messages.listMessages>>) => void;
    const pendingPage = new Promise<Awaited<ReturnType<typeof services.messages.listMessages>>>(
      (resolve) => {
        resolveOlder = resolve;
      },
    );
    const older = vi
      .spyOn(services.messages, "listMessages")
      .mockImplementation((scopeId, cursor) => {
        if (scopeId === "dm-niko" && cursor === "older") return pendingPage;
        return original(scopeId, cursor);
      });
    window.location.hash = "#/app/dm/dm-niko?message=late-target&at=scope-a";
    await waitFor(() => expect(older).toHaveBeenCalledWith("dm-niko", "older"));

    window.location.hash = "#/app/server/server-drift/channel-lobby";
    await screen.findByRole("region", { name: "Message history" });
    const first = (await original("dm-niko")).items[0]!;
    await act(async () => {
      resolveOlder({ items: [{ ...first, id: "late-target" }] });
    });

    expect(window.location.hash).toContain("/app/server/server-drift/channel-lobby");
    expect(document.querySelector('[data-message-id="late-target"]')).toBeNull();
    expect(document.activeElement).not.toHaveAttribute("data-message-id", "late-target");
  });
});
