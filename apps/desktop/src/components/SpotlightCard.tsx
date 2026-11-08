import { Artwork } from "./Artwork";
import { Icon } from "./Icon";
import "./SpotlightCard.css";

export type SpotlightCardProps = {
  artist: string;
  seed: string;
  src?: string | null;
  topTrackTitle?: string;
  label?: string;
  onOpenArtist?: () => void;
  onPlayRadio?: () => void;
  className?: string;
};

/**
 * Artist spotlight hero — port of `SpotlightHeroCardPort`: tonal gradient
 * sheet, eyebrow badge, circular portrait, and paired radio / profile actions.
 */
export function SpotlightCard({
  artist,
  seed,
  src,
  topTrackTitle,
  label = "Artist spotlight",
  onOpenArtist,
  onPlayRadio,
  className,
}: SpotlightCardProps) {
  const classes = ["spotlight-card"];
  if (className) classes.push(className);

  return (
    <section className={classes.join(" ")}>
      <Artwork
        seed={seed}
        src={src}
        radius="0"
        icon="person"
        className="spotlight-backdrop"
        style={{ position: "absolute", inset: 0, width: "100%", height: "100%" }}
      />
      <div className="spotlight-gradient" />
      <div className="spotlight-body">
        <span className="spotlight-eyebrow">
          <Icon name="auto-awesome" size={12} filled />
          {label}
        </span>
        <div className="spotlight-identity">
          <Artwork
            seed={seed}
            src={src}
            radius="50%"
            icon="person"
            className="spotlight-avatar"
            style={{ width: 76, height: 76 }}
          >
            {!src ? (
              <span className="spotlight-initial" aria-hidden="true">
                {artist.slice(0, 1).toUpperCase()}
              </span>
            ) : null}
          </Artwork>
          <div className="spotlight-meta">
            <h3 className="spotlight-name truncate">{artist}</h3>
            {topTrackTitle ? (
              <span className="spotlight-track">
                <Icon name="music-note" size={14} />
                <span className="truncate">{topTrackTitle}</span>
              </span>
            ) : null}
          </div>
        </div>
        <div className="spotlight-actions">
          <button type="button" className="btn btn-filled spotlight-primary" onClick={onPlayRadio}>
            <Icon name="play-arrow" size={18} filled />
            Artist radio
          </button>
          <button type="button" className="spotlight-secondary" onClick={onOpenArtist}>
            View artist
          </button>
        </div>
      </div>
    </section>
  );
}
