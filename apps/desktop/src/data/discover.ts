import { getTrack } from "./catalogue";
import type { Track } from "./types";

/**
 * Preview Discover shelf. The Compose screen ranks `controller.discoverTracks`
 * from the listener's taste profile; this build ships a fixed ranked snapshot of
 * the bundled catalogue so the route is fully explorable.
 */
const ORDER = ["t22", "t34", "t7", "t10", "t16", "t25", "t31", "t1", "t4", "t19", "t28", "t13"];

export const discoverTracks: Track[] = ORDER.map((id) => getTrack(id)).filter(
  (track): track is Track => Boolean(track),
);
