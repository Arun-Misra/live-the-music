import { useEffect, useState, type CSSProperties, type ReactNode } from "react";
import { Artwork } from "./Artwork";
import { Icon, type IconName } from "./Icon";
import { useCardDimensions, useViewportWidth, featuredCardWidth, communityCardWidth } from "../lib/cards";
import "./FeedCardVariants.css";

/* -------------------------------------------------------------------------- */
/* PortCardTokens                                                              */
/* -------------------------------------------------------------------------- */

export const PORT_CARD_TOKENS = {
  coverHeightRatio: 0.42,
  minCoverHeight: 132,
  maxCoverHeight: 200,
  coverRadius: 4,
  cardGap: 12,
  sectionGap: 16,
  coverTextGap: 8,
  textAreaHeight: 42,
  titleInfoGap: 2,
  titleSize: 14,
  titleLineHeight: 20,
  infoSize: 12,
  infoLineHeight: 16,
} as const;

export function cardCoverHeight(viewportWidth: number): number {
  return Math.min(
    PORT_CARD_TOKENS.maxCoverHeight,
    Math.max(PORT_CARD_TOKENS.minCoverHeight, viewportWidth * PORT_CARD_TOKENS.coverHeightRatio),
  );
}

/* -------------------------------------------------------------------------- */
/* PortCommunitySong                                                          */
/* -------------------------------------------------------------------------- */

export type PortCommunitySong = {
  title: string;
  artist: string;
  artworkUrl?: string | null;
  playCount?: string | null;
};

/* -------------------------------------------------------------------------- */
/* ShelfCard  (PortShelfCard)                                                 */
/* -------------------------------------------------------------------------- */

export type ShelfCardProps = {
  title: string;
  subtitle?: string;
  seed?: string;
  src?: string | null;
  artworkUrl?: string | null;
  icon?: IconName;
  width?: number;
  coverHeight?: number;
  wide?: boolean;
  badge?: ReactNode;
  badgeText?: string;
  onClick?: () => void;
  onLongClick?: () => void;
  className?: string;
};

export function ShelfCard({
  title,
  subtitle,
  seed,
  src,
  artworkUrl,
  icon = "music-note",
  width,
  coverHeight,
  wide = false,
  badge,
  badgeText,
  onClick,
  onLongClick,
  className,
}: ShelfCardProps) {
  const dims = useCardDimensions();
  const resolvedWidth = width ?? dims.squareWidth;
  const resolvedCoverHeight = coverHeight ?? cardCoverHeight(resolvedWidth);
  const resolvedSrc = src ?? artworkUrl ?? null;
  const classes = ["feed-card-shelf"];
  if (wide) classes.push("wide");
  if (className) classes.push(className);

  return (
    <div
      className={classes.join(" ")}
      style={{ width: resolvedWidth }}
      role="button"
      tabIndex={0}
      onClick={onClick}
      onContextMenu={(event) => {
        if (!onLongClick) return;
        event.preventDefault();
        onLongClick();
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onClick?.();
        }
      }}
    >
      <div
        className="feed-card-shelf-art"
        style={{ width: resolvedWidth, height: resolvedCoverHeight, borderRadius: PORT_CARD_TOKENS.coverRadius }}
      >
        <Artwork
          seed={seed ?? title}
          src={resolvedSrc}
          icon={icon}
          radius={`${PORT_CARD_TOKENS.coverRadius}px`}
          style={{ width: "100%", height: "100%" }}
        />
        {badgeText ? <span className="feed-card-shelf-badge">{badgeText}</span> : badge ? <span className="feed-card-shelf-badge">{badge}</span> : null}
      </div>
      <div
        className="feed-card-shelf-text"
        style={{ height: PORT_CARD_TOKENS.textAreaHeight, marginTop: PORT_CARD_TOKENS.coverTextGap }}
      >
        <span className="feed-card-shelf-title">{title}</span>
        {subtitle ? <span className="feed-card-shelf-subtitle">{subtitle}</span> : null}
      </div>
    </div>
  );
}

/* -------------------------------------------------------------------------- */
/* FeaturedCard  (PortFeaturedCard)                                           */
/* -------------------------------------------------------------------------- */

export type FeaturedCardProps = {
  title: string;
  artist: string;
  caption?: string | null;
  art?: unknown;
  width?: number;
  onClick?: () => void;
  onLongClick?: () => void;
  src?: string | null;
  artworkUrl?: string | null;
  onMenu?: () => void;
  onMenuClick?: () => void;
  className?: string;
};

