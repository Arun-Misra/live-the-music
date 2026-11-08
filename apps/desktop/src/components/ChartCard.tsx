import { Artwork } from "./Artwork";
import { Icon } from "./Icon";
import { useViewportWidth } from "../lib/cards";
import "./ChartCard.css";

export type ChartCardProps = {
  rank: number;
  title: string;
  artist: string;
  seed: string;
  src?: string | null;
  width?: number;
  onClick?: () => void;
  onMenu?: () => void;
  className?: string;
};

/** Ranked chart row — port of `ChartTrackCardPort`. */
export function ChartCard({
  rank,
  title,
  artist,
  seed,
  src,
  width,
  onClick,
  onMenu,
  className,
}: ChartCardProps) {
  const screenWidth = useViewportWidth();
  const cardWidth =
    width ?? (screenWidth >= 1120 ? Math.min(380, Math.max(240, (screenWidth - 62) / 4)) : 288);
  const isTop = rank <= 3;

  const classes = ["chart-card"];
  if (isTop) classes.push("top");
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
      <span className="chart-rank">{String(rank).padStart(2, "0")}</span>
      <Artwork seed={seed} src={src} size="md" radius="12px" icon="trending-up" className="chart-art">
        <span className="chart-play">
          <Icon name="play-arrow" size={14} filled />
        </span>
      </Artwork>
      <span className="chart-text">
        <span className="chart-title truncate">{title}</span>
        <span className="chart-artist truncate">{artist}</span>
      </span>
    </div>
  );
}
