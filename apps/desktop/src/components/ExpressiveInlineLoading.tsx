import type { CSSProperties } from "react";
import "./ExpressiveInlineLoading.css";

export type ExpressiveInlineLoadingProps = {
  color?: string;
  size?: number;
  strokeWidth?: number;
  className?: string;
  style?: CSSProperties;
};

/**
 * Port of `ExpressiveInlineLoadingPort` — a compact indeterminate spinner.
 */
export function ExpressiveInlineLoading({
  color = "var(--md-primary)",
  size = 22,
  strokeWidth = 2.5,
  className,
  style,
}: ExpressiveInlineLoadingProps) {
  const classes = ["expressive-inline-loading"];
  if (className) classes.push(className);

  return (
    <span
      className={classes.join(" ")}
      style={{
        width: size,
        height: size,
        borderWidth: strokeWidth,
        borderColor: `color-mix(in oklab, ${color} 22%, transparent)`,
        borderTopColor: color,
        ...style,
      }}
      role="status"
      aria-label="Loading"
    />
  );
}

export { ExpressiveInlineLoading as ExpressiveInlineLoadingPort };
