import { tracks } from "./catalogue";
import type { Track } from "./types";

/**
 * Preview new-releases page. The Compose screen pages through YouTube Music's
 * "new releases" shelf; this build orders the bundled catalogue newest-first so
 * the route has a realistic first page.
 */
export const newReleases: Track[] = [...tracks]
  .sort((a, b) => (b.year ?? 0) - (a.year ?? 0) || b.durationMs - a.durationMs)
  .slice(0, 16);
