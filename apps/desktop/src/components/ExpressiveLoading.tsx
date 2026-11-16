import type { CSSProperties } from "react";
import "./ExpressiveLoading.css";

export type ExpressiveLoadingProps = {
  message?: string | null;
  className?: string;
  style?: CSSProperties;
};

/**
 * Port of `ExpressiveLoadingPort` — a breathing, gently tilting tonal loader
 * with an indeterminate spinner and an optional caption.
 */
export function ExpressiveLoading({ message, className, style }: ExpressiveLoadingProps) {
  const classes = ["expressive-loading"];
  if (className) classes.push(className);

  return (
    <div className={classes.join(" ")} style={style} role="status" aria-live="polite">
      <div className="expressive-loading-turn">
        <div className="expressive-loading-breathe expressive-loading-surface">
          <span className="expressive-loading-spinner" aria-hidden="true" />
        </div>
      </div>
      {message ? <p className="expressive-loading-message">{message}</p> : null}
    </div>
  );
}

export { ExpressiveLoading as ExpressiveLoadingPort };
