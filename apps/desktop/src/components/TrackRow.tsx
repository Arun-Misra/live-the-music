import type { ReactNode } from "react";
import { Artwork } from "./Artwork";
import { Icon } from "./Icon";
import { MenuButton, type MenuItem } from "./Menu";
import { PlayingBars } from "./PlayingBars";
import "./TrackRow.css";

export type TrackRowProps = {
  title: string;
  subtitle?: string;
  seed: string;
  src?: string | null;
  /** Replaces the artwork with a numeric position. */
  index?: number;
  /** Highlights the row and tints the title with the primary role. */
  active?: boolean;
  /** Shows the equalizer over the artwork. */
  playing?: boolean;
  badge?: ReactNode;
  durationLabel?: string;
  menuItems?: MenuItem[];
  trailing?: ReactNode;
  showArt?: boolean;
  /** Two-line title area for shelves; single line for dense lists. */
  multiline?: boolean;
  onClick?: () => void;
  onMenu?: () => void;
  className?: string;
};

/**
 * Compact track row — port of the `QuickPicksRows` / search-result row: 48px
 * artwork, bold title, muted artist line, quiet overflow menu.
 */
export function TrackRow({
  title,
  subtitle,
  seed,
  src,
  index,
  active = false,
  playing = false,
  badge,
  durationLabel,
  menuItems,
  trailing,
  showArt = true,
  multiline = false,
  onClick,
  onMenu,
  className,
}: TrackRowProps) {
  const classes = ["track-row"];
  if (active) classes.push("active");
  if (className) classes.push(className);

  return (
    <div
      className={classes.join(" ")}
      role="button"
      tabIndex={0}
      onClick={onClick}
      onContextMenu={(event) => {
        if (!onMenu) return;
        event.preventDefault();
        onMenu();
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onClick?.();
        }
      }}
    >
      {index !== undefined ? (
        <span className={playing ? "track-row-index playing" : "track-row-index"}>
          {playing ? <PlayingBars /> : String(index).padStart(2, "0")}
        </span>
      ) : null}
      {showArt ? (
        <Artwork
          seed={seed}
          src={src}
          size="sm"
          radius="12px"
          icon="music-note"
          playing={playing}
          className="track-row-art"
        />
      ) : null}
      <div className="track-row-text">
        <span className="track-row-title">
          <span className={multiline ? "clamp-2" : "truncate"}>{title}</span>
          {badge}
        </span>
        {subtitle ? <span className="track-row-subtitle truncate">{subtitle}</span> : null}
      </div>
      {durationLabel ? <span className="track-row-duration">{durationLabel}</span> : null}
      {trailing ?? null}
      {menuItems && menuItems.length > 0 ? (
        <MenuButton
          items={menuItems}
          size="small"
          className="track-row-menu"
          label={`More options for ${title}`}
        />
      ) : null}
      {onMenu && !menuItems ? (
        <button
          type="button"
          className="icon-btn small track-row-menu"
          aria-label={`More options for ${title}`}
          onClick={(event) => {
            event.stopPropagation();
            onMenu();
          }}
        >
          <Icon name="more-vert" size={18} />
        </button>
      ) : null}
    </div>
  );
}