export function FeaturedCard({
  title,
  artist,
  caption,
  width,
  onClick,
  onLongClick,
  src,
  artworkUrl,
  onMenu,
  onMenuClick,
  className,
}: FeaturedCardProps) {
  const screenWidth = useViewportWidth();
  const cardWidth = width ?? featuredCardWidth(screenWidth);
  const resolvedSrc = src ?? artworkUrl ?? null;
  const [ready, setReady] = useState(false);
  useEffect(() => {
    if (resolvedSrc) setReady(true);
    else setReady(false);
  }, [resolvedSrc]);

  const handleMenu = onMenu ?? onMenuClick;
  const classes = ["feed-card-featured"];
  if (className) classes.push(className);

  return (
    <div
      className={classes.join(" ")}
      style={{ width: cardWidth, aspectRatio: "1 / 1", borderRadius: 8 }}
      role="button"
      tabIndex={0}
      onClick={onClick}
      onContextMenu={(event) => {
        if (!onLongClick) return;
        event.preventDefault();
        onLongClick();
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onClick?.();
        }
      }}
    >
      <div className={`feed-card-featured-art ${ready ? "is-ready" : ""}`}>
        <Artwork
          seed={title}
          src={resolvedSrc}
          icon="music-note"
          radius="8px"
          style={{ width: "100%", height: "100%" }}
        />
      </div>
      <div className="feed-card-featured-top-scrim" />
      <div className="feed-card-featured-bottom-scrim" />
      <div className="feed-card-featured-titleblock">
        <span className="feed-card-featured-title">{title}</span>
        <span className="feed-card-featured-artist">{artist}</span>
      </div>
      {handleMenu ? (
        <button
          type="button"
          className="feed-card-featured-menu"
          onClick={(event) => {
            event.stopPropagation();
            handleMenu();
          }}
          aria-label={`More options for ${title}`}
        >
          <Icon name="more-vert" size={23} />
        </button>
      ) : null}
      {caption ? <span className="feed-card-featured-caption">{caption}</span> : null}
    </div>
  );
}

/* -------------------------------------------------------------------------- */
/* PodcastEpisodeCard  (PortPodcastEpisodeCard)                               */
/* -------------------------------------------------------------------------- */

export type PodcastEpisodeCardProps = {
  title: string;
  infoLine?: string;
  src?: string | null;
  artworkUrl?: string | null;
  durationText?: string | null;
  progress?: number;
  progressPercentage?: number;
  width?: number;
  onClick?: () => void;
  onLongClick?: () => void;
  onMenu?: () => void;
  onMenuClick?: () => void;
  className?: string;
};

export function PodcastEpisodeCard({
  title,
  infoLine,
  src,
  artworkUrl,
  durationText,
  progress,
  progressPercentage,
  width,
  onClick,
  onLongClick,
  onMenu,
  onMenuClick,
  className,
}: PodcastEpisodeCardProps) {
  const screenWidth = useViewportWidth();
  const cardWidth = width ?? Math.min(400, Math.max(260, screenWidth * 0.8));
  const resolvedSrc = src ?? artworkUrl ?? null;
  const pct = progress ?? progressPercentage ?? 0;
  const hasProgress = (pct ?? 0) > 0;
  const coverHeight = cardWidth * (9 / 16);
  const handleMenu = onMenu ?? onMenuClick;
  const classes = ["feed-card-podcast-episode"];
  if (className) classes.push(className);

  return (
    <div
      className={classes.join(" ")}
      style={{ width: cardWidth }}
      role="button"
      tabIndex={0}
      onClick={onClick}
      onContextMenu={(event) => {
        if (!onLongClick) return;
        event.preventDefault();
        onLongClick();
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onClick?.();
        }
      }}
    >
      <div
        className="feed-card-podcast-cover"
        style={{ width: cardWidth, height: coverHeight, borderRadius: PORT_CARD_TOKENS.coverRadius, overflow: "hidden" }}
      >
        <Artwork
          seed={title}
          src={resolvedSrc}
          icon="mic"
          radius={`${PORT_CARD_TOKENS.coverRadius}px`}
          style={{ width: "100%", height: "100%" }}
        />
        {durationText ? (
          <span
            className="feed-card-podcast-duration"
            style={{ bottom: hasProgress ? 10 : 8 }}
          >
            {durationText}
          </span>
        ) : null}
        {hasProgress ? (
          <div className="feed-card-podcast-progress-wrap">
            <PodcastProgress progress={pct} />
          </div>
        ) : null}
      </div>
      <div
        className="feed-card-podcast-text"
        style={{ height: PORT_CARD_TOKENS.textAreaHeight, marginTop: PORT_CARD_TOKENS.coverTextGap }}
      >
        <div className="feed-card-podcast-text-row">
          <div className="feed-card-podcast-text-col">
            <span className="feed-card-podcast-title">{title}</span>
            {infoLine ? <span className="feed-card-podcast-info">{infoLine}</span> : null}
          </div>
          {handleMenu ? (
            <button
              type="button"
              className="feed-card-podcast-menu"
              onClick={(event) => {
                event.stopPropagation();
                handleMenu();
              }}
              aria-label={`More options for ${title}`}
            >
              <Icon name="more-vert" size={20} />
            </button>
          ) : null}
        </div>
      </div>
    </div>
  );
}

