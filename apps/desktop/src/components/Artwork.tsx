import type { CSSProperties, ReactNode } from "react";
import { useId } from "react";
import { coverColors } from "../lib/artwork";
import { Icon, type IconName } from "./Icon";
import { PlayingBars } from "./PlayingBars";
import "./Artwork.css";

type ArtworkSize = "xs" | "sm" | "md" | "lg" | "xl" | "hero";

const RADIUS: Record<ArtworkSize, string> = {
  xs: "8px",
  sm: "12px",
  md: "16px",
  lg: "18px",
  xl: "24px",
  hero: "28px",
};

export type ArtworkProps = {
  /** Stable seed used to derive the placeholder gradient. */
  seed: string;
  /** Real artwork when a native command supplies a URL. */
  src?: string | null;
  alt?: string;
  size?: ArtworkSize;
  /** Overrides the size-derived corner radius (e.g. circular artist avatars). */
  radius?: string;
  /** Fallback glyph shown when neither artwork nor gradient should show. */
  icon?: IconName;
  badge?: ReactNode;
  /** Dims the tile and shows the equalizer used on now-playing artwork. */
  playing?: boolean;
  dimmed?: boolean;
  className?: string;
  style?: CSSProperties;
  children?: ReactNode;
};

/**
 * Cover art tile. Mirrors `ArtworkTilePort`/`ArtworkImagePort`: a crop-filled
 * image over a tonal container, with the Material music-note fallback. The
 * desktop port has no artwork provider, so the deterministic gradient stands in
 * for the unresolved tonal placeholder.
 */
export function Artwork({
  seed,
  src,
  alt = "",
  size = "md",
  radius,
  icon = "music-note",
  badge,
  playing = false,
  dimmed = false,
  className,
  style,
  children,
}: ArtworkProps) {
  const gradientId = useId().replace(/[:]/g, "");
  const colors = coverColors(seed);
  const classes = ["artwork", `artwork-${size}`];
  if (dimmed) classes.push("is-dimmed");
  if (className) classes.push(className);

  const coverVars = {
    "--cover-from": colors.from,
    "--cover-via": colors.via,
    "--cover-to": colors.to,
  } as CSSProperties;

  return (
    <div
      className={classes.join(" ")}
      style={{ borderRadius: radius ?? RADIUS[size], ...coverVars, ...style }}
    >
      {src ? (
        <img className="artwork-image" src={src} alt={alt} loading="lazy" draggable={false} />
      ) : (
        <>
          <span className="artwork-gradient" aria-hidden="true" />
          <svg className="artwork-grain" aria-hidden="true" width="100%" height="100%">
            <filter id={`grain-${gradientId}`}>
              <feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves="3" stitchTiles="stitch" />
              <feColorMatrix type="saturate" values="0" />
            </filter>
            <rect width="100%" height="100%" filter={`url(#grain-${gradientId})`} opacity="0.16" />
          </svg>
          {!children && !badge && !playing ? (
            <span className="artwork-fallback" style={{ color: colors.ink }} aria-hidden="true">
              <Icon name={icon} size={22} />
            </span>
          ) : null}
        </>
      )}
      {badge ? <span className="artwork-badge">{badge}</span> : null}
      {playing ? (
        <span className="artwork-playing">
          <PlayingBars />
        </span>
      ) : null}
      {children}
    </div>
  );
}
