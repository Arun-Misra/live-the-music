import type { CSSProperties, PointerEvent as ReactPointerEvent, ReactNode } from "react";
import { useRef, useState } from "react";
import "./GlassAction.css";

export type GlassActionProps = {
  onClick: () => void;
  children?: ReactNode;
  className?: string;
  style?: CSSProperties;
  /** Compose `Shape` equivalent — a CSS border-radius (number treated as px). */
  shape?: string | number;
  /** Alias for `shape`. */
  radius?: string | number;
  strong?: boolean;
  enabled?: boolean;
  pressedScale?: number;
};

/**
 * Glass action surface — port of `GlassAction`: a clipped, clickable liquid-glass
 * box. Press scale, hover lift and a touch-centred radial highlight are handled
 * here; the glass fill/blur come from the shared `.glass` / `.glass-strong`
 * utilities.
 */
export function GlassAction({
  onClick,
  children,
  className,
  style,
  shape,
  radius,
  strong = false,
  enabled = true,
  pressedScale = 1.12,
}: GlassActionProps) {
  const ref = useRef<HTMLButtonElement | null>(null);
  const [pressed, setPressed] = useState(false);
  const [hovered, setHovered] = useState(false);
  const [touch, setTouch] = useState<{ x: number; y: number } | null>(null);

  const borderRadius =
    shape !== undefined
      ? typeof shape === "number"
        ? `${shape}px`
        : shape
      : radius !== undefined
      ? typeof radius === "number"
        ? `${radius}px`
        : radius
      : undefined;

  const updateTouch = (event: ReactPointerEvent<HTMLButtonElement>) => {
    const element = ref.current;
    if (!element) return;
    const rect = element.getBoundingClientRect();
    setTouch({ x: event.clientX - rect.left, y: event.clientY - rect.top });
  };

  const scale = pressed ? pressedScale : hovered ? 1.012 : 1;
  const glow = pressed ? 1 : hovered ? 0.34 : 0;

  const classes = ["glass-action"];
  classes.push(strong ? "glass-strong" : "glass");
  if (!enabled) classes.push("is-disabled");
  if (className) classes.push(className);

  return (
    <button
      ref={ref}
      type="button"
      className={classes.join(" ")}
      disabled={!enabled}
      onClick={enabled ? onClick : undefined}
      onPointerDown={(event) => {
        if (!enabled) return;
        updateTouch(event);
        setPressed(true);
      }}
      onPointerMove={(event) => {
        if (!pressed || !enabled) return;
        updateTouch(event);
      }}
      onPointerUp={() => {
        setPressed(false);
        setTouch(null);
      }}
      onPointerCancel={() => {
        setPressed(false);
        setTouch(null);
      }}
      onPointerEnter={() => {
        if (enabled) setHovered(true);
      }}
      onPointerLeave={() => {
        setHovered(false);
        setPressed(false);
        setTouch(null);
      }}
      style={{
        borderRadius,
        transform: `scale(${scale})`,
        ...style,
      }}
    >
      {glow > 0 && touch ? (
        <span
          className="glass-action-glow"
          aria-hidden="true"
          style={{
            opacity: glow,
            background: `radial-gradient(circle at ${touch.x}px ${touch.y}px, rgba(255, 255, 255, ${0.18 * glow}) 0%, transparent 62%), radial-gradient(ellipse at 50% 0%, rgba(255, 255, 255, ${0.08 * glow}) 0%, transparent 70%)`,
          }}
        />
      ) : null}
      <span className="glass-action-content">{children}</span>
    </button>
  );
}

export { GlassAction as PortGlassAction };
export { GlassAction as GlassActionPort };
