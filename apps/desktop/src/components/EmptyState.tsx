import { Icon, type IconName } from "./Icon";
import "./EmptyState.css";

export type EmptyStateProps = {
  title: string;
  body?: string;
  icon?: IconName;
  primaryLabel?: string;
  onPrimary?: () => void;
  secondaryLabel?: string;
  onSecondary?: () => void;
  /** Fills the remaining height and centres the copy. */
  fill?: boolean;
  className?: string;
};

/** Shared empty / error state — port of `FeedEmptyStatePort`. */
export function EmptyState({
  title,
  body,
  icon = "music-note",
  primaryLabel,
  onPrimary,
  secondaryLabel,
  onSecondary,
  fill = false,
  className,
}: EmptyStateProps) {
  const classes = ["empty-state"];
  if (fill) classes.push("fill");
  if (className) classes.push(className);

  return (
    <div className={classes.join(" ")}>
      <span className="empty-state-icon">
        <Icon name={icon} size={32} filled />
      </span>
      <h3 className="empty-state-title">{title}</h3>
      {body ? <p className="empty-state-body">{body}</p> : null}
      {primaryLabel || secondaryLabel ? (
        <div className="empty-state-actions">
          {primaryLabel ? (
            <button type="button" className="btn btn-filled" onClick={onPrimary}>
              {primaryLabel}
            </button>
          ) : null}
          {secondaryLabel ? (
            <button type="button" className="btn btn-outlined" onClick={onSecondary}>
              {secondaryLabel}
            </button>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
