import {
  createContext,
  useCallback,
  useContext,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEventHandler,
  type CSSProperties,
  type ReactNode,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";

export type OverlayLayer = "popover" | "menu" | "tooltip" | "call" | "dialog" | "critical";
const layers: Record<OverlayLayer, number> = {
  popover: 10,
  menu: 20,
  tooltip: 30,
  call: 40,
  dialog: 50,
  critical: 60,
};
interface Entry {
  id: string;
  modal: boolean;
  layer: OverlayLayer;
}
interface OverlayContextValue {
  root: HTMLDivElement | null;
  entries: Entry[];
  register: (entry: Entry) => () => void;
}
const OverlayContext = createContext<OverlayContextValue | null>(null);
const focusable =
  'button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])';

export function OverlayProvider({ children }: { children: ReactNode }) {
  const [root, setRoot] = useState<HTMLDivElement | null>(null);
  const [entries, setEntries] = useState<Entry[]>([]);
  const register = useCallback((entry: Entry) => {
    setEntries((items) => [...items.filter((item) => item.id !== entry.id), entry]);
    return () => setEntries((items) => items.filter((item) => item.id !== entry.id));
  }, []);
  const value = useMemo(() => ({ root, entries, register }), [root, entries, register]);
  return (
    <OverlayContext.Provider value={value}>
      <div className="application-surface" inert={entries.some((entry) => entry.modal)}>
        {children}
      </div>
      <div id="orbit-overlays" ref={setRoot} />
    </OverlayContext.Provider>
  );
}

export function positionOverlay(
  anchor: DOMRect,
  width: number,
  height: number,
  viewportWidth: number,
  viewportHeight: number,
) {
  const gap = 8;
  return {
    left: Math.max(gap, Math.min(anchor.left, viewportWidth - width - gap)),
    top: Math.max(
      gap,
      Math.min(
        anchor.top >= height + gap ? anchor.top - height - gap : anchor.bottom + gap,
        viewportHeight - height - gap,
      ),
    ),
  };
}

export function Overlay({
  children,
  label,
  describedBy,
  className,
  onClose,
  anchor,
  modal = false,
  layer = "popover",
  role = "dialog",
  onKeyDown,
}: {
  onKeyDown?: KeyboardEventHandler<HTMLDivElement>;
  children: ReactNode;
  label: string;
  describedBy?: string;
  className: string;
  onClose: () => void;
  anchor?: RefObject<HTMLElement | null>;
  modal?: boolean;
  layer?: OverlayLayer;
  role?: "dialog" | "menu" | "tooltip";
}) {
  const context = useContext(OverlayContext);
  if (!context) throw new Error("Overlays require OverlayProvider");
  const { root, entries, register } = context;
  const id = useId();
  const panel = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  useLayoutEffect(() => {
    close.current = onClose;
  }, [onClose]);
  const index = entries.findIndex((entry) => entry.id === id);
  const top = entries.at(-1)?.id === id;
  const lastModal = entries.reduce(
    (last, entry, entryIndex) => (entry.modal ? entryIndex : last),
    -1,
  );
  let order = 0;
  for (const entry of entries.slice(0, index + 1)) order = Math.max(order + 1, layers[entry.layer]);

  useLayoutEffect(() => {
    if (!root) return;
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const unregister = register({ id, modal, layer });
    const element = panel.current;
    (element?.querySelector<HTMLElement>(focusable) ?? element)?.focus();
    return () => {
      unregister();
      queueMicrotask(() => {
        if (
          previous?.isConnected &&
          !previous.closest("[inert]") &&
          (document.activeElement === document.body || !document.activeElement?.isConnected)
        )
          previous.focus();
      });
    };
  }, [id, layer, modal, register, root]);

  useLayoutEffect(() => {
    const element = panel.current;
    if (!root || !element || !anchor) return;
    const update = () => {
      const trigger = anchor.current;
      if (!trigger?.isConnected) {
        close.current();
        return;
      }
      const rect = element.getBoundingClientRect();
      const point = positionOverlay(
        trigger.getBoundingClientRect(),
        rect.width,
        rect.height,
        window.innerWidth,
        window.innerHeight,
      );
      element.style.left = `${point.left}px`;
      element.style.top = `${point.top}px`;
    };
    update();
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(update);
    observer?.observe(element);
    if (anchor.current) observer?.observe(anchor.current);
    window.addEventListener("resize", update);
    window.addEventListener("scroll", update, true);
    return () => {
      observer?.disconnect();
      window.removeEventListener("resize", update);
      window.removeEventListener("scroll", update, true);
    };
  }, [anchor, root]);

  useLayoutEffect(() => {
    if (!top) return;
    const element = panel.current;
    const focusFirst = () => (element?.querySelector<HTMLElement>(focusable) ?? element)?.focus();
    if (modal && !element?.contains(document.activeElement)) focusFirst();
    const key = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      if (event.key === "Escape") {
        event.preventDefault();
        close.current();
      }
      if (event.key === "Tab" && modal && element) {
        const items = [...element.querySelectorAll<HTMLElement>(focusable)].filter(
          (item) => !item.closest("[inert]") && !item.hidden,
        );
        const first = items[0];
        const last = items.at(-1);
        if (!first || !last) {
          event.preventDefault();
          element.focus();
        } else if (
          event.shiftKey &&
          (document.activeElement === first || !element.contains(document.activeElement))
        ) {
          event.preventDefault();
          last.focus();
        } else if (
          !event.shiftKey &&
          (document.activeElement === last || !element.contains(document.activeElement))
        ) {
          event.preventDefault();
          first.focus();
        }
      }
    };
    const outside = (event: PointerEvent) => {
      if (
        event.target instanceof Node &&
        !element?.contains(event.target) &&
        !anchor?.current?.contains(event.target)
      )
        close.current();
    };
    const focus = (event: FocusEvent) => {
      if (modal && event.target instanceof Node && !element?.contains(event.target)) focusFirst();
    };
    document.addEventListener("keydown", key);
    document.addEventListener("pointerdown", outside);
    document.addEventListener("focusin", focus);
    return () => {
      document.removeEventListener("keydown", key);
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("focusin", focus);
    };
  }, [anchor, modal, top]);

  if (!root) return null;
  return createPortal(
    <div
      data-orbit-overlay={id}
      data-layer={layer}
      className={`overlay-host${modal ? " overlay-host--modal" : ""}`}
      inert={index >= 0 && index < lastModal}
      style={{ "--overlay-order": order } as CSSProperties}
    >
      <div
        onKeyDown={onKeyDown}
        role={role}
        aria-label={label}
        aria-describedby={describedBy}
        aria-modal={modal || undefined}
        tabIndex={-1}
        ref={panel}
        className={className}
      >
        {children}
      </div>
    </div>,
    root,
  );
}