/* -------------------------------------------------------------------------- */
/* PodcastProgress  (PortPodcastProgress)                                     */
/* -------------------------------------------------------------------------- */

export type PodcastProgressProps = {
  progress: number;
  className?: string;
  style?: CSSProperties;
};

export function PodcastProgress({ progress, className, style }: PodcastProgressProps) {
  const p = Math.min(1, Math.max(0, progress ?? 0));
  const classes = ["feed-card-podcast-progress"];
  if (className) classes.push(className);
  return (
    <div className={classes.join(" ")} style={style}>
      <div className="feed-card-podcast-progress-track" />
      <div className="feed-card-podcast-progress-fill" style={{ width: `${p * 100}%` }} />
    </div>
  );
}

/* -------------------------------------------------------------------------- */
/* CommunityPlaylistCard  (PortCommunityPlaylistCard)                         */
/* -------------------------------------------------------------------------- */

export type CommunityPlaylistCardProps = {
  title: string;
  subtitle: string;
  collageUrls?: string[];
  src?: string | null;
  artworkUrl?: string | null;
  songs?: PortCommunitySong[];
  width?: number;
  tint?: string | null;
  isLoading?: boolean;
  previewFailed?: boolean;
  onClick?: () => void;
  onPlayClick?: () => void;
  onSongClick?: (song: PortCommunitySong) => void;
  onSongMenuClick?: (song: PortCommunitySong) => void;
  className?: string;
};

function CommunityCollage({ urls, fallbackUrl, width }: { urls: string[]; fallbackUrl: string | null; width: number }) {
  const covers = Array.from(new Set(urls.filter((u) => u && u.trim()))).slice(0, 4);
  const tiles: (string | null)[] = Array.from({ length: 4 }, (_, i) => covers[i] ?? fallbackUrl);
  return (
    <div
      className="feed-card-community-collage"
      style={{ width, aspectRatio: "1 / 1", borderRadius: PORT_CARD_TOKENS.coverRadius, overflow: "hidden" }}
    >
      <div style={{ display: "flex", flexDirection: "column", height: "100%" }}>
        {[0, 1].map((row) => (
          <div key={row} style={{ display: "flex", flex: 1 }}>
            {[0, 1].map((col) => (
              <Artwork
                key={col}
                seed={`collage-${row}-${col}`}
                src={tiles[row * 2 + col]}
                icon="queue-music"
                radius={`${PORT_CARD_TOKENS.coverRadius}px`}
                style={{ flex: 1, height: "100%" }}
              />
            ))}
          </div>
        ))}
      </div>
    </div>
  );
}

function CommunitySongRow({
  song,
  height,
  onClick,
  onMenu,
}: {
  song: PortCommunitySong;
  height: number;
  onClick?: () => void;
  onMenu?: () => void;
}) {
  return (
    <div
      className="feed-card-community-song-row"
      style={{ height }}
      role="button"
      tabIndex={0}
      onClick={onClick}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onClick?.();
        }
      }}
    >
      <Artwork
        seed={song.title}
        src={song.artworkUrl ?? null}
        icon="music-note"
        radius={`${PORT_CARD_TOKENS.coverRadius}px`}
        style={{ width: 44, height: 44 }}
      />
      <div className="feed-card-community-song-meta">
        <span className="feed-card-community-song-title">{song.title}</span>
        <span className="feed-card-community-song-sub">
          {[song.artist, song.playCount].filter((v) => v && String(v).trim()).join(" • ")}
        </span>
      </div>
      {onMenu ? (
        <button
          type="button"
          className="feed-card-community-song-menu"
          onClick={(event) => {
            event.stopPropagation();
            onMenu();
          }}
          aria-label={`More options for ${song.title}`}
        >
          <Icon name="more-vert" size={20} />
        </button>
      ) : null}
    </div>
  );
}

