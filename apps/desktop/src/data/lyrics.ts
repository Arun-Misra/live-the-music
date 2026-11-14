import type { LyricLine, Track } from "./types";

/**
 * Preview lyrics. The Compose player reads synced lyrics from the native lyrics
 * provider; this build ships a timed placeholder set so the lyrics surface can
 * be laid out and scrubbed. The pane labels the lines as preview text.
 */
const LINES = [
  "City lights along the water",
  "Every window burning slow",
  "I keep the radio down low",
  "Just to hear the room breathe",
  "You said the night was ours",
  "We let the hours go",
  "Somewhere past the harbour",
  "The signal starts to glow",
  "Hold the line, hold the line",
  "Nothing here is yours or mine",
  "Hold the line, hold the line",
  "We are only passing time",
  "Morning finds the empty street",
  "Footprints fading in the rain",
  "I would take the long way home",
  "Just to hear it all again",
];

export function lyricsFor(track: Track | null): LyricLine[] {
  if (!track) return [];
  const duration = track.durationMs > 0 ? track.durationMs : 180_000;
  const intro = 8_000;
  const outro = 10_000;
  const span = Math.max(20_000, duration - intro - outro);
  const step = span / LINES.length;
  return LINES.map((text, index) => ({ timeMs: Math.round(intro + step * index), text }));
}
