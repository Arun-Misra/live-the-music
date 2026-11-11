import { tracks } from "./catalogue";
import type { Track } from "./types";

/**
 * Preview mood mosaic. The Compose screen loads `controller.moodGroups` from the
 * catalogue; this build ships a fixed palette of moods plus generated shelves so
 * the route stays interactive.
 */

export type MoodTile = {
  key: string;
  label: string;
  /** Gradient stops for the tile face. */
  from: string;
  to: string;
  /** Thin accent bar drawn down the leading edge. */
  accent: string;
};

export const moodTiles: MoodTile[] = [
  { key: "chill", label: "Chill", from: "#2f5f6b", to: "#123039", accent: "#7fd3d8" },
  { key: "focus", label: "Deep focus", from: "#33453f", to: "#131f1c", accent: "#9ad3ae" },
  { key: "energy", label: "Energy", from: "#6b3a2c", to: "#2a1512", accent: "#ffb27a" },
  { key: "late-night", label: "Late night", from: "#3a3566", to: "#171331", accent: "#a79bff" },
  { key: "heartbreak", label: "Heartbreak", from: "#5c2b3f", to: "#25111a", accent: "#f08aab" },
  { key: "sunrise", label: "Sunrise", from: "#6d5a24", to: "#2a230d", accent: "#f6dd7c" },
  { key: "rainy", label: "Rainy day", from: "#2c4a5e", to: "#111e28", accent: "#8fc4e8" },
  { key: "drive", label: "Night drive", from: "#3f2b52", to: "#180f22", accent: "#c79bff" },
];

export type MoodShelf = {
  title: string;
  tracks: Track[];
};

export function moodCategory(key: string): { title: string; shelves: MoodShelf[] } | null {
  const tile = moodTiles.find((entry) => entry.key === key);
  if (!tile) return null;
  const offset = moodTiles.indexOf(tile) * 3;
  const pick = (start: number, count: number) =>
    Array.from({ length: count }, (_, index) => tracks[(start + index) % tracks.length]).filter(
      (track): track is Track => Boolean(track),
    );

  return {
    title: `${tile.label} right now`,
    shelves: [
      { title: "Made for this mood", tracks: pick(offset, 4) },
      { title: "Keep it going", tracks: pick(offset + 11, 4) },
    ],
  };
}
