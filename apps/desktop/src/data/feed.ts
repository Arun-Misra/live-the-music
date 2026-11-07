import { albums, artists, getTracks, playlists } from "./catalogue";
import type { ChartEntry, QuickTile, SectionEntry, Shelf } from "./types";

const entry = (id: string, title: string, subtitle: string, seed: string, kind: SectionEntry["kind"]): SectionEntry => ({
  id,
  title,
  subtitle,
  seed,
  kind,
});

export const tasteTags = ["synthwave", "dream pop", "neo soul", "minimal techno", "post rock", "indie folk"];

export const quickTiles: QuickTile[] = [
  { id: "q1", title: "Liked Songs", subtitle: "9 songs", kind: "liked", seed: "liked-songs", trackIds: ["t1", "t4", "t10", "t16", "t22"], playlistId: "p8" },
  { id: "q2", title: "Discover Mix", subtitle: "Updated today", kind: "discover", seed: "discover-mix", trackIds: ["t22", "t31", "t34", "t11", "t1"] },
  { id: "q3", title: "Late Night Drive", subtitle: "Playlist", kind: "playlist", seed: "late-night-drive", trackIds: ["t1", "t7", "t25"], playlistId: "p1" },
  { id: "q4", title: "New Releases", subtitle: "Fresh drops", kind: "new", seed: "new-releases", trackIds: ["t22", "t31", "t34"] },
  { id: "q5", title: "My Mix", subtitle: "Endless", kind: "mix", seed: "my-mix", trackIds: ["t7", "t16", "t25", "t4"] },
  { id: "q6", title: "Recently Played", subtitle: "12 tracks", kind: "recent", seed: "recent", trackIds: ["t19", "t10", "t28", "t35"] },
];

export const infiniteRadioPicks = getTracks(["t1", "t16", "t7", "t22", "t11", "t25", "t4", "t34", "t10", "t31"]);

export const discoveryTracks = getTracks(["t22", "t31", "t34", "t11", "t1", "t27", "t35"]);

export const quickPicks = getTracks(["t1", "t16", "t7", "t22", "t10", "t25", "t4", "t34", "t11", "t28", "t31", "t19"]);

export const becauseYouListen = getTracks(["t2", "t26", "t5", "t12", "t8", "t17"]);

export const freshFinds = getTracks(["t22", "t23", "t31", "t32", "t34", "t35", "t24"]);

export const jumpBackIn = getTracks(["t1", "t19", "t10", "t28", "t7"]);

export const heavyRotation = getTracks(["t16", "t10", "t7", "t4", "t25", "t34"]);

export const featuredMixes = [
  { id: "m1", title: "Daily Mix 1", subtitle: "Vela Marr, Iona Vale, Juniper Ash", seed: "daily-mix-1", trackIds: ["t1", "t4", "t22", "t5"] },
  { id: "m2", title: "Daily Mix 2", subtitle: "Orin Blackwood, Marisol Grey", seed: "daily-mix-2", trackIds: ["t16", "t10", "t11", "t17"] },
  { id: "m3", title: "Daily Mix 3", subtitle: "Tessellate, Pale Arcade", seed: "daily-mix-3", trackIds: ["t25", "t19", "t26", "t20"] },
  { id: "m4", title: "Chill Mix", subtitle: "Soft focus, no skips", seed: "chill-mix", trackIds: ["t13", "t28", "t6", "t29"] },
];

export const spotlight = {
  artistId: "a8",
  label: "Artist Spotlight",
  headline: "Juniper Ash",
  subhead: "Farside · out now",
  topTrackId: "t22",
};

export const topArtists = artists.slice(0, 8);

export const shelves: Shelf[] = [
  {
    id: "discover",
    title: "Discover New Music",
    subtitle: "Handpicked tracks matched to your taste",
    action: "See all",
    layout: "cards",
    entries: discoveryTracks.map((track) =>
      entry(track.id, track.title, track.artist, track.seed, "track"),
    ),
  },
  {
    id: "because",
    title: "Because you listen to Kestrel & Kite",
    subtitle: "Similar moods, new names",
    layout: "cards",
    entries: becauseYouListen.map((track) => entry(track.id, track.title, track.artist, track.seed, "track")),
  },
  {
    id: "fresh",
    title: "Fresh finds",
    subtitle: "New tracks beyond your usual rotation",
    layout: "cards",
    entries: freshFinds.map((track) => entry(track.id, track.title, track.artist, track.seed, "track")),
  },
  {
    id: "jump",
    title: "Jump back in",
    subtitle: "Pick up where you left off",
    layout: "cards",
    entries: jumpBackIn.map((track) => entry(track.id, track.title, track.artist, track.seed, "track")),
  },
  {
    id: "mixes",
    title: "Mixed for you",
    subtitle: "A station for every part of the day",
    layout: "cards",
    entries: featuredMixes.map((mix) => entry(mix.id, mix.title, mix.subtitle, mix.seed, "mix")),
  },
  {
    id: "heavy",
    title: "Heavy rotation",
    subtitle: "On repeat lately",
    layout: "cards",
    entries: heavyRotation.map((track) => entry(track.id, track.title, track.artist, track.seed, "track")),
  },
  {
    id: "albums",
    title: "Albums in rotation",
    subtitle: "Full records worth the time",
    layout: "cards",
    entries: albums.slice(0, 8).map((album) => entry(album.id, album.title, album.artist, album.seed, "album")),
  },
  {
    id: "new",
    title: "New releases",
    subtitle: "Out this week",
    action: "See all",
    layout: "cards",
    entries: albums.slice(7).map((album) => entry(album.id, album.title, album.artist, album.seed, "album")),
  },
];

export const chartEntries: ChartEntry[] = [
  { rank: 1, trackId: "t16", delta: 2 },
  { rank: 2, trackId: "t10", delta: 0 },
  { rank: 3, trackId: "t1", delta: -1 },
  { rank: 4, trackId: "t7", delta: 3 },
  { rank: 5, trackId: "t34", delta: -2 },
  { rank: 6, trackId: "t4", delta: 1 },
  { rank: 7, trackId: "t25", delta: 5 },
  { rank: 8, trackId: "t22", delta: 8 },
];

export const communityPlaylists = playlists.filter((playlist) => !playlist.system).slice(0, 4);

export const recentSearches = ["Juniper Ash", "late night synth", "Marisol Grey", "post rock focus", "Tessellate Transit"];

export const trendingSearches = ["Farside", "Signal Fires", "Orin Blackwood live", "dream pop 2026", "minimal techno"];
