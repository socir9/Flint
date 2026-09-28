import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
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
vi.mock("@tanstack/react-virtual", async () => {
  const { useRef, useState } = await import("react");
  return {
    useVirtualizer: ({ count }: { count: number }) => {
      const [center, setCenter] = useState(Math.max(0, count - 1));
      const centerRef = useRef(center);
      const countRef = useRef(count);
      const virtualizerRef = useRef<{
        options: { count: number };
        getTotalSize: () => number;
        getVirtualItems: () => Array<{ index: number; start: number; end: number; size: number }>;
        measureElement: () => undefined;
        scrollToIndex: (index: number) => void;
      } | null>(null);
      centerRef.current = center;
      countRef.current = count;
      if (!virtualizerRef.current) {
        virtualizerRef.current = {
          options: {
            get count() {
              return countRef.current;
            },
          },
          getTotalSize: () => countRef.current * 76,
          getVirtualItems: () => {
            const currentCenter = centerRef.current;
            const start = Math.max(0, currentCenter - 2);
            const end = Math.min(countRef.current, currentCenter + 3);
            return Array.from({ length: end - start }, (_value, offset) => {
              const index = start + offset;
              return { index, start: index * 76, end: (index + 1) * 76, size: 76 };
            });
          },
          measureElement: () => undefined,
          scrollToIndex: (index: number) => {
            const nextCenter = Math.max(0, Math.min(countRef.current - 1, index));
            centerRef.current = nextCenter;
            setCenter(nextCenter);
          },
        };
      }
      return virtualizerRef.current;
    },
  };
});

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
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it("renders a safe reply reference and requests reveal for available originals", async () => {
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(700);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(800);
    const user = userEvent.setup();
    const onRevealMessage = vi.fn();
    const { container } = render(
      <OverlayProvider>
        <MessageTimeline
          onRevealMessage={onRevealMessage}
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
    await user.click(available!);
    await user.keyboard("{Enter}");
    await user.keyboard(" ");
    expect(onRevealMessage).toHaveBeenCalledTimes(3);
    expect(onRevealMessage).toHaveBeenNthCalledWith(1, "original");
    expect(onRevealMessage).toHaveBeenNthCalledWith(2, "original");
    expect(onRevealMessage).toHaveBeenNthCalledWith(3, "original");
    expect(unavailable).toHaveTextContent("Original message unavailable");
    expect(unavailable).toBeDisabled();
    expect(screen.getByText("Reply to deleted")).toBeVisible();
  });

  it("keeps focus on the newest reveal request when virtualized targets race", async () => {
    vi.useFakeTimers();
    const frames = new Map<number, FrameRequestCallback>();
    let nextFrame = 0;
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => {
      nextFrame += 1;
      frames.set(nextFrame, callback);
      return nextFrame;
    });
    vi.spyOn(window, "cancelAnimationFrame").mockImplementation((frame) => {
      frames.delete(frame);
    });
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(700);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(800);
    const messages = Array.from({ length: 60 }, (_value, index) =>
      message(`message-${index}`, `Message ${index}`),
    );
    const view = render(<MessageTimeline messages={messages} scopeId="channel" />);
    const flushFrames = async () => {
      for (let frameCount = 0; frames.size > 0 && frameCount < 12; frameCount += 1) {
        const queued = [...frames.entries()];
        frames.clear();
        await act(async () => {
          queued.forEach((frame) => frame[1](performance.now()));
        });
      }
    };
    await flushFrames();
    expect(document.querySelector('[data-message-id="message-0"]')).toBeNull();

    view.rerender(
      <MessageTimeline
        messages={messages}
        scopeId="channel"
        target={{ messageId: "message-0", key: "channel:message-0:first" }}
      />,
    );
    view.rerender(
      <MessageTimeline
        messages={messages}
        scopeId="channel"
        target={{ messageId: "message-1", key: "channel:message-1:second" }}
      />,
    );
    await flushFrames();

    const latest = document.querySelector<HTMLElement>('[data-message-id="message-1"]');
    const stale = document.querySelector<HTMLElement>('[data-message-id="message-0"]');
    expect(latest).toHaveClass("message--highlighted");
    expect(latest).toHaveFocus();
    expect(stale).not.toHaveClass("message--highlighted");

    await act(async () => vi.advanceTimersByTimeAsync(2500));
    expect(latest).not.toHaveClass("message--highlighted");
    expect(latest).toHaveFocus();

    const clearTimeout = vi.spyOn(window, "clearTimeout");
    const pendingView = render(
      <MessageTimeline
        messages={messages}
        scopeId="channel"
        target={{ messageId: "message-2", key: "channel:message-2:cleanup" }}
      />,
    );
    const firstBatch = [...frames.entries()];
    frames.clear();
    await act(async () => {
      firstBatch.forEach((frame) => frame[1](performance.now()));
    });
    expect(frames.size).toBeGreaterThan(0);
    pendingView.unmount();
    expect(frames.size).toBe(0);
    expect(clearTimeout).toHaveBeenCalled();
  });
});
