import type { CSSProperties, KeyboardEvent as ReactKeyboardEvent, ReactNode } from "react";
import "./LiquidGlassCard.css";

export type LiquidGlassCardProps = {
  /** Extra class names appended to the card root. */
  className?: string;
  /** Inline styles merged onto the card root. */
  style?: CSSProperties;
  /** Compose `Shape` equivalent — a CSS border-radius (number treated as px). */
  shape?: string | number;
  /** Alias for `shape`. */
  radius?: string | number;
  /** Stable-content toggle kept for API parity with Compose; unused by this port. */
  enabled?: boolean;
  /** Override container colour (Compose `tintColor`). */
  tintColor?: string;
  /** Override content colour (Compose `contentColor`). */
  contentColor?: string;
  /** When provided the card becomes clickable. */
  onClick?: () => void;
  /** Card body (Compose `content`). */
  children?: ReactNode;
  /** Alias for `children`. */
  content?: ReactNode;
};

/**
 * Card surface — port of `PortLiquidGlassCard` (LiquidGlassCardPort.kt): a
 * rounded Material 3 card with a 16dp content padding, tonal container/content
 * colours and an optional click handler. Liquid-glass blur stays owned by the
 * shell, so this port keeps the stable-content fallback only.
 */
export function LiquidGlassCard({
  className,
  style,
  shape = 24,
  radius,
  enabled: _enabled,
  tintColor,
  contentColor,
  onClick,
  children,
  content,
}: LiquidGlassCardProps) {
  const classes = ["liquid-glass-card"];
  if (onClick) classes.push("is-clickable");
  if (className) classes.push(className);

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

  const handleKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (!onClick) return;
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onClick();
    }
  };

  return (
    <div
      className={classes.join(" ")}
      style={{
        ...(borderRadius ? { borderRadius } : {}),
        ...(tintColor ? { background: tintColor } : {}),
        ...(contentColor ? { color: contentColor } : {}),
        ...style,
      }}
      role={onClick ? "button" : undefined}
      tabIndex={onClick ? 0 : undefined}
      onClick={onClick}
      onKeyDown={onClick ? handleKeyDown : undefined}
    >
      <div className="liquid-glass-card-content">{content ?? children}</div>
    </div>
  );
}

export { LiquidGlassCard as LiquidGlassCardPort };
export { LiquidGlassCard as PortLiquidGlassCard };
