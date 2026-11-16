import type { CSSProperties, ReactNode } from "react";
import { Icon } from "./Icon";
import "./OverflowMenuButton.css";

export type OverflowMenuButtonProps = {
  onClick?: () => void;
  className?: string;
  label?: string;
  disabled?: boolean;
  style?: CSSProperties;
  children?: ReactNode;
};

/**
 * Shared 26x32dp overflow trigger — port of `PortOverflowMenuButton`
 * (OverflowMenuButtonPort.kt). Tonal MoreVert button used at the trailing edge
 * of rows.
 */
export function OverflowMenuButton({
  onClick,
  className,
  label = "More options",
  disabled,
  style,
  children,
}: OverflowMenuButtonProps) {
  const classes = ["overflow-menu-button"];
  if (className) classes.push(className);

  return (
    <button
      type="button"
      className={classes.join(" ")}
      aria-label={label}
      title={label}
      disabled={disabled}
      onClick={onClick}
      style={style}
    >
      {children ?? <Icon name="more-vert" size={18} />}
    </button>
  );
}

export { OverflowMenuButton as PortOverflowMenuButton };
export { OverflowMenuButton as OverflowMenuButtonPort };