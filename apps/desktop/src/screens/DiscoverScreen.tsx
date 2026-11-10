import { Artwork } from "../components/Artwork";
import { ExpressiveHeader, HeaderAction } from "../components/ExpressiveHeader";
import { TrackActionsButton } from "../components/TrackActionsButton";
import { discoverTracks } from "../data/discover";
import type { Track } from "../data/types";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./DiscoverScreen.css";

/**
 * Discover route — port of `DiscoverPortScreen`: header with refresh/shuffle,
 * then the ranked recommendation stack. Every row keeps the Compose
 * `DiscoverCard` group shape (`TOP`: 28px top corners, 6px bottom) and flips to
 * the primary container while it plays.
 *
 * The ranking comes from the bundled preview snapshot; the native taste profile
 * is not wired into this build.
 */
export function DiscoverScreen() {
  const { pop } = useNavigation();
  const { currentTrack, isPlayingId, playQueue, toggle } = usePlayer();
  const { toast } = useUi();

  const playFrom = (index: number) => {
    const track = discoverTracks[index];
    if (!track) return;
    if (currentTrack?.id === track.id) {
      toggle();
      return;
    }
    playQueue(discoverTracks, index, "Discover");
  };

  return (
    <div className="discover-screen">
      <div className="discover-inner">
        <ExpressiveHeader
          title="Discover"
          subtitle="Fresh tracks ranked from your taste"
          onBack={pop}
          actions={
            <>
              <HeaderAction
                icon="refresh"
                label="Refresh recommendations"
                onClick={() => toast("Recommendations are a bundled preview snapshot")}
              />
              <HeaderAction
                icon="shuffle"
                label="Shuffle recommendations"
                onClick={() =>
                  discoverTracks.length > 0 &&
                  playQueue([...discoverTracks].sort(() => Math.random() - 0.5), 0, "Discover")
                }
              />
            </>
          }
        />

        <div className="discover-list">
          {discoverTracks.map((track, index) => (
            <DiscoverRow
              key={`${track.id}-${index}`}
              track={track}
              playing={isPlayingId(track.id)}
              onClick={() => playFrom(index)}
            />
          ))}
          <p className="discover-footnote">
            Ranked from the bundled preview catalogue — the native taste profile is not connected in
            this build.
          </p>
        </div>
      </div>
    </div>
  );
}

function DiscoverRow({
  track,
  playing,
  onClick,
}: {
  track: Track;
  playing: boolean;
  onClick: () => void;
}) {
  return (
    <div
      className={playing ? "discover-row playing" : "discover-row"}
      role="button"
      tabIndex={0}
      onClick={onClick}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onClick();
        }
      }}
    >
      <span className="discover-art">
        <Artwork seed={track.seed} playing={playing} radius="12px" style={{ width: 52, height: 52 }} />
      </span>
      <span className="discover-text">
        <span className="discover-title truncate">{track.title}</span>
        <span className="discover-subtitle truncate">{track.artist}</span>
      </span>
      <TrackActionsButton track={track} />
    </div>
  );
}
