export type Track = {
  id: string;
  title: string;
  artist: string;
  album: string;
  duration: string;
  color: string;
  initials: string;
};

export const demoTracks: Track[] = [
  { id: "1", title: "Midnight City", artist: "M83", album: "Hurry Up, We're Dreaming", duration: "4:03", color: "violet", initials: "M" },
  { id: "2", title: "The Less I Know the Better", artist: "Tame Impala", album: "Currents", duration: "3:36", color: "amber", initials: "C" },
  { id: "3", title: "A Walk", artist: "Tycho", album: "Dive", duration: "5:16", color: "blue", initials: "D" },
  { id: "4", title: "Tadow", artist: "Masego, FKJ", album: "Lady Lady", duration: "5:01", color: "rose", initials: "L" },
  { id: "5", title: "Sunset Lover", artist: "Petit Biscuit", album: "Presence", duration: "3:57", color: "peach", initials: "P" },
  { id: "6", title: "Intro", artist: "The xx", album: "xx", duration: "2:07", color: "slate", initials: "X" },
];