import type { ReactNode } from "react";
import { Icon, type IconName } from "./Icon";
import "./GroupRow.css";

export type GroupPosition = "single" | "top" | "middle" | "bottom";

/** Port of `portGroupPositionFor`. */
export function groupPositionFor(index: number, count: number): GroupPosition {
  if (count <= 1) return "single";
  if (index === 0) return "top";
  if (index === count - 1) return "bottom";
  return "middle";
}

export type GroupRowProps = {
  icon: IconName;
  title: string;
  subtitle?: string;
  onClick?: () => void;
  position?: GroupPosition;
  trailing?: ReactNode;
  danger?: boolean;
  /** Tints the 44px leading badge; defaults to the primary container. */
  iconContainer?: string;
  iconTint?: string;
  className?: string;
};

/**
 * Grouped expressive row — port of `PortExpressiveGroupRow`: 28px outer /
 * 6px inner corners, tonal icon badge, press scale and a chevron unless a
 * trailing slot replaces it.
 */
export function GroupRow({
  icon,
  title,
  subtitle,
  onClick,
  position = "single",
  trailing,
  danger = false,
  iconContainer,
  iconTint,
  className,
}: GroupRowProps) {
  const classes = ["group-row", `pos-${position}`];
  if (danger) classes.push("danger");
  if (className) classes.push(className);

  const badgeStyle = {
    background: iconContainer ?? "var(--md-primary-container)",
    color: iconTint ?? "var(--md-on-primary-container)",
  };

  return (
    <div
      className={classes.join(" ")}
      role="button"
      tabIndex={0}
      onClick={onClick}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onClick?.();
        }
      }}
    >
      <span className="group-row-badge" style={badgeStyle} aria-hidden="true">
        <Icon name={icon} size={22} />
      </span>
      <span className="group-row-text">
        <span className="group-row-title truncate">{title}</span>
        {subtitle ? <span className="group-row-subtitle truncate">{subtitle}</span> : null}
      </span>
      {trailing ?? <Icon name="chevron-right" size={20} className="group-row-chevron" />}
    </div>
  );
}
