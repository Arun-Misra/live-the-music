import type { ReactNode } from "react";
import { Artwork } from "./Artwork";
import { Icon, type IconName } from "./Icon";
import { CARD_TOKENS, useCardDimensions } from "../lib/cards";
import "./MediaCard.css";

export type MediaCardProps = {
  title: string;
  subtitle?: string;
  seed: string;
  src?: string | null;
  icon?: IconName;
  badge?: ReactNode;
  /** Fixed width override; defaults to the responsive shelf card width. */
  width?: number;
  playing?: boolean;
  onClick?: () => void;
  /** Right-click / long-press affordance. */
  onMenu?: () => void;
  className?: string;
  /** Circular art, used for artist shelves. */
  round?: boolean;
};

/**
 * Square shelf card — port of `FeedMediaCardPort`. Artwork with optional badge,
 * a one-line title and a quiet subtitle, with a hover play affordance.
 */
export function MediaCard({
  title,
  subtitle,
  seed,
  src,
  icon = "music-note",
  badge,
  width,
  playing = false,
  onClick,
  onMenu,
  className,
  round = false,
}: MediaCardProps) {
  const dims = useCardDimensions();
  const cardWidth = width ?? dims.squareWidth;
  const classes = ["media-card"];
  if (className) classes.push(className);

  return (
    <div
      className={classes.join(" ")}
      style={{ width: cardWidth }}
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
      <Artwork
        seed={seed}
        src={src}
        size={round ? "hero" : "lg"}
        radius={round ? "50%" : `${CARD_TOKENS.coverRadius}px`}
        icon={icon}
        badge={badge}
        playing={playing}
        className="media-card-art"
        style={{ width: cardWidth, height: cardWidth }}
      >
        {!playing ? (
          <span className="media-card-play">
            <Icon name="play-arrow" size={22} filled />
          </span>
        ) : null}
      </Artwork>
      <div className="media-card-text">
        <span className="media-card-title">{title}</span>
        {subtitle ? <span className="media-card-subtitle">{subtitle}</span> : null}
      </div>
    </div>
  );
}
