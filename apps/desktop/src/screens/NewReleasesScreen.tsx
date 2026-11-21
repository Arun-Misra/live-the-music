import { ExpressiveHeader, HeaderAction } from "../components/ExpressiveHeader";
import { EmptyState } from "../components/EmptyState";
import { TrackActionsButton } from "../components/TrackActionsButton";
import { TrackRow } from "../components/TrackRow";
import { newReleases } from "../data/new-releases";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./NewReleasesScreen.css";

/**
 * New releases — port of `NewReleasesPortScreen`: play-all/shuffle header
 * actions and the dense release list. Rows use the shared track row and the
 * shared actions menu.
 *
 * The first page is a bundled preview snapshot; paging into YouTube Music is
 * not wired up in this build.
 */
export function NewReleasesScreen() {
  const { pop } = useNavigation();
  const { playQueue, currentTrack, isPlayingId } = usePlayer();
  const { toast } = useUi();

  return (
    <div className="new-releases-screen">
      <div className="new-releases-inner">
        <ExpressiveHeader
          title="New releases"
          subtitle="Fresh drops from YouTube Music"
          onBack={pop}
          actions={
            <>
              <HeaderAction
                icon="play-arrow"
                label="Play all"
                onClick={() => newReleases.length > 0 && playQueue(newReleases, 0, "New releases")}
              />
              <HeaderAction
                icon="shuffle"
                label="Shuffle releases"
                onClick={() =>
                  newReleases.length > 0 &&
                  playQueue([...newReleases].sort(() => Math.random() - 0.5), 0, "New releases")
                }
              />
            </>
          }
        />

        <div className="new-releases-scroll">
          {newReleases.length === 0 ? (
            <EmptyState
              fill
              icon="new-releases"
              title="No releases loaded"
              body="Refresh to fetch the latest catalogue page."
              primaryLabel="Refresh"
              onPrimary={() => toast("Refreshing releases needs the native YouTube Music transport")}
            />
          ) : (
            <>
              {newReleases.map((track, index) => (
                <TrackRow
                  key={track.id}
                  title={track.title}
                  subtitle={[track.artist, track.album].filter(Boolean).join(" · ")}
                  seed={track.seed}
                  multiline
                  badge={<span className="new-release-quality">LOSSLESS</span>}
                  active={currentTrack?.id === track.id}
                  playing={isPlayingId(track.id)}
                  onClick={() => playQueue(newReleases, index, "New releases")}
                  trailing={<TrackActionsButton track={track} size="small" />}
                />
              ))}
              {newReleases.length >= 20 ? (
                <button
                  type="button"
                  className="btn btn-tonal new-releases-load-more"
                  onClick={() => toast("Load more needs the native YouTube Music transport")}
                >
                  Load more
                </button>
              ) : null}
              <p className="new-releases-footnote">
                First page from the bundled preview catalogue · the desktop app pages through YouTube
                Music releases.
              </p>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
