import { Artwork } from "./Artwork";
import { Icon } from "./Icon";
import { useCardDimensions } from "../lib/cards";
import "./ArtistCard.css";

export type ArtistCardProps = {
  name: string;
  seed: string;
  src?: string | null;
  /** Adds the hot ring + flame badge used for the top artists. */
  top?: boolean;
  width?: number;
  onClick?: () => void;
  className?: string;
};

/** Circular artist card — port of `ArtistAvatarCardPort`. */
export function ArtistCard({
  name,
  seed,
  src,
  top = false,
  width,
  onClick,
  className,
}: ArtistCardProps) {
  const dims = useCardDimensions();
  const columnWidth = width ?? (dims.wide ? dims.squareWidth : 100);
  const avatarSize = dims.wide
    ? Math.min(168, Math.max(96, columnWidth * 0.72))
    : 88;

  const classes = ["artist-card"];
  if (top) classes.push("top");
  if (className) classes.push(className);

  return (
    <button
      type="button"
      className={classes.join(" ")}
      style={{ width: columnWidth }}
      onClick={onClick}
    >
      <span className="artist-card-avatar-wrap" style={{ width: avatarSize + 4, height: avatarSize + 4 }}>
        <Artwork
          seed={seed}
          src={src}
          radius="50%"
          icon="person"
          className="artist-card-avatar"
          style={{ width: avatarSize, height: avatarSize }}
        >
          {!src ? (
            <span className="artist-card-initial" aria-hidden="true">
              {name.slice(0, 1).toUpperCase()}
            </span>
          ) : null}
        </Artwork>
        {top ? (
          <span className="artist-card-flame">
            <Icon name="whatshot" size={12} filled />
          </span>
        ) : null}
      </span>
      <span className="artist-card-name clamp-2">{name}</span>
    </button>
  );
}
