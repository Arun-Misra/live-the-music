import type { Album, Artist, Playlist, Track } from "./types";

/**
 * Preview catalogue. The port keeps the UI honest: these tracks drive layout
 * and interaction states until native browse/search endpoints exist.
 */

const track = (
  id: string,
  title: string,
  artist: string,
  album: string,
  durationMs: number,
  extra: Partial<Track> = {},
): Track => ({
  id,
  title,
  artist,
  album,
  durationMs,
  seed: `${artist}-${album}-${title}`,
  ...extra,
});

export const tracks: Track[] = [
  track("t1", "Neon Tide", "Vela Marr", "Afterglow Protocol", 243000, { year: 2025, genre: "Synthwave", plays: 1284 }),
  track("t2", "Slow Orbit", "Vela Marr", "Afterglow Protocol", 268000, { year: 2025, genre: "Synthwave", plays: 964 }),
  track("t3", "Static Bloom", "Vela Marr", "Afterglow Protocol", 217000, { year: 2025, genre: "Synthwave", plays: 812 }),
  track("t4", "Half Light", "Iona Vale", "Paper Moons", 231000, { year: 2024, genre: "Dream Pop", plays: 2211 }),
  track("t5", "Cold Lantern", "Iona Vale", "Paper Moons", 256000, { year: 2024, genre: "Dream Pop", plays: 1907 }),
  track("t6", "Marble Skies", "Iona Vale", "Paper Moons", 204000, { year: 2024, genre: "Dream Pop", plays: 1455 }),
  track("t7", "Low Signal", "Kestrel & Kite", "Night Bus", 289000, { year: 2023, genre: "Indie Electronic", plays: 3320 }),
  track("t8", "Fever Map", "Kestrel & Kite", "Night Bus", 241000, { year: 2023, genre: "Indie Electronic", plays: 2874 }),
  track("t9", "Undertow", "Kestrel & Kite", "Night Bus", 262000, { year: 2023, genre: "Indie Electronic", plays: 2011 }),
  track("t10", "Saltwater Hymn", "Marisol Grey", "Tidal", 306000, { year: 2025, genre: "Alt R&B", plays: 4412 }),
  track("t11", "Velvet Hours", "Marisol Grey", "Tidal", 248000, { year: 2025, genre: "Alt R&B", plays: 3901 }),
  track("t12", "Golden Static", "Marisol Grey", "Tidal", 229000, { year: 2025, genre: "Alt R&B", plays: 2860 }),
  track("t13", "Copper Rain", "Halcyon Field", "Weather Systems", 274000, { year: 2022, genre: "Post Rock", plays: 1022 }),
  track("t14", "Long Division", "Halcyon Field", "Weather Systems", 312000, { year: 2022, genre: "Post Rock", plays: 878 }),
  track("t15", "Aperture", "Halcyon Field", "Weather Systems", 295000, { year: 2022, genre: "Post Rock", plays: 764 }),
  track("t16", "Midnight Ledger", "Orin Blackwood", "Glasshouse", 226000, { year: 2024, genre: "Neo Soul", plays: 5120 }),
  track("t17", "Easy Math", "Orin Blackwood", "Glasshouse", 198000, { year: 2024, genre: "Neo Soul", plays: 4788 }),
  track("t18", "Blue Hour Radio", "Orin Blackwood", "Glasshouse", 271000, { year: 2024, genre: "Neo Soul", plays: 3604 }),
  track("t19", "Cassette Ghost", "Pale Arcade", "Rewind Season", 233000, { year: 2023, genre: "Lo-fi House", plays: 2550 }),
  track("t20", "Soft Reset", "Pale Arcade", "Rewind Season", 207000, { year: 2023, genre: "Lo-fi House", plays: 2212 }),
  track("t21", "Tape Hiss", "Pale Arcade", "Rewind Season", 219000, { year: 2023, genre: "Lo-fi House", plays: 1801 }),
  track("t22", "Farside", "Juniper Ash", "Farside", 258000, { year: 2026, genre: "Shoegaze", plays: 640 }),
  track("t23", "Glass Garden", "Juniper Ash", "Farside", 242000, { year: 2026, genre: "Shoegaze", plays: 512 }),
  track("t24", "Halo Burn", "Juniper Ash", "Farside", 276000, { year: 2026, genre: "Shoegaze", plays: 488 }),
  track("t25", "Northbound", "Tessellate", "Transit", 214000, { year: 2025, genre: "Minimal Techno", plays: 3101 }),
  track("t26", "Platform 9", "Tessellate", "Transit", 302000, { year: 2025, genre: "Minimal Techno", plays: 2782 }),
  track("t27", "Red Eye", "Tessellate", "Transit", 288000, { year: 2025, genre: "Minimal Techno", plays: 1902 }),
  track("t28", "Paperweight", "Sable Court", "Small Hours", 199000, { year: 2024, genre: "Indie Folk", plays: 1120 }),
  track("t29", "Winter Count", "Sable Court", "Small Hours", 237000, { year: 2024, genre: "Indie Folk", plays: 980 }),
  track("t30", "Riverbend", "Sable Court", "Small Hours", 265000, { year: 2024, genre: "Indie Folk", plays: 745 }),
  track("t31", "Signal Fires", "Nightbound Kids", "Signal Fires", 228000, { year: 2026, genre: "Festival House", plays: 402 }),
  track("t32", "Younger Now", "Nightbound Kids", "Signal Fires", 246000, { year: 2026, genre: "Festival House", plays: 358 }),
  track("t33", "Rooftop Choir", "Nightbound Kids", "Signal Fires", 211000, { year: 2026, genre: "Festival House", plays: 301 }),
  track("t34", "Hologram", "Mira Solano", "Aperture", 235000, { year: 2025, genre: "Art Pop", plays: 3820 }),
  track("t35", "Second Nature", "Mira Solano", "Aperture", 262000, { year: 2025, genre: "Art Pop", plays: 3400 }),
  track("t36", "Clean Version", "Mira Solano", "Aperture", 240000, { year: 2025, genre: "Art Pop", plays: 2901 }),
];

