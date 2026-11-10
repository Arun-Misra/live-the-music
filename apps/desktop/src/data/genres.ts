import { tracks } from "./catalogue";

/**
 * Preview genre breakdown. The Compose screen reads Last.fm tags through
 * `controller.genreStats`; this build derives the same bar list from the
 * bundled catalogue's play counts so the surface stays interactive.
 */

export type GenrePeriod = "overall" | "7day" | "1month" | "1year";

export const GENRE_PERIODS: { value: GenrePeriod; label: string }[] = [
  { value: "overall", label: "Overall" },
  { value: "7day", label: "7 days" },
  { value: "1month", label: "30 days" },
  { value: "1year", label: "1 year" },
];

export type GenreStat = {
  name: string;
  plays: number;
  /** Share of the top genre, 0‥1 — `percentOfTop` in Compose. */
  percentOfTop: number;
};

const PERIOD_BIAS: Record<GenrePeriod, number[]> = {
  overall: [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
  "7day": [1.12, 0.94, 1.05, 1.18, 0.88, 1.02, 0.96, 1.1, 0.92, 0.9, 1.16, 1.04],
  "1month": [1.06, 0.97, 1.02, 1.1, 0.94, 1.01, 0.98, 1.05, 0.96, 0.95, 1.08, 1.02],
  "1year": [0.96, 1.02, 0.99, 0.92, 1.04, 1.0, 1.03, 0.97, 1.05, 1.06, 0.94, 1.01],
};

export function genreStats(period: GenrePeriod): GenreStat[] {
  const totals = new Map<string, number>();
  for (const track of tracks) {
    const genre = track.genre ?? "Other";
    totals.set(genre, (totals.get(genre) ?? 0) + (track.plays ?? 0));
  }

  const bias = PERIOD_BIAS[period];
  const rows = [...totals.entries()]
    .map(([name, plays], index) => ({ name, plays: Math.round(plays * (bias[index % bias.length] ?? 1)) }))
    .sort((a, b) => b.plays - a.plays);

  const top = rows[0]?.plays ?? 1;
  return rows.map((row) => ({ ...row, percentOfTop: row.plays / top }));
}

export function genreTracks(name: string) {
  return tracks.filter((track) => (track.genre ?? "Other") === name);
}
