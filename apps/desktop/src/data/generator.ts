import { tracks } from "./catalogue";
import type { Track } from "./types";

/**
 * Preview playlist generator. The Compose screen asks `PortApp.generate` for a
 * mix; this build derives the same preview locally from the bundled catalogue so
 * every mode stays testable without backend calls.
 */

export type GeneratorModeId =
  | "top-tracks"
  | "recently-played"
  | "similar-tracks"
  | "similar-artists"
  | "genre-tag"
  | "personal-mix"
  | "recommendations"
  | "never-heard"
  | "your-library";

export type GeneratorMode = {
  id: GeneratorModeId;
  title: string;
  description: string;
};

export const generatorModes: GeneratorMode[] = [
  { id: "top-tracks", title: "Top tracks", description: "Build a mix from your most-played music." },
  {
    id: "recently-played",
    title: "Recently played",
    description: "Continue exploring the sounds you've played lately.",
  },
  {
    id: "similar-tracks",
    title: "Similar tracks",
    description: "Start with a track and discover related music.",
  },
  {
    id: "similar-artists",
    title: "Similar artists",
    description: "Choose an artist and explore their musical neighbourhood.",
  },
  { id: "genre-tag", title: "By genre or tag", description: "Describe a sound, genre or feeling." },
  {
    id: "personal-mix",
    title: "Personal mix",
    description: "A balanced session shaped around your taste.",
  },
  {
    id: "recommendations",
    title: "Recommendations",
    description: "A focused set of recommendations.",
  },
  {
    id: "never-heard",
    title: "Never heard",
    description: "Find music outside your listening history.",
  },
  { id: "your-library", title: "Your library", description: "Build from music already in your collection." },
];

export const generatorPeriods = ["Overall", "Last year", "6 months", "Month", "Week"];

export const generatorTags = ["Electronic", "Indie", "Jazz", "Ambient", "Hip-hop"];

const plays = (track: Track) => track.plays ?? 0;
const contains = (value: string | undefined, needle: string) =>
  Boolean(value && needle && value.toLowerCase().includes(needle.toLowerCase()));

export function generatePreview({
  mode,
  tag,
  seed,
  count,
}: {
  mode: GeneratorModeId;
  tag: string;
  seed: string;
  count: number;
}): Track[] {
  let pool: Track[];

  switch (mode) {
    case "top-tracks":
      pool = [...tracks].sort((a, b) => plays(b) - plays(a));
      break;
    case "recently-played":
      pool = [...tracks].sort((a, b) => (b.year ?? 0) - (a.year ?? 0));
      break;
    case "similar-tracks":
    case "similar-artists": {
      const needle = seed.trim();
      const matched = tracks.filter((track) => contains(track.title, needle) || contains(track.artist, needle));
      pool = matched.length > 0 ? matched : [...tracks].sort((a, b) => plays(b) - plays(a));
      break;
    }
    case "genre-tag": {
      const needle = tag.trim();
      const matched = tracks.filter((track) => contains(track.genre, needle) || contains(track.title, needle));
      pool = matched.length > 0 ? matched : [...tracks].sort((a, b) => plays(b) - plays(a));
      break;
    }
    case "personal-mix": {
      const ranked = [...tracks].sort((a, b) => plays(b) - plays(a));
      pool = ranked.filter((_, index) => index % 2 === 0).concat(ranked.filter((_, index) => index % 2 === 1));
      break;
    }
    case "recommendations":
      pool = [...tracks].sort((a, b) => plays(b) - plays(a)).slice(6).concat(tracks.slice(0, 6));
      break;
    case "never-heard":
      pool = [...tracks].sort((a, b) => plays(a) - plays(b));
      break;
    case "your-library":
    default:
      pool = [...tracks];
      break;
  }

  return pool.slice(0, Math.max(5, Math.min(count, pool.length)));
}
