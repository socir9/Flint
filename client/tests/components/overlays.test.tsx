import { useRef, useState } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { Overlay, OverlayProvider, positionOverlay } from "../../src/renderer/components/Overlay";
import { Dialog } from "../../src/renderer/components/Dialog";

function Harness() {
  const [profile, setProfile] = useState(false);
  const [dialog, setDialog] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  return (
    <OverlayProvider>
      <button ref={anchor} onClick={() => setProfile(true)}>
        Profile
      </button>
      <button>Background</button>
      {profile && (
        <Overlay
          label="Profile details"
          className="user-popover"
          anchor={anchor}
          onClose={() => setProfile(false)}
        >
          <button onClick={() => setDialog(true)}>Confirm action</button>
          <button>Last profile action</button>
          {dialog && (
            <Dialog title="Confirmation" onClose={() => setDialog(false)}>
              <input aria-label="Confirmation text" />
              <button>Last action</button>
            </Dialog>
          )}
        </Overlay>
      )}
    </OverlayProvider>
  );
}

describe("shared overlay stack", () => {
  it("portals out of app clipping, closes outside and restores keyboard focus", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    await user.click(screen.getByRole("button", { name: "Profile" }));
    const dialog = screen.getByRole("dialog", { name: "Profile details" });
    expect(dialog.closest("#orbit-overlays")).not.toBeNull();
    expect(dialog.closest(".application-surface")).toBeNull();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.getByRole("button", { name: "Profile" })).toHaveFocus());
    await user.click(screen.getByRole("button", { name: "Profile" }));
    fireEvent.pointerDown(document.body);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
  it("traps modal focus and closes only the nested top overlay", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    await user.click(screen.getByRole("button", { name: "Profile" }));
    await user.click(screen.getByRole("button", { name: "Confirm action" }));
    expect(document.querySelector(".application-surface")).toHaveAttribute("inert");
    expect(screen.getByRole("dialog", { name: "Confirmation" })).toHaveAttribute(
      "aria-modal",
      "true",
    );
    screen.getByRole("button", { name: "Last action" }).focus();
    await user.tab();
    expect(screen.getByRole("button", { name: "Close Confirmation" })).toHaveFocus();
    await user.tab({ shift: true });
    expect(screen.getByRole("button", { name: "Last action" })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Confirmation" })).not.toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "Profile details" })).toBeInTheDocument();
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Confirm action" })).toHaveFocus(),
    );
    expect(document.querySelector(".application-surface")).not.toHaveAttribute("inert");
  });
  it.each([
    [0, 0],
    [790, 0],
    [0, 590],
    [790, 590],
  ])("clamps all viewport edges (%i,%i)", (x, y) => {
    const position = positionOverlay(new DOMRect(x, y, 10, 10), 250, 200, 800, 600);
    expect(position.left).toBeGreaterThanOrEqual(8);
    expect(position.left + 250).toBeLessThanOrEqual(792);
    expect(position.top).toBeGreaterThanOrEqual(8);
    expect(position.top + 200).toBeLessThanOrEqual(592);
  });
});