export const artists: Artist[] = [
  {
    id: "a1",
    name: "Vela Marr",
    seed: "vela-marr",
    genres: ["Synthwave", "Dream Pop"],
    monthlyListeners: 1_842_000,
    bio: "Analog synths, wide skies and a drum machine that never quite settles.",
    topTrackIds: ["t1", "t2", "t4", "t3"],
  },
  {
    id: "a2",
    name: "Iona Vale",
    seed: "iona-vale",
    genres: ["Dream Pop", "Shoegaze"],
    monthlyListeners: 964_000,
    bio: "Reverb-soaked songs about the coast and everything left behind.",
    topTrackIds: ["t4", "t5", "t6"],
  },
  {
    id: "a3",
    name: "Kestrel & Kite",
    seed: "kestrel-kite",
    genres: ["Indie Electronic"],
    monthlyListeners: 2_120_000,
    bio: "A two-piece building club music out of broken tape loops.",
    topTrackIds: ["t7", "t8", "t9"],
  },
  {
    id: "a4",
    name: "Marisol Grey",
    seed: "marisol-grey",
    genres: ["Alt R&B", "Neo Soul"],
    monthlyListeners: 3_460_000,
    bio: "Warm, low-lit records that move like weather.",
    topTrackIds: ["t10", "t11", "t12"],
  },
  {
    id: "a5",
    name: "Halcyon Field",
    seed: "halcyon-field",
    genres: ["Post Rock"],
    monthlyListeners: 512_000,
    bio: "Long-form instrumentals for open roads and empty rooms.",
    topTrackIds: ["t13", "t14", "t15"],
  },
  {
    id: "a6",
    name: "Orin Blackwood",
    seed: "orin-blackwood",
    genres: ["Neo Soul", "Jazz"],
    monthlyListeners: 4_010_000,
    bio: "Rhodes piano, brushed drums, an ear for the obvious truth.",
    topTrackIds: ["t16", "t17", "t18"],
  },
  {
    id: "a7",
    name: "Pale Arcade",
    seed: "pale-arcade",
    genres: ["Lo-fi House"],
    monthlyListeners: 1_240_000,
    bio: "Bedroom producer with a soft spot for degraded tape.",
    topTrackIds: ["t19", "t20", "t21"],
  },
  {
    id: "a8",
    name: "Juniper Ash",
    seed: "juniper-ash",
    genres: ["Shoegaze", "Dream Pop"],
    monthlyListeners: 382_000,
    bio: "Debut record built over three winters and one very old amp.",
    topTrackIds: ["t22", "t23", "t24"],
  },
  {
    id: "a9",
    name: "Tessellate",
    seed: "tessellate",
    genres: ["Minimal Techno"],
    monthlyListeners: 1_680_000,
    bio: "Patient, geometric club tracks with a train metaphor problem.",
    topTrackIds: ["t25", "t26", "t27"],
  },
  {
    id: "a10",
    name: "Sable Court",
    seed: "sable-court",
    genres: ["Indie Folk"],
    monthlyListeners: 620_000,
    bio: "Fingerpicked songs about small towns and long winters.",
    topTrackIds: ["t28", "t29", "t30"],
  },
  {
    id: "a11",
    name: "Nightbound Kids",
    seed: "nightbound-kids",
    genres: ["Festival House"],
    monthlyListeners: 240_000,
    bio: "New project from the live circuit — big rooms, bigger choruses.",
    topTrackIds: ["t31", "t32", "t33"],
  },
  {
    id: "a12",
    name: "Mira Solano",
    seed: "mira-solano",
    genres: ["Art Pop"],
    monthlyListeners: 2_930_000,
    bio: "Pop songs with architectural edges and immaculate bass.",
    topTrackIds: ["t34", "t35", "t36"],
  },
];

