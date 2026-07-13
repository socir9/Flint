import { useUiStore } from "../state/ui";

export function LiveAnnouncer() {
  const announcement = useUiStore((state) => state.announcement);
  return (
    <div className="sr-only" role="status" aria-live="polite" aria-atomic="true">
      {announcement}
    </div>
  );
}
