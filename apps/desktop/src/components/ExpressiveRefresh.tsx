import { useEffect, useRef, useState } from "react";
import type { CSSProperties } from "react";
import { Icon } from "./Icon";
import "./ExpressiveRefresh.css";

export type ExpressiveRefreshProps = {
  isRefreshing: boolean;
  onClick?: () => void;
  contentDescription?: string;
  iconSize?: number;
  className?: string;
  style?: CSSProperties;
};

/**
 * Port of `ExpressiveRefreshPort` — a tonal refresh button that spins while
 * work is active and settles back with a bouncy spring when it stops.
 */
export function ExpressiveRefresh({
  isRefreshing,
  onClick,
  contentDescription = "Refresh",
  iconSize = 20,
  className,
  style,
}: ExpressiveRefreshProps) {
  const classes = ["expressive-refresh"];
  if (className) classes.push(className);

  const rotationRef = useRef(0);
  const [rotation, setRotation] = useState(0);
  const rafRef = useRef<number | null>(null);

  useEffect(() => {
    const cancel = () => {
      if (rafRef.current !== null) {
        cancelAnimationFrame(rafRef.current);
        rafRef.current = null;
      }
    };

    if (isRefreshing) {
      const base = rotationRef.current;
      const start = performance.now();
      const tick = (now: number) => {
        const elapsed = now - start;
        const next = base + (elapsed / 900) * 360;
        rotationRef.current = next;
        setRotation(next);
        rafRef.current = requestAnimationFrame(tick);
      };
      rafRef.current = requestAnimationFrame(tick);
      return cancel;
    }

    const from = rotationRef.current;
    const target = (Math.ceil(from / 360) || 1) * 360;
    const start = performance.now();
    const duration = 600;
    const tick = (now: number) => {
      const t = Math.min(1, (now - start) / duration);
      const eased = 1 - Math.pow(1 - t, 3);
      const next = from + (target - from) * eased;
      rotationRef.current = next;
      setRotation(next);
      if (t < 1) {
        rafRef.current = requestAnimationFrame(tick);
      } else {
        rotationRef.current = 0;
        setRotation(0);
      }
    };
    rafRef.current = requestAnimationFrame(tick);
    return cancel;
  }, [isRefreshing]);

  return (
    <button
      type="button"
      className={classes.join(" ")}
      style={style}
      aria-label={contentDescription}
      disabled={isRefreshing}
      onClick={onClick}
    >
      <span
        className="expressive-refresh-icon"
        style={{ transform: `rotate(${rotation}deg)` }}
      >
        <Icon name="refresh" size={iconSize} filled />
      </span>
    </button>
  );
}

export { ExpressiveRefresh as ExpressiveRefreshPort };
