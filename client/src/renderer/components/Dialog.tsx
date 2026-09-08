import { X } from "lucide-react";
import { useId, type ReactNode } from "react";
import { Overlay } from "./Overlay";

export function Dialog({
  title,
  description,
  children,
  onClose,
}: {
  title: string;
  description?: string;
  children: ReactNode;
  onClose: () => void;
}) {
  const descriptionId = useId();
  return (
    <Overlay
      modal
      layer="dialog"
      label={title}
      {...(description ? { describedBy: descriptionId } : {})}
      className="dialog-panel"
      onClose={onClose}
    >
      <header className="dialog-panel__header">
        <div>
          <h2>{title}</h2>
          {description && <p id={descriptionId}>{description}</p>}
        </div>
        <button
          type="button"
          className="icon-button"
          aria-label={`Close ${title}`}
          onClick={onClose}
        >
          <X size={18} />
        </button>
      </header>
      {children}
    </Overlay>
  );
}
