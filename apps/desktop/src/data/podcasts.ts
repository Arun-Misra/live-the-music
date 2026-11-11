import type { Track } from "./types";

/**
 * Preview podcast catalogue. The Compose screen reads YouTube Music podcast
 * shelves; this build ships a fixed shelf set so the route and show detail stay
 * navigable without the native catalogue.
 */

export type PodcastShow = {
  id: string;
  title: string;
  publisher: string;
  category: string;
  description: string;
  seed: string;
};

export type PodcastEpisode = {
  id: string;
  showId: string;
  title: string;
  showTitle: string;
  publishedLabel: string;
  description: string;
  durationMs: number;
  progress: number;
  seed: string;
};

export const podcastShows: PodcastShow[] = [
  {
    id: "pc1",
    title: "The Long Way Around",
    publisher: "Field Notes Audio",
    category: "Society & Culture",
    description: "Reported stories about the detours that change a life.",
    seed: "podcast-long-way-around",
  },
  {
    id: "pc2",
    title: "Signal / Noise",
    publisher: "Quiet Lightning",
    category: "Music",
    description: "How records get made, and why they sound the way they do.",
    seed: "podcast-signal-noise",
  },
  {
    id: "pc3",
    title: "Night Shift Radio",
    publisher: "LastWave Studios",
    category: "Music",
    description: "Late-night conversations with the people behind the sound.",
    seed: "podcast-night-shift-radio",
  },
  {
    id: "pc4",
    title: "Small Hours",
    publisher: "Grey Harbor",
    category: "Fiction",
    description: "A slow-burn audio drama set in a town that never quite sleeps.",
    seed: "podcast-small-hours",
  },
  {
    id: "pc5",
    title: "Kitchen Table Science",
    publisher: "Public Frequency",
    category: "Science",
    description: "Big ideas explained with whatever is already in the kitchen.",
    seed: "podcast-kitchen-table-science",
  },
  {
    id: "pc6",
    title: "Second Take",
    publisher: "Cinema Ordinary",
    category: "Film",
    description: "Two critics revisit the films they got wrong the first time.",
    seed: "podcast-second-take",
  },
];

export const podcastEpisodes: PodcastEpisode[] = [
  {
    id: "pe1",
    showId: "pc2",
    title: "The room mic",
    showTitle: "Signal / Noise",
    publishedLabel: "Yesterday",
    description: "Why one microphone in the corner can beat a dozen close-mic'd takes.",
    durationMs: 42 * 60_000,
    progress: 0.34,
    seed: "podcast-ep-room-mic",
  },
  {
    id: "pe2",
    showId: "pc1",
    title: "Detour through the delta",
    showTitle: "The Long Way Around",
    publishedLabel: "2 days ago",
    description: "A highway closes. A town opens up.",
    durationMs: 38 * 60_000,
    progress: 0,
    seed: "podcast-ep-delta",
  },
  {
    id: "pe3",
    showId: "pc3",
    title: "Mixing at 4am",
    showTitle: "Night Shift Radio",
    publishedLabel: "4 days ago",
    description: "An engineer on why the best balances happen when the building is empty.",
    durationMs: 51 * 60_000,
    progress: 0.08,
    seed: "podcast-ep-mixing",
  },
  {
    id: "pe4",
    showId: "pc4",
    title: "Episode 7: The long intersection",
    showTitle: "Small Hours",
    publishedLabel: "5 days ago",
    description: "Ruth takes the wrong road home and finds the old radio station.",
    durationMs: 29 * 60_000,
    progress: 0,
    seed: "podcast-ep-intersection",
  },
  {
    id: "pe5",
    showId: "pc5",
    title: "Why bread rises",
    showTitle: "Kitchen Table Science",
    publishedLabel: "Last week",
    description: "Yeast, gluten and a detour into what bubbles actually are.",
    durationMs: 34 * 60_000,
    progress: 0.62,
    seed: "podcast-ep-bread",
  },
  {
    id: "pe6",
    showId: "pc6",
    title: "The sequel we misjudged",
    showTitle: "Second Take",
    publishedLabel: "Last week",
    description: "Ten years later, the follow-up that aged better than the original.",
    durationMs: 46 * 60_000,
    progress: 0,
    seed: "podcast-ep-sequel",
  },
];

export function showById(id: string): PodcastShow | undefined {
  return podcastShows.find((show) => show.id === id);
}

export function showByTitle(title: string): PodcastShow | undefined {
  return podcastShows.find((show) => show.title === title);
}

export function episodesForShow(id: string): PodcastEpisode[] {
  return podcastEpisodes.filter((episode) => episode.showId === id);
}

/** Episodes behave like tracks for queueing; the audio engine still resolves ids natively. */
export function episodeTrack(episode: PodcastEpisode): Track {
  return {
    id: episode.id,
    title: episode.title,
    artist: episode.showTitle,
    album: "Podcast",
    durationMs: episode.durationMs,
    seed: episode.seed,
  };
}
