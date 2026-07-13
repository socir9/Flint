import type { UploadItem } from "../../domain/models";

export type UploadQueueAction =
  | { type: "enqueue"; item: UploadItem }
  | { type: "start"; id: string }
  | { type: "progress"; id: string; progress: number }
  | { type: "complete"; id: string; attachment: NonNullable<UploadItem["attachment"]> }
  | { type: "fail"; id: string; error: string }
  | { type: "cancel"; id: string }
  | { type: "retry"; id: string }
  | { type: "remove"; id: string };

function clearUploadError(item: UploadItem): UploadItem {
  const cleared = { ...item };
  delete cleared.error;
  return cleared;
}

export function uploadQueueReducer(
  items: readonly UploadItem[],
  action: UploadQueueAction,
): UploadItem[] {
  if (action.type === "enqueue") return [...items, action.item];
  if (action.type === "remove") return items.filter((item) => item.id !== action.id);
  return items.map((item) => {
    if (item.id !== action.id) return item;
    switch (action.type) {
      case "start":
        return { ...clearUploadError(item), status: "uploading", progress: 0 };
      case "progress":
        return {
          ...item,
          status: "uploading",
          progress: Math.min(1, Math.max(item.progress, action.progress)),
        };
      case "complete":
        return {
          ...clearUploadError(item),
          status: "completed",
          progress: 1,
          attachment: action.attachment,
        };
      case "fail":
        return { ...item, status: "failed", error: action.error };
      case "cancel":
        return { ...item, status: "cancelled" };
      case "retry":
        return { ...clearUploadError(item), status: "queued", progress: 0 };
      default:
        return item;
    }
  });
}

export function validateUpload(
  input: Pick<UploadItem, "name" | "size" | "contentType">,
): string | null {
  if (input.size <= 0) return "This file is empty.";
  if (input.size > 25 * 1024 * 1024) return "Files must be 25 MB or smaller.";
  const allowed =
    /^(?:image\/(?:png|jpeg|gif|webp)|audio\/(?:mpeg|ogg|wav|webm)|video\/mp4|application\/pdf|text\/plain)$/u;
  if (!allowed.test(input.contentType)) return "This file type is not supported.";
  if (!input.name.trim()) return "The file needs a name.";
  return null;
}
