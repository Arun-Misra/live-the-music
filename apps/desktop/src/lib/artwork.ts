import type { CSSProperties } from "react";
import type { CoverPalette } from "../theme/ThemeProvider";

/** Deterministic 32-bit hash so a seed always yields the same artwork. */
export function hashSeed(seed: string): number {
  let hash = 2166136261;
  for (let i = 0; i < seed.length; i += 1) {
    hash ^= seed.charCodeAt(i);
    hash = Math.imul(hash, 16777619);
  }
  return hash >>> 0;
}

export type CoverColors = {
  from: string;
  via: string;
  to: string;
  accent: string;
  ink: string;
};

/**
 * Placeholder cover art palette. Real artwork URLs are used when a native
 * command supplies one; otherwise the gradient keeps the layout identical to
 * the Compose app, which renders `AsyncImage` over a tonal container.
 */
export function coverColors(seed: string): CoverColors {
  const hash = hashSeed(seed || "lastwave");
  const hue = hash % 360;
  const secondary = (hue + 32 + (hash % 48)) % 360;
  const sat = 46 + (hash % 26);
  const light = 30 + ((hash >> 5) % 14);
  return {
    from: `hsl(${hue} ${sat}% ${light + 14}%)`,
    via: `hsl(${secondary} ${sat - 8}% ${light + 2}%)`,
    to: `hsl(${hue} ${sat + 10}% ${Math.max(14, light - 12)}%)`,
    accent: `hsl(${hue} ${Math.min(88, sat + 24)}% 68%)`,
    ink: `hsl(${hue} 30% 96%)`,
  };
}

export function coverStyle(seed: string): CSSProperties {
  const colors = coverColors(seed);
  return {
    backgroundImage: `linear-gradient(142deg, ${colors.from} 0%, ${colors.via} 48%, ${colors.to} 100%)`,
    color: colors.ink,
  };
}

export function coverPaletteForSeed(seed: string): CoverPalette {
  const colors = coverColors(seed);
  const hash = hashSeed(seed);
  return {
    accentHex: hslToHex(hash % 360, 74, 64),
    dominantHex: hslToHex((hash + 24) % 360, 52, 42),
    darkHex: hslToHex((hash + 12) % 360, 46, 18),
    lightHex: hslToHex((hash + 48) % 360, 58, 82),
  };
}

export function hslToHex(h: number, s: number, l: number): string {
  const hue = (((h % 360) + 360) % 360) / 360;
  const sat = Math.min(100, Math.max(0, s)) / 100;
  const light = Math.min(100, Math.max(0, l)) / 100;
  const q = light < 0.5 ? light * (1 + sat) : light + sat - light * sat;
  const p = 2 * light - q;
  const channel = (tIn: number): number => {
    let t = tIn;
    if (t < 0) t += 1;
    if (t > 1) t -= 1;
    if (t < 1 / 6) return p + (q - p) * 6 * t;
    if (t < 1 / 2) return q;
    if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
    return p;
  };
  const toByte = (v: number) => Math.round(v * 255).toString(16).padStart(2, "0");
  return `#${toByte(channel(hue + 1 / 3))}${toByte(channel(hue))}${toByte(channel(hue - 1 / 3))}`;
}

/** mm:ss for a millisecond duration. */
export function formatTime(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return "0:00";
  const total = Math.floor(ms / 1000);
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  return `${minutes}:${seconds.toString().padStart(2, "0")}`;
}

/** "1 hr 24 min" style duration for shelves and stats. */
export function formatLongDuration(ms: number): string {
  const minutes = Math.round(ms / 60000);
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  if (hours <= 0) return `${rest} min`;
  if (rest === 0) return `${hours} hr`;
  return `${hours} hr ${rest} min`;
}

export function formatCount(value: number): string {
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1).replace(/\.0$/, "")}M`;
  if (value >= 1_000) return `${(value / 1_000).toFixed(1).replace(/\.0$/, "")}K`;
  return `${value}`;
}
