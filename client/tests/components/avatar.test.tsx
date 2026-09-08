import { fireEvent, render, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Avatar } from "../../src/renderer/components/Avatar";
import { createMockServices, ServiceProvider } from "../../src/renderer/services/context";
import { people } from "../../src/renderer/services/mock/fixtures";

afterEach(() => vi.unstubAllGlobals());
describe("avatar resources", () => {
  it("keeps initials during image loading and restores fallback after image error", () => {
    const user = { ...people[0]!, initials: "AB", avatarUrl: "https://media.test/avatar.png" };
    const view = render(<Avatar user={user} />);
    expect(view.container).toHaveTextContent("AB");
    const image = view.container.querySelector("img")!;
    fireEvent.load(image);
    expect(view.container).not.toHaveTextContent("AB");
    fireEvent.error(image);
    expect(view.container).toHaveTextContent("AB");
    expect(view.container.querySelector("img")).toBeNull();
  });
  it("loads authorized bytes, versions the resource and revokes every owned object URL", async () => {
    const services = createMockServices();
    services.uploads.download = vi.fn(async () => new Uint8Array([1, 2, 3]));
    const create = vi.fn().mockReturnValueOnce("blob:first").mockReturnValueOnce("blob:second");
    const revoke = vi.fn();
    const originalCreate = Object.getOwnPropertyDescriptor(URL, "createObjectURL"),
      originalRevoke = Object.getOwnPropertyDescriptor(URL, "revokeObjectURL");
    URL.createObjectURL = create;
    URL.revokeObjectURL = revoke;
    try {
      const renderAvatar = (id: string) => (
        <ServiceProvider value={services}>
          <Avatar user={{ ...people[0]!, avatarStorageId: id }} />
        </ServiceProvider>
      );
      const view = render(renderAvatar("first"));
      await waitFor(() =>
        expect(view.container.querySelector("img")).toHaveAttribute("src", "blob:first"),
      );
      view.rerender(renderAvatar("second"));
      await waitFor(() =>
        expect(view.container.querySelector("img")).toHaveAttribute("src", "blob:second"),
      );
      expect(revoke).toHaveBeenCalledWith("blob:first");
      view.unmount();
      expect(revoke).toHaveBeenCalledWith("blob:second");
      expect(services.uploads.download).toHaveBeenCalledWith("second");
    } finally {
      if (originalCreate) Object.defineProperty(URL, "createObjectURL", originalCreate);
      else Reflect.deleteProperty(URL, "createObjectURL");
      if (originalRevoke) Object.defineProperty(URL, "revokeObjectURL", originalRevoke);
      else Reflect.deleteProperty(URL, "revokeObjectURL");
    }
  });
  it("renders initials if authenticated media fails", async () => {
    const services = createMockServices();
    services.uploads.download = vi.fn().mockRejectedValue(new Error("Storage unavailable"));
    const view = render(
      <ServiceProvider value={services}>
        <Avatar user={{ ...people[0]!, initials: "AB", avatarStorageId: "missing" }} />
      </ServiceProvider>,
    );
    await waitFor(() => expect(services.uploads.download).toHaveBeenCalled());
    expect(view.container).toHaveTextContent("AB");
    expect(view.container.querySelector("img")).toBeNull();
  });
});
