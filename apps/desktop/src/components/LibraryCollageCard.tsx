import { Artwork } from "./Artwork";
import type { IconName } from "./Icon";
import "./LibraryCollageCard.css";

export type LibraryCollageCardProps = {
  title: string;
  subtitle: string;
  seed: string;
  icon?: IconName;
  onClick?: () => void;
  onMenu?: () => void;
};

/**
 * Collage-style playlist card used by the desktop home "From your library"
 * shelf: a tall leading tile plus two stacked tiles, like YouTube Music's
 * saved-playlist artwork mosaics.
 */
export function LibraryCollageCard({ title, subtitle, seed, icon, onClick, onMenu }: LibraryCollageCardProps) {
  return (
    <div className="library-collage-card" role="button" tabIndex={0} onClick={onClick}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onClick?.();
        }
      }}
      onContextMenu={(event) => {
        if (!onMenu) return;
        event.preventDefault();
        onMenu();
      }}
    >
      <div className="library-collage-art">
        <Artwork seed={seed} icon={icon} radius="12px" style={{ width: "100%", height: "100%" }} />
        <span className="library-collage-split top">
          <Artwork seed={`${seed}-b`} radius="8px" style={{ width: "100%", height: "100%" }} />
        </span>
        <span className="library-collage-split bottom">
          <Artwork seed={`${seed}-c`} radius="8px" style={{ width: "100%", height: "100%" }} />
        </span>
      </div>
      <span className="library-collage-title truncate">{title}</span>
      <span className="library-collage-sub truncate">{subtitle}</span>
    </div>
  );
}
