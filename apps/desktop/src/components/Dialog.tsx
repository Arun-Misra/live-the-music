import { useEffect, type ReactNode } from "react";
import { createPortal } from "react-dom";
import "./Dialog.css";

export type DialogProps = {
  open: boolean;
  title: string;
  onClose: () => void;
  children?: ReactNode;
  actions?: ReactNode;
  /** Wider layout for forms with several fields. */
  wide?: boolean;
};

/**
 * Material 3 alert dialog — port of the Compose `AlertDialog` surface used by
 * playlist, settings and player dialogs: 28px corners, title-high surface,
 * right-aligned text buttons, Escape and scrim click to dismiss.
 */
export function Dialog({ open, title, onClose, children, actions, wide = false }: DialogProps) {
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [open, onClose]);

  if (!open) return null;

  return createPortal(
    <div className="dialog-scrim" onClick={onClose}>
      <div
        className={wide ? "dialog wide" : "dialog"}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        onClick={(event) => event.stopPropagation()}
      >
        <h2 className="dialog-title">{title}</h2>
        {children ? <div className="dialog-body">{children}</div> : null}
        {actions ? <div className="dialog-actions">{actions}</div> : null}
      </div>
    </div>,
    document.body,
  );
}

export type DialogButtonProps = {
  children: ReactNode;
  onClick?: () => void;
  disabled?: boolean;
  variant?: "text" | "filled" | "danger";
};

export function DialogButton({ children, onClick, disabled = false, variant = "text" }: DialogButtonProps) {
  const classes = ["dialog-button"];
  if (variant !== "text") classes.push(variant);
  return (
    <button type="button" className={classes.join(" ")} onClick={onClick} disabled={disabled}>
      {children}
    </button>
  );
}
