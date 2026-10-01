import type { Attachment } from "../../domain/models";
import type { UploadsService } from "../../services/ports";

const supportedTypes = new Set(["image/png", "image/jpeg", "image/webp", "image/gif"]);
const maximumBytes = 32 * 1024 * 1024;
const maximumEntries = 16;

interface PreviewEntry {
  references: number;
  size: number;
  source: Promise<string>;
  url?: string;
}

const caches = new WeakMap<UploadsService, Map<string, PreviewEntry>>();

export function supportsImagePreview(contentType: string): boolean {
  return supportedTypes.has(contentType);
}

function matchesImageType(bytes: Uint8Array, contentType: string): boolean {
  const prefix = (...values: number[]) => values.every((value, index) => bytes[index] === value);
  if (contentType === "image/png") return prefix(137, 80, 78, 71, 13, 10, 26, 10);
  if (contentType === "image/jpeg") return prefix(255, 216, 255);
  if (contentType === "image/gif")
    return prefix(71, 73, 70, 56) && [55, 57].includes(bytes[4] ?? 0) && bytes[5] === 97;
  return (
    contentType === "image/webp" &&
    prefix(82, 73, 70, 70) &&
    bytes[8] === 87 &&
    bytes[9] === 69 &&
    bytes[10] === 66 &&
    bytes[11] === 80
  );
}

export function acquireImagePreview(
  uploads: UploadsService,
  accountId: string,
  attachment: Pick<Attachment, "id" | "contentType" | "size">,
): { source: Promise<string>; release: () => void } {
  if (
    !supportsImagePreview(attachment.contentType) ||
    !Number.isSafeInteger(attachment.size) ||
    attachment.size <= 0 ||
    attachment.size > maximumBytes
  )
    throw new Error("Image preview is unavailable for this file.");
  let cache = caches.get(uploads);
  if (!cache) {
    cache = new Map();
    caches.set(uploads, cache);
  }
  const key = JSON.stringify([accountId, attachment.id, attachment.contentType, attachment.size]);
  let entry = cache.get(key);
  if (!entry) {
    const total = [...cache.values()].reduce((sum, current) => sum + current.size, 0);
    if (cache.size >= maximumEntries || total + attachment.size > maximumBytes)
      throw new Error("Image preview memory limit reached.");
    const created: PreviewEntry = {
      references: 0,
      size: attachment.size,
      source: Promise.resolve().then(async () => {
        const bytes = await uploads.download(attachment.id);
        if (
          bytes.byteLength !== attachment.size ||
          !matchesImageType(bytes, attachment.contentType)
        )
          throw new Error("The image content does not match its metadata.");
        if (created.references === 0) throw new Error("Image preview was released.");
        created.url = URL.createObjectURL(
          new Blob([new Uint8Array(bytes)], { type: attachment.contentType }),
        );
        return created.url;
      }),
    };
    entry = created;
    cache.set(key, entry);
  }
  entry.references += 1;
  let released = false;
  return {
    source: entry.source,
    release: () => {
      if (released) return;
      released = true;
      entry.references -= 1;
      if (entry.references === 0) {
        if (entry.url) URL.revokeObjectURL(entry.url);
        if (cache.get(key) === entry) cache.delete(key);
      }
    },
  };
}
