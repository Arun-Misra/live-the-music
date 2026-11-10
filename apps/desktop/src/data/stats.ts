import { albums, artists, getTrack } from "./catalogue";

/**
 * Preview listening statistics. The Compose app derives these from the local
 * play history and (optionally) Last.fm; this build ships a fixed snapshot so
 * the Stats surface is fully navigable without the native history store.
 */

export type StatsMode =
  | "recent"
  | "most-played"
  | "last-7"
  | "last-30"
  | "top-artists"
  | "top-albums";

export type StatsTrackRow = {
  kind: "track";
  trackId: string;
  plays: number;
  badge?: string;
  atMs?: number;
};

export type StatsRow =
  | { kind: "date"; label: string }
  | StatsTrackRow
  | { kind: "artist"; artistId: string; plays: number }
  | { kind: "album"; albumId: string; plays: number };

export const STATS_MODES: { mode: StatsMode; label: string; icon: "date-range" | "trending-up" | "calendar-month" | "person" | "album" }[] = [
  { mode: "recent", label: "Recent", icon: "date-range" },
  { mode: "most-played", label: "Most Played", icon: "trending-up" },
  { mode: "last-7", label: "Last 7 Days", icon: "calendar-month" },
  { mode: "last-30", label: "Last 30 Days", icon: "calendar-month" },
  { mode: "top-artists", label: "Top Artists", icon: "person" },
  { mode: "top-albums", label: "Top Albums", icon: "album" },
];

export const statsCaption: Record<StatsMode, string> = {
  recent: "RECENT",
  "most-played": "MOST PLAYED",
  "last-7": "LAST 7 DAYS",
  "last-30": "LAST 30 DAYS",
  "top-artists": "TOP ARTISTS",
  "top-albums": "TOP ALBUMS",
};

const now = Date.now();
const hour = 3_600_000;
const day = 24 * hour;

type Play = { trackId: string; atMs: number };

const history: Play[] = [
  { trackId: "t22", atMs: now - hour * 0.3 },
  { trackId: "t31", atMs: now - hour * 0.9 },
  { trackId: "t7", atMs: now - hour * 2.1 },
  { trackId: "t34", atMs: now - hour * 3.4 },
  { trackId: "t1", atMs: now - day - hour * 2 },
  { trackId: "t25", atMs: now - day - hour * 5 },
  { trackId: "t16", atMs: now - day - hour * 9 },
  { trackId: "t4", atMs: now - day * 2 - hour },
  { trackId: "t10", atMs: now - day * 2 - hour * 4 },
  { trackId: "t28", atMs: now - day * 3 - hour * 2 },
  { trackId: "t19", atMs: now - day * 4 - hour * 6 },
  { trackId: "t35", atMs: now - day * 5 - hour * 3 },
];

const plays: Record<string, number> = {
  t22: 34,
  t1: 28,
  t7: 24,
  t31: 21,
  t34: 19,
  t25: 17,
  t16: 15,
  t4: 14,
  t10: 12,
  t28: 11,
  t19: 9,
  t35: 8,
  t2: 7,
  t12: 6,
  t27: 5,
};

const artistPlays = [312, 268, 214, 190, 168, 142];
const albumPlays = [96, 84, 77, 69, 54, 48];

export const statsSummary = {
  scrobbles: 4_612,
  trackCount: 486,
  artistCount: 173,
  albumCount: 214,
  listeningMs: (4 * 24 * 60 + 6 * 60 + 12) * 60_000,
  sourceLabel: "This device",
};

function dateLabel(atMs: number): string {
  const today = new Date();
  const target = new Date(atMs);
  const startOfToday = new Date(today.getFullYear(), today.getMonth(), today.getDate()).getTime();
  const startOfTarget = new Date(target.getFullYear(), target.getMonth(), target.getDate()).getTime();
  const delta = Math.round((startOfToday - startOfTarget) / day);
  if (delta <= 0) return "Today";
  if (delta === 1) return "Yesterday";
  if (delta < 7) return "Earlier this week";
  return "Earlier this month";
}

function recentRows(): StatsRow[] {
  const rows: StatsRow[] = [];
  let lastLabel = "";
  for (const play of history) {
    if (!getTrack(play.trackId)) continue;
    const label = dateLabel(play.atMs);
    if (label !== lastLabel) {
      rows.push({ kind: "date", label });
      lastLabel = label;
    }
    rows.push({ kind: "track", trackId: play.trackId, plays: plays[play.trackId] ?? 1, atMs: play.atMs });
  }
  return rows;
}

function rankedTrackRows(limit: number): StatsRow[] {
  return Object.entries(plays)
    .filter(([id]) => getTrack(id))
    .sort(([, a], [, b]) => b - a)
    .slice(0, limit)
    .map(([trackId, count]) => ({
      kind: "track" as const,
      trackId,
      plays: count,
      badge: `${count} plays`,
    }));
}

export function statsRows(mode: StatsMode): StatsRow[] {
  switch (mode) {
    case "recent":
      return recentRows();
    case "most-played":
      return rankedTrackRows(12);
    case "last-7":
      return rankedTrackRows(10);
    case "last-30":
      return rankedTrackRows(14);
    case "top-artists":
      return artists.slice(0, 6).map((artist, index) => ({
        kind: "artist" as const,
        artistId: artist.id,
        plays: artistPlays[index] ?? 60 - index * 8,
      }));
    case "top-albums":
      return albums.slice(0, 6).map((album, index) => ({
        kind: "album" as const,
        albumId: album.id,
        plays: albumPlays[index] ?? 40 - index * 5,
      }));
  }
}

export function formatListeningTime(ms: number): string {
  if (ms <= 0) return "—";
  const totalMinutes = Math.floor(ms / 60_000);
  const days = Math.floor(totalMinutes / (60 * 24));
  const hours = Math.floor(totalMinutes / 60) % 24;
  const minutes = totalMinutes % 60;
  if (days > 0) return `${days}d ${hours}h ${minutes}m`;
  if (hours > 0) return `${hours}h ${minutes}m`;
  return `${minutes}m`;
}

export function formatStatsCount(value: number): string {
  if (value <= 0) return "—";
  return value.toLocaleString();
}
