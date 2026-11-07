import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { Icon, type IconName } from "./Icon";
import "./Menu.css";

export type MenuItem = {
  id: string;
  label: string;
  icon?: IconName;
  hint?: string;
  danger?: boolean;
  disabled?: boolean;
  /** Renders a divider above this item. */
  divider?: boolean;
  onSelect: () => void;
};

export type MenuProps = {
  open: boolean;
  onClose: () => void;
  /** Viewport rect of the trigger; the panel anchors under its trailing edge. */
  anchor: DOMRect | null;
  items: MenuItem[];
  minWidth?: number;
  align?: "start" | "end";
};

/** Floating menu panel portal, positioned from the trigger's viewport rect. */
export function Menu({ open, onClose, anchor, items, minWidth = 188, align = "end" }: MenuProps) {
  const panelRef = useRef<HTMLDivElement | null>(null);
  const [position, setPosition] = useState<{ top: number; left: number } | null>(null);

  useLayoutEffect(() => {
    if (!open || !anchor) {
      setPosition(null);
      return;
    }
    const panel = panelRef.current;
    const width = panel?.offsetWidth ?? minWidth;
    const height = panel?.offsetHeight ?? items.length * 44 + 16;
    const margin = 8;
    const preferred = align === "end" ? anchor.right - width : anchor.left;
    const left = Math.min(window.innerWidth - width - margin, Math.max(margin, preferred));
    const below = anchor.bottom + 6;
    const top =
      below + height + margin > window.innerHeight ? Math.max(margin, anchor.top - height - 6) : below;
    setPosition({ top, left });
  }, [open, anchor, items.length, minWidth, align]);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: PointerEvent) => {
      const panel = panelRef.current;
      if (panel && event.target instanceof Node && panel.contains(event.target)) return;
      onClose();
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("keydown", onKeyDown, true);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("keydown", onKeyDown, true);
    };
  }, [open, onClose]);

  if (!open) return null;

  return createPortal(
    <div
      ref={panelRef}
      className="menu-panel glass-strong"
      role="menu"
      style={{
        minWidth,
        top: position?.top ?? -9999,
        left: position?.left ?? -9999,
        visibility: position ? "visible" : "hidden",
      }}
    >
      {items.map((item) => (
        <div key={item.id}>
          {item.divider ? <div className="menu-divider" role="separator" /> : null}
          <button
            type="button"
            role="menuitem"
            className={item.danger ? "menu-item danger" : "menu-item"}
            disabled={item.disabled}
            onClick={() => {
              onClose();
              item.onSelect();
            }}
          >
            {item.icon ? <Icon name={item.icon} size={18} /> : null}
            <span className="menu-label">{item.label}</span>
            {item.hint ? <span className="menu-hint">{item.hint}</span> : null}
          </button>
        </div>
      ))}
    </div>,
    document.body,
  );
}

export type MenuButtonProps = {
  items: MenuItem[];
  label?: string;
  icon?: IconName;
  className?: string;
  size?: "small" | "regular";
  disabled?: boolean;
  children?: ReactNode;
};

/** Icon button that owns its menu open state — mirrors `OverflowMenuButtonPort`. */
export function MenuButton({
  items,
  label = "More options",
  icon = "more-vert",
  className,
  size = "regular",
  disabled,
  children,
}: MenuButtonProps) {
  const buttonRef = useRef<HTMLButtonElement | null>(null);
  const [open, setOpen] = useState(false);
  const [anchor, setAnchor] = useState<DOMRect | null>(null);

  const toggle = useCallback(() => {
    const rect = buttonRef.current?.getBoundingClientRect() ?? null;
    setAnchor(rect);
    setOpen((value) => !value);
  }, []);

  const close = useCallback(() => setOpen(false), []);

  const classes = ["icon-btn", size === "small" ? "small" : "", className ?? ""]
    .filter(Boolean)
    .join(" ");

  return (
    <>
      <button
        ref={buttonRef}
        type="button"
        className={classes}
        aria-label={label}
        aria-haspopup="menu"
        aria-expanded={open}
        disabled={disabled}
        onClick={toggle}
      >
        {children ?? <Icon name={icon} size={size === "small" ? 18 : 20} />}
      </button>
      <Menu open={open} onClose={close} anchor={anchor} items={items} />
    </>
  );
}
