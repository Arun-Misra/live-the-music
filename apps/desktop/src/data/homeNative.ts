/**
 * Home shelves mirrored from the running desktop reference screenshot.
 * Preview labels/artwork; native shelves come from YouTube Music.
 */

export type NativeHomeCard = {
  id: string;
  title: string;
  subtitle: string;
  seed: string;
};

export const libraryCards: NativeHomeCard[] = [
  { id: "lib-1", title: "1 tracks", subtitle: "Malie Jallie", seed: "library-1-tracks" },
  { id: "lib-2", title: "yo", subtitle: "Malie Jallie · 416 tracks", seed: "library-yo" },
  { id: "lib-3", title: "Genshin Full OST", subtitle: "Bremn Constant · 31M views", seed: "library-genshin" },
  { id: "lib-4", title: "My song playlist", subtitle: "faeza zar · 139 views", seed: "library-my-songs" },
  { id: "lib-5", title: "hth", subtitle: "Malie Jallie · 25 tracks", seed: "library-hth" },
  { id: "lib-6", title: "ddddd", subtitle: "Malie Jallie · 5 tracks", seed: "library-ddddd" },
  { id: "lib-7", title: "auro", subtitle: "Malie Jallie", seed: "library-auro" },
];

export const mixesToExplore: NativeHomeCard[] = [
  { id: "mix-1", title: "slowed mix", subtitle: "Endless artist radio", seed: "mix-slowed" },
  { id: "mix-2", title: "Glass Animals mix", subtitle: "Endless artist radio", seed: "mix-glass-animals" },
  { id: "mix-3", title: "Los Catastis mix", subtitle: "Endless artist radio", seed: "mix-los-catastis" },
  { id: "mix-4", title: "k mix", subtitle: "Endless artist radio", seed: "mix-k" },
  { id: "mix-5", title: "VAPORWAVE MIX mix", subtitle: "Endless artist radio", seed: "mix-vaporwave" },
  { id: "mix-6", title: "Avicii mix", subtitle: "Endless artist radio", seed: "mix-avicii" },
];
