import type { CSSProperties, ReactNode } from "react";
import { useState } from "react";
import { PortExpressiveMotion, useExpressivePressScale } from "../lib/motion";
import "./ExpressiveMotion.css";

export type ExpressiveMotionProps = {
  children?: ReactNode;
  onClick?: () => void;
  enabled?: boolean;
  targetScale?: number;
  className?: string;
  style?: CSSProperties;
  as?: "button" | "div";
};

/**
 * Port of Compose's `portExpressivePressScale` / `portExpressiveBounceClickable`:
 * a surface that subtly squishes on press and springs back using the shared
 * Material 3 Expressive motion timings.
 */
export function ExpressiveMotion({
  children,
  onClick,
  enabled = true,
  targetScale = 0.96,
  className,
  style,
  as = "button",
}: ExpressiveMotionProps) {
  const [pressed, setPressed] = useState(false);
  const spring = PortExpressiveMotion.spatialFast();
  const scale = pressed && enabled ? targetScale : 1;

  const classes = ["expressive-motion"];
  if (!enabled) classes.push("is-disabled");
  if (className) classes.push(className);

  const commonStyle: CSSProperties = {
    transform: `scale(${scale})`,
    transition: `transform ${spring.duration}ms ${spring.easing}`,
    ...style,
  };

  const handlers = enabled
    ? {
        onPointerDown: () => setPressed(true),
        onPointerUp: () => setPressed(false),
        onPointerCancel: () => setPressed(false),
        onPointerLeave: () => setPressed(false),
        onClick,
      }
    : {};

  if (as === "div") {
    return (
      <div className={classes.join(" ")} style={commonStyle} {...handlers}>
        {children}
      </div>
    );
  }

  return (
    <button
      type="button"
      className={classes.join(" ")}
      disabled={!enabled}
      style={commonStyle}
      {...handlers}
    >
      {children}
    </button>
  );
}

/* Compose-style aliases. */
export { ExpressiveMotion as PortExpressiveMotion };
export { ExpressiveMotion as ExpressivePressScale };
export { ExpressiveMotion as PortExpressivePressScale };
export { ExpressiveMotion as ExpressiveBounceClickable };
export { ExpressiveMotion as PortExpressiveBounceClickable };
export const ExpressiveMotionPort = ExpressiveMotion;
export const PortExpressiveMotionPort = ExpressiveMotion;
export const PortExpressivePressScalePort = ExpressiveMotion;
export const PortExpressiveBounceClickablePort = ExpressiveMotion;

/* Modifier-style aliases pointing at the same component. */
export const portExpressivePressScale = ExpressiveMotion;
export const portExpressiveBounceClickable = ExpressiveMotion;
export const expressivePressScale = ExpressiveMotion;
export const expressiveBounceClickable = ExpressiveMotion;

/* Re-export the underlying hook for callers that want manual control. */
export { useExpressivePressScale };
