import type { CSSProperties, ReactNode } from "react";
import "./FloatingToolbar.css";

export type FloatingToolbarProps = {
  /** Material 3 tonal/shadow elevation in dp. Defaults to 6. */
  elevation?: number;
  children?: ReactNode;
  className?: string;
  style?: CSSProperties;
};

/**
 * Floating toolbar — port of `PortFloatingToolbar`: a pill-shaped Material 3
 * Expressive surface (`surfaceContainerHigh`) with 6dp elevation, 16/8px
 * padding and 12px gaps between its children.
 */
export function FloatingToolbar({
  elevation = 6,
  children,
  className,
  style,
}: FloatingToolbarProps) {
  const classes = ["floating-toolbar"];
  if (className) classes.push(className);

  const shadow = `0 ${Math.max(2, elevation)}px ${elevation * 4}px rgb(0 0 0 / 28%), 0 ${Math.max(1, Math.round(elevation / 2))}px ${elevation * 2}px rgb(0 0 0 / 22%)`;

  return (
    <div
      className={classes.join(" ")}
      role="toolbar"
      style={{ boxShadow: shadow, ...style }}
    >
      {children}
    </div>
  );
}

export { FloatingToolbar as PortFloatingToolbar };
export { FloatingToolbar as FloatingToolbarPort };
