import type { CSSProperties } from "react";
import { Icon } from "./Icon";
import "./ExpressiveShuffle.css";

export type ExpressiveShuffleProps = {
  onClick?: () => void;
  contentDescription: string;
  className?: string;
  style?: CSSProperties;
};

/**
 * Port of `ExpressiveShufflePort` — a 38dp filled circular shuffle action
 * with a bouncy press.
 */
export function ExpressiveShuffle({
  onClick,
  contentDescription,
  className,
  style,
}: ExpressiveShuffleProps) {
  const classes = ["expressive-shuffle"];
  if (className) classes.push(className);

  return (
    <button
      type="button"
      className={classes.join(" ")}
      style={style}
      aria-label={contentDescription}
      onClick={() => {
        try {
          navigator.vibrate?.(10);
        } catch {
          /* ignore */
        }
        onClick?.();
      }}
    >
      <Icon name="shuffle" size={18} filled />
    </button>
  );
}

export { ExpressiveShuffle as ExpressiveShufflePort };
