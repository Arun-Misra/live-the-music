/** Shared preview-content types for the UI port. */

export type Track = {
  id: string;
  title: string;
  artist: string;
  album: string;
  durationMs: number;
  seed: string;
  explicit?: boolean;
  genre?: string;
  year?: number;
  plays?: number;
  qualityLabel?: string;
  qualityDetail?: string;
};

export type Album = {
  id: string;
  title: string;
  artist: string;
  year: number;
  seed: string;
  trackIds: string[];
  kind?: "album" | "ep" | "single";
};

export type Artist = {
  id: string;
  name: string;
  seed: string;
  genres: string[];
  monthlyListeners: number;
  bio: string;
  topTrackIds: string[];
};

export type Playlist = {
  id: string;
  title: string;
  description: string;
  seed: string;
  trackIds: string[];
  owner: string;
  system?: "liked" | "downloads" | "recent" | "mix" | "radio";
  pinned?: boolean;
  updated?: string;
};

export type PodcastEpisode = {
  id: string;
  showId: string;
  title: string;
  description: string;
  durationMs: number;
  published: string;
  seed: string;
  progress?: number;
  played?: boolean;
};

export type PodcastShow = {
  id: string;
  title: string;
  publisher: string;
  description: string;
  seed: string;
  category: string;
  episodes: PodcastEpisode[];
};

export type Friend = {
  id: string;
  name: string;
  handle: string;
  seed: string;
  status: "listening" | "idle" | "offline";
  nowPlayingId?: string;
  compatibility: number;
  mutual: number;
  topArtistIds: string[];
  topTrackIds: string[];
  playlistIds: string[];
};

export type GenreTile = {
  id: string;
  label: string;
  seed: string;
  trackIds: string[];
};

export type MoodTile = {
  id: string;
  label: string;
  seed: string;
  description: string;
  trackIds: string[];
};

export type QuickTile = {
  id: string;
  title: string;
  subtitle: string;
  kind: "liked" | "liked-yt" | "mix" | "discover" | "new" | "playlist" | "recent";
  seed: string;
  trackIds: string[];
  playlistId?: string;
};

export type SectionEntry = {
  id: string;
  title: string;
  subtitle: string;
  seed: string;
  kind: "track" | "album" | "artist" | "playlist" | "podcast" | "mix";
};

export type Shelf = {
  id: string;
  title: string;
  subtitle?: string;
  action?: string;
  entries: SectionEntry[];
  layout?: "cards" | "artists" | "charts" | "playlist" | "podcast" | "spotlight";
};

export type ChartEntry = {
  rank: number;
  trackId: string;
  delta: number;
};

export type LyricLine = {
  timeMs: number;
  text: string;
};
