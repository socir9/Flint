import { afterEach, describe, expect, it, vi } from "vitest";
import { acquireImagePreview } from "../../src/renderer/features/messages/image-preview";
import type { Attachment } from "../../src/renderer/domain/models";
import type { UploadsService } from "../../src/renderer/services/ports";

const png = new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]);
const attachment: Attachment = {
  id: "synthetic-image",
  filename: "image.png",
  contentType: "image/png",
  size: png.length,
  kind: "image",
};

afterEach(() => vi.restoreAllMocks());

describe("authorized image preview leases", () => {
  it("rejects invalid and oversized metadata before starting a download", () => {
    const uploads = {
      download: vi.fn(() => new Promise<Uint8Array>(() => undefined)),
    } as unknown as UploadsService;
    for (const size of [0, -1, Number.NaN, Number.POSITIVE_INFINITY, 8.5, 32 * 1024 * 1024 + 1])
      expect(() => acquireImagePreview(uploads, "alice", { ...attachment, size })).toThrow(
        "unavailable",
      );
    expect(uploads.download).not.toHaveBeenCalled();
  });

  it("caps active entries and allows a new preview after leases are released", async () => {
    vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:synthetic-image");
    vi.spyOn(URL, "revokeObjectURL").mockImplementation(() => undefined);
    const uploads = { download: vi.fn(async () => png) } as unknown as UploadsService;
    const leases = Array.from({ length: 16 }, (_, index) =>
      acquireImagePreview(uploads, "alice", { ...attachment, id: `image-${index}` }),
    );
    await Promise.all(leases.map((lease) => lease.source));
    expect(() => acquireImagePreview(uploads, "alice", { ...attachment, id: "image-17" })).toThrow(
      "memory limit",
    );
    leases.forEach((lease) => lease.release());
    const next = acquireImagePreview(uploads, "alice", { ...attachment, id: "image-17" });
    await expect(next.source).resolves.toBe("blob:synthetic-image");
    next.release();
  });

  it("does not create an object URL when content length disagrees with metadata", async () => {
    const create = vi.spyOn(URL, "createObjectURL");
    const uploads = { download: vi.fn(async () => png) } as unknown as UploadsService;
    const lease = acquireImagePreview(uploads, "alice", { ...attachment, size: png.length + 1 });
    await expect(lease.source).rejects.toThrow("metadata");
    expect(create).not.toHaveBeenCalled();
    lease.release();
  });

  it("shares one download and URL, then revokes exactly once after the last release", async () => {
    const create = vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:synthetic-image");
    const revoke = vi.spyOn(URL, "revokeObjectURL").mockImplementation(() => undefined);
    const uploads = { download: vi.fn(async () => png) } as unknown as UploadsService;
    const first = acquireImagePreview(uploads, "alice", attachment);
    const second = acquireImagePreview(uploads, "alice", attachment);
    await expect(Promise.all([first.source, second.source])).resolves.toEqual([
      "blob:synthetic-image",
      "blob:synthetic-image",
    ]);
    expect(uploads.download).toHaveBeenCalledOnce();
    expect(create).toHaveBeenCalledOnce();
    first.release();
    first.release();
    expect(revoke).not.toHaveBeenCalled();
    second.release();
    expect(revoke).toHaveBeenCalledExactlyOnceWith("blob:synthetic-image");
  });

  it("fetches again after the final unmount instead of retaining account media", async () => {
    const create = vi
      .spyOn(URL, "createObjectURL")
      .mockReturnValueOnce("blob:first")
      .mockReturnValueOnce("blob:reentry");
    const revoke = vi.spyOn(URL, "revokeObjectURL").mockImplementation(() => undefined);
    const uploads = { download: vi.fn(async () => png) } as unknown as UploadsService;
    const first = acquireImagePreview(uploads, "alice", attachment);
    const simultaneous = acquireImagePreview(uploads, "alice", attachment);
    await Promise.all([first.source, simultaneous.source]);
    expect(uploads.download).toHaveBeenCalledTimes(1);
    first.release();
    expect(revoke).not.toHaveBeenCalled();
    simultaneous.release();
    expect(revoke).toHaveBeenCalledExactlyOnceWith("blob:first");
    const reentry = acquireImagePreview(uploads, "alice", attachment);
    await expect(reentry.source).resolves.toBe("blob:reentry");
    expect(uploads.download).toHaveBeenCalledTimes(2);
    expect(create).toHaveBeenCalledTimes(2);
    reentry.release();
    expect(revoke).toHaveBeenCalledTimes(2);
  });

  it("does not share downloads across accounts", async () => {
    vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:synthetic-image");
    vi.spyOn(URL, "revokeObjectURL").mockImplementation(() => undefined);
    const uploads = { download: vi.fn(async () => png) } as unknown as UploadsService;
    const first = acquireImagePreview(uploads, "alice", attachment);
    const second = acquireImagePreview(uploads, "bob", attachment);
    await Promise.all([first.source, second.source]);
    expect(uploads.download).toHaveBeenCalledTimes(2);
    first.release();
    second.release();
  });

  it("does not create an object URL when released before download completes", async () => {
    const create = vi.spyOn(URL, "createObjectURL");
    const uploads = { download: vi.fn(async () => png) } as unknown as UploadsService;
    const lease = acquireImagePreview(uploads, "alice", attachment);
    lease.release();
    await expect(lease.source).rejects.toThrow("released");
    expect(create).not.toHaveBeenCalled();
  });

  it("rejects unsupported types, mismatched MIME and unavailable content", async () => {
    const uploads = { download: vi.fn(async () => png) } as unknown as UploadsService;
    expect(() =>
      acquireImagePreview(uploads, "alice", { ...attachment, contentType: "image/svg+xml" }),
    ).toThrow("unavailable");
    const wrong = acquireImagePreview(uploads, "alice", {
      ...attachment,
      contentType: "image/jpeg",
    });
    await expect(wrong.source).rejects.toThrow("metadata");
    wrong.release();
    vi.mocked(uploads.download).mockRejectedValue(new Error("Access denied"));
    const denied = acquireImagePreview(uploads, "alice", attachment);
    await expect(denied.source).rejects.toThrow("Access denied");
    denied.release();
  });
});