export const albums: Album[] = [
  { id: "al1", title: "Afterglow Protocol", artist: "Vela Marr", year: 2025, seed: "afterglow-protocol", trackIds: ["t1", "t2", "t3"] },
  { id: "al2", title: "Paper Moons", artist: "Iona Vale", year: 2024, seed: "paper-moons", trackIds: ["t4", "t5", "t6"] },
  { id: "al3", title: "Night Bus", artist: "Kestrel & Kite", year: 2023, seed: "night-bus", trackIds: ["t7", "t8", "t9"] },
  { id: "al4", title: "Tidal", artist: "Marisol Grey", year: 2025, seed: "tidal", trackIds: ["t10", "t11", "t12"] },
  { id: "al5", title: "Weather Systems", artist: "Halcyon Field", year: 2022, seed: "weather-systems", trackIds: ["t13", "t14", "t15"] },
  { id: "al6", title: "Glasshouse", artist: "Orin Blackwood", year: 2024, seed: "glasshouse", trackIds: ["t16", "t17", "t18"] },
  { id: "al7", title: "Rewind Season", artist: "Pale Arcade", year: 2023, seed: "rewind-season", trackIds: ["t19", "t20", "t21"] },
  { id: "al8", title: "Farside", artist: "Juniper Ash", year: 2026, seed: "farside", trackIds: ["t22", "t23", "t24"] },
  { id: "al9", title: "Transit", artist: "Tessellate", year: 2025, seed: "transit", trackIds: ["t25", "t26", "t27"] },
  { id: "al10", title: "Small Hours", artist: "Sable Court", year: 2024, seed: "small-hours", trackIds: ["t28", "t29", "t30"] },
  { id: "al11", title: "Signal Fires", artist: "Nightbound Kids", year: 2026, seed: "signal-fires", trackIds: ["t31", "t32", "t33"] },
  { id: "al12", title: "Aperture", artist: "Mira Solano", year: 2025, seed: "aperture", trackIds: ["t34", "t35", "t36"] },
];

