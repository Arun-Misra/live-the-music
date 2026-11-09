import type { ReactNode } from "react";
import { Artwork } from "./Artwork";
import { Icon, type IconName } from "./Icon";
import "./ExpressiveHeader.css";

export type ExpressiveHeaderProps = {
  title: string;
  subtitle?: string;
  onBack?: () => void;
  actions?: ReactNode;
  /** Renders the header without the rounded glass container. */
  transparent?: boolean;
  className?: string;
};

/**
 * Top chrome shared by Feed, Stats and Playlists — port of
 * `ExpressiveHeaderPort`. Only the bottom corners are rounded so the header
 * sits flush against the window edge, like the Compose glass chrome.
 */
export function ExpressiveHeader({
  title,
  subtitle,
  onBack,
  actions,
  transparent = false,
  className,
}: ExpressiveHeaderProps) {
  const classes = ["expressive-header"];
  if (onBack) classes.push("with-back");
  if (transparent) classes.push("transparent");
  if (className) classes.push(className);

  return (
    <header className={classes.join(" ")}>
      <div className="expressive-header-row">
        {onBack ? (
          <button type="button" className="icon-btn filled-tonal header-back" aria-label="Back" onClick={onBack}>
            <Icon name="arrow-back" size={20} filled />
          </button>
        ) : null}
        <div className="expressive-header-text">
          <h1 className="expressive-header-title truncate">{title}</h1>
          {subtitle ? <p className="expressive-header-subtitle clamp-2">{subtitle}</p> : null}
        </div>
        {actions ? <div className="expressive-header-actions">{actions}</div> : null}
      </div>
    </header>
  );
}

export type HeaderActionProps = {
  icon: IconName;
  label: string;
  onClick?: () => void;
  active?: boolean;
  children?: ReactNode;
};

/** Trailing tonal icon button — port of `HeaderActionIconPort`. */
export function HeaderAction({ icon, label, onClick, active = false, children }: HeaderActionProps) {
  return (
    <button
      type="button"
      className={active ? "header-action active" : "header-action"}
      aria-label={label}
      title={label}
      onClick={onClick}
    >
      {children ?? <Icon name={icon} size={20} filled />}
    </button>
  );
}

export type ProfileAvatarProps = {
  seed?: string;
  src?: string | null;
  size?: number;
  label?: string;
  onClick?: () => void;
};

/** 1px primary ring + 2px gap + tonal fill, port of `ProfileAvatarPort`. */
export function ProfileAvatar({
  seed = "listener-profile",
  src,
  size = 38,
  label = "Open account",
  onClick,
}: ProfileAvatarProps) {
  return (
    <button
      type="button"
      className="profile-avatar"
      style={{ width: size, height: size }}
      aria-label={label}
      onClick={onClick}
    >
      <Artwork
        seed={seed}
        src={src}
        radius="50%"
        icon="account-circle"
        style={{ width: size - 6, height: size - 6 }}
      />
    </button>
  );
}
