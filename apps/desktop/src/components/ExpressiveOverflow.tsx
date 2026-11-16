import type { CSSProperties } from "react";
import { Icon } from "./Icon";
import "./ExpressiveOverflow.css";

export type ExpressiveOverflowProps = {
  onClick?: () => void;
  className?: string;
  style?: CSSProperties;
};

/**
 * Port of `ExpressiveOverflowPort` — the shared tonal "more options" trigger.
 */
export function ExpressiveOverflow({ onClick, className, style }: ExpressiveOverflowProps) {
  const classes = ["expressive-overflow"];
  if (className) classes.push(className);

  return (
    <button
      type="button"
      className={classes.join(" ")}
      style={style}
      aria-label="More options"
      onClick={onClick}
    >
      <Icon name="more-vert" size={18} filled />
    </button>
  );
}

export { ExpressiveOverflow as ExpressiveOverflowPort };
