import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { App } from "../../src/renderer/App";
import { createMockServices } from "../../src/renderer/services/context";
import { ApiClientError } from "../../src/renderer/services/api/ApiClient";

describe("registration field errors", () => {
  it("blocks short passwords and displays server field reasons after a valid submission", async () => {
    window.location.hash = "#/auth";
    const services = createMockServices();
    const register = vi.spyOn(services.auth, "register").mockRejectedValue(
      new ApiClientError("Display name: value cannot be blank", 422, "validation_failed", {
        displayName: "value cannot be blank",
      }),
    );
    const user = userEvent.setup();
    render(<App services={services} />);
    await user.click(await screen.findByRole("button", { name: "Create account" }));
    expect(screen.queryByLabelText("Email")).not.toBeInTheDocument();
    await user.type(screen.getByLabelText("Display name"), "Alice");
    await user.type(screen.getByLabelText("Username"), "alice");
    await user.type(screen.getByLabelText("Password"), "x".repeat(11));
    const form = screen.getByLabelText("Password").closest("form")!;
    fireEvent.submit(form);
    expect(await screen.findByText("Password must contain at least 12 characters.")).toBeVisible();
    expect(register).not.toHaveBeenCalled();
    await user.type(screen.getByLabelText(/Password/), "x");
    fireEvent.submit(form);
    await waitFor(() => expect(register).toHaveBeenCalledOnce());
    expect(await screen.findByText("value cannot be blank")).toBeVisible();
    expect(screen.getByRole("textbox", { name: /Display name/ })).toHaveAttribute(
      "aria-invalid",
      "true",
    );
  });
});