export const playlists: Playlist[] = [
  {
    id: "p1",
    title: "Late Night Drive",
    description: "Neon, wet asphalt and the long way home.",
    seed: "late-night-drive",
    trackIds: ["t1", "t7", "t25", "t19", "t27", "t2", "t26", "t8"],
    owner: "You",
    pinned: true,
    updated: "2 hours ago",
  },
  {
    id: "p2",
    title: "Soft Focus",
    description: "Dream pop and shoegaze for slow mornings.",
    seed: "soft-focus",
    trackIds: ["t4", "t5", "t22", "t23", "t6", "t24", "t13"],
    owner: "You",
    pinned: true,
    updated: "Yesterday",
  },
  {
    id: "p3",
    title: "Deep Groove",
    description: "Neo soul, alt R&B, and a little jazz.",
    seed: "deep-groove",
    trackIds: ["t16", "t11", "t17", "t10", "t18", "t12"],
    owner: "You",
    updated: "3 days ago",
  },
  {
    id: "p4",
    title: "Kitchen Radio",
    description: "Loud enough to cook to.",
    seed: "kitchen-radio",
    trackIds: ["t31", "t32", "t33", "t34", "t7", "t35"],
    owner: "You",
    updated: "Last week",
  },
  {
    id: "p5",
    title: "Focus Field",
    description: "Instrumental, patient, no vocals.",
    seed: "focus-field",
    trackIds: ["t13", "t14", "t15", "t25", "t26"],
    owner: "You",
    updated: "Last week",
  },
  {
    id: "p6",
    title: "Sunday Acoustic",
    description: "Folk songs for a slow afternoon.",
    seed: "sunday-acoustic",
    trackIds: ["t28", "t29", "t30", "t4", "t6"],
    owner: "You",
    updated: "2 weeks ago",
  },
  {
    id: "p7",
    title: "Fresh Signal",
    description: "New releases curated by LastWave.",
    seed: "fresh-signal",
    trackIds: ["t22", "t31", "t34", "t11", "t1"],
    owner: "LastWave",
    system: "mix",
    updated: "Today",
  },
  {
    id: "p8",
    title: "Liked Songs",
    description: "Everything you've hearted.",
    seed: "liked-songs",
    trackIds: ["t1", "t4", "t10", "t16", "t22", "t7", "t28", "t34", "t25"],
    owner: "You",
    system: "liked",
    pinned: true,
    updated: "Today",
  },
];

const trackById = new Map(tracks.map((entry) => [entry.id, entry]));
const artistById = new Map(artists.map((entry) => [entry.id, entry]));
const albumById = new Map(albums.map((entry) => [entry.id, entry]));
const playlistById = new Map(playlists.map((entry) => [entry.id, entry]));
const artistByName = new Map(artists.map((entry) => [entry.name.toLowerCase(), entry]));
const albumByTitle = new Map(albums.map((entry) => [entry.title.toLowerCase(), entry]));

export function getTrack(id: string): Track | undefined {
  return trackById.get(id);
}

export function getTracks(ids: string[]): Track[] {
  return ids.map((id) => trackById.get(id)).filter((entry): entry is Track => Boolean(entry));
}

export function getArtist(idOrName: string): Artist | undefined {
  return artistById.get(idOrName) ?? artistByName.get(idOrName.toLowerCase());
}

export function getArtistByName(name: string): Artist | undefined {
  return artistByName.get(name.toLowerCase());
}

export function getAlbum(idOrTitle: string): Album | undefined {
  return albumById.get(idOrTitle) ?? albumByTitle.get(idOrTitle.toLowerCase());
}

export function getAlbumForTrack(track: Track): Album | undefined {
  return albumByTitle.get(track.album.toLowerCase());
}

export function getPlaylist(id: string): Playlist | undefined {
  return playlistById.get(id);
}

export function albumTracks(album: Album): Track[] {
  return getTracks(album.trackIds);
}

export function playlistTracks(playlist: Playlist): Track[] {
  return getTracks(playlist.trackIds);
}

export function totalDuration(trackIds: string[]): number {
  return getTracks(trackIds).reduce((sum, entry) => sum + entry.durationMs, 0);
}

export function trackArtist(track: Track): Artist | undefined {
  return getArtistByName(track.artist);
}