function CommunityLoadingRow({ height }: { height: number }) {
  return (
    <div className="feed-card-community-loading-row" style={{ height }}>
      <div className="feed-card-community-loading-thumb" />
      <div className="feed-card-community-loading-meta">
        <div className="feed-card-community-loading-line" style={{ width: "80%" }} />
        <div className="feed-card-community-loading-line" style={{ width: "60%" }} />
      </div>
    </div>
  );
}

export function CommunityPlaylistCard({
  title,
  subtitle,
  collageUrls = [],
  src,
  artworkUrl,
  songs = [],
  width,
  tint,
  isLoading = false,
  previewFailed = false,
  onClick,
  onPlayClick,
  onSongClick,
  onSongMenuClick,
  className,
}: CommunityPlaylistCardProps) {
  const screenWidth = useViewportWidth();
  const cardWidth = width ?? communityCardWidth(screenWidth);
  const fallbackUrl = src ?? artworkUrl ?? null;
  const fontScale = 1;
  const rowHeight = 56 * fontScale;
  const classes = ["feed-card-community"];
  if (className) classes.push(className);

  const containerStyle: CSSProperties = {
    width: cardWidth,
    borderRadius: 12,
    border: "0.5px solid color-mix(in oklab, var(--md-on-surface) 9%, transparent)",
  };
  if (tint) {
    containerStyle.background = `color-mix(in oklab, ${tint} 38%, var(--md-surface-container-high))`;
  }

  return (
    <div className={classes.join(" ")} style={containerStyle}>
      <div
        className="feed-card-community-body"
        style={{ padding: 14, background: "linear-gradient(135deg, color-mix(in oklab, var(--md-on-surface) 3.5%, transparent), transparent)" }}
      >
        <div style={{ display: "flex", justifyContent: "center" }} onClick={onClick} role="button" tabIndex={0}>
          <CommunityCollage urls={collageUrls} fallbackUrl={fallbackUrl} width={cardWidth} />
        </div>
        <div style={{ height: 14 }} />
        <div
          className="feed-card-community-title-row"
          style={{ height: 48 * fontScale, display: "flex", alignItems: "center" }}
        >
          <span
            className="feed-card-community-title"
            style={{ flex: 1, cursor: "pointer" }}
            onClick={onClick}
          >
            {title}
          </span>
          <div style={{ width: 8 }} />
          <button
            type="button"
            className="feed-card-community-play"
            style={{
              width: 48,
              height: 48,
              borderRadius: "50%",
              background: "color-mix(in oklab, var(--md-on-surface) 10%, transparent)",
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
            }}
            onClick={(event) => {
              event.stopPropagation();
              onPlayClick?.();
            }}
            aria-label={`Play playlist ${title}`}
          >
            <Icon name="play-arrow" size={27} />
          </button>
        </div>
        <div
          className="feed-card-community-subtitle"
          style={{ height: 22 * fontScale, cursor: "pointer" }}
          onClick={onClick}
        >
          {subtitle}
        </div>
        <div style={{ height: 12 }} />
        <div
          className="feed-card-community-songs"
          style={{ height: rowHeight * 3 + 12, display: "flex", flexDirection: "column", gap: 6 }}
        >
          {isLoading
            ? Array.from({ length: 3 }).map((_, i) => <CommunityLoadingRow key={i} height={rowHeight} />)
            : !previewFailed
              ? [0, 1, 2].map((index) => {
                  const song = songs[index];
                  if (!song) return <div key={index} style={{ height: rowHeight }} />;
                  return (
                    <CommunitySongRow
                      key={index}
                      song={song}
                      height={rowHeight}
                      onClick={() => onSongClick?.(song)}
                      onMenu={onSongMenuClick ? () => onSongMenuClick(song) : undefined}
                    />
                  );
                })
              : null}
        </div>
      </div>
    </div>
  );
}

/* -------------------------------------------------------------------------- */
/* Compatibility aliases for the Compose names.                                */
/* -------------------------------------------------------------------------- */

export const PortShelfCard = ShelfCard;
export const PortFeaturedCard = FeaturedCard;
export const PortPodcastEpisodeCard = PodcastEpisodeCard;
export const PortCommunityPlaylistCard = CommunityPlaylistCard;
export const PortPodcastProgress = PodcastProgress;

export type PortShelfCardProps = ShelfCardProps;
export type PortFeaturedCardProps = FeaturedCardProps;
export type PortPodcastEpisodeCardProps = PodcastEpisodeCardProps;
export type PortCommunityPlaylistCardProps = CommunityPlaylistCardProps;
export type PortPodcastProgressProps = PodcastProgressProps;
export type PortCommunitySongProps = PortCommunitySong;
