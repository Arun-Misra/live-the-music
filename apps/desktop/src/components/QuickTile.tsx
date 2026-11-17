import { Artwork } from "./Artwork";
import { Icon, type IconName } from "./Icon";
import type { QuickTile as QuickTileData } from "../data/types";
import "./QuickTile.css";

const ICONS: Record<QuickTileData["kind"], IconName> = {
  liked: "favorite",
  "liked-yt": "thumb-up",
  mix: "auto-awesome",
  discover: "explore",
  new: "new-releases",
  playlist: "album",
  recent: "history",
};

export type QuickTileProps = {
  tile: QuickTileData;
  onClick?: () => void;
};

/**
 * Quick-access tile — port of `QuickTileCardPort`: 136px card, gradient icon
 * plate, two-line title and a quiet caption, tinted by tile kind.
 */
export function QuickTile({ tile, onClick }: QuickTileProps) {
  const icon = ICONS[tile.kind];
  const usingArtwork = tile.kind === "playlist" || tile.kind === "recent";

  return (
    <button type="button" className={`quick-tile kind-${tile.kind}`} onClick={onClick}>
      <span className="quick-tile-plate">
        {usingArtwork ? (
          <Artwork
            seed={tile.seed}
            size="hero"
            radius="14px"
            icon={icon}
            className="quick-tile-art"
            style={{ width: "100%", height: "100%" }}
          />
        ) : (
          <Icon name={icon} size={36} filled />
        )}
      </span>
      <span className="quick-tile-text">
        <span className="quick-tile-title clamp-2">{tile.title}</span>
        {tile.subtitle ? <span className="quick-tile-subtitle truncate">{tile.subtitle}</span> : null}
      </span>
    </button>
  );
}
