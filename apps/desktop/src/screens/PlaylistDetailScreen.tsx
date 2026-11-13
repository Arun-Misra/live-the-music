import { useMemo } from "react";
import { Artwork } from "../components/Artwork";
import { EmptyState } from "../components/EmptyState";
import { ExpressiveHeader } from "../components/ExpressiveHeader";
import { Icon } from "../components/Icon";
import { TrackActionsButton } from "../components/TrackActionsButton";
import { TrackRow } from "../components/TrackRow";
import { getPlaylist, playlistTracks } from "../data/catalogue";
import { formatTime } from "../lib/artwork";
import { usePlayer } from "../state/player";
import "./PlaylistDetailScreen.css";

/**
 * Catalogue playlist detail — port of `FeedPlaylistDetailPortScreen`: 148px
 * hero art, Play/Shuffle chips and the track list.
 *
 * The Compose screen loads rows through the YouTube playlist browse call; this
 * build reads the bundled catalogue playlist of the same id.
 */
export function PlaylistDetailScreen({
  playlistId,
  onBack,
}: {
  playlistId: string;
  onBack: () => void;
}) {
  const { playQueue, currentTrack, isPlayingId } = usePlayer();
  const playlist = getPlaylist(playlistId);
  const tracks = useMemo(() => (playlist ? playlistTracks(playlist) : []), [playlist]);

  if (!playlist) {
    return (
      <div className="playlist-detail-screen">
        <ExpressiveHeader title="Playlist" onBack={onBack} />
        <EmptyState
          fill
          icon="queue-music"
          title="Playlist not found"
          body="This playlist is not part of the bundled preview catalogue."
        />
      </div>
    );
  }

  return (
    <div className="playlist-detail-screen">
      <div className="playlist-detail-inner">
        <ExpressiveHeader title={playlist.title} subtitle="YouTube Music" onBack={onBack} />

        <div className="playlist-detail-scroll">
          <div className="playlist-detail-hero">
            <Artwork
              seed={playlist.seed}
              radius="16px"
              icon="queue-music"
              style={{ width: 148, height: 148, flex: "none" }}
            />
            <div className="playlist-detail-hero-text">
              <p className="playlist-detail-source">Loaded from YouTube Music</p>
              <p className="playlist-detail-count">{tracks.length} songs</p>
              <div className="playlist-detail-actions">
                <button
                  type="button"
                  className="btn btn-filled"
                  disabled={tracks.length === 0}
                  onClick={() => playQueue(tracks, 0, playlist.title)}
                >
                  <Icon name="play-arrow" size={18} filled />
                  Play
                </button>
                <button
                  type="button"
                  className="btn btn-tonal"
                  disabled={tracks.length === 0}
                  onClick={() =>
                    playQueue([...tracks].sort(() => Math.random() - 0.5), 0, playlist.title)
                  }
                >
                  <Icon name="shuffle" size={18} />
                  Shuffle
                </button>
              </div>
            </div>
          </div>

          {playlist.description ? (
            <p className="playlist-detail-description">{playlist.description}</p>
          ) : null}

          {tracks.length === 0 ? (
            <EmptyState icon="queue-music" title="Nothing in this playlist" />
          ) : null}

          <div className="playlist-detail-tracks">
            {tracks.map((track, index) => (
              <TrackRow
                key={`${track.id}-${index}`}
                title={track.title}
                subtitle={track.artist}
                seed={track.seed}
                active={currentTrack?.id === track.id}
                playing={isPlayingId(track.id)}
                durationLabel={formatTime(track.durationMs)}
                onClick={() => playQueue(tracks, index, playlist.title)}
                trailing={<TrackActionsButton track={track} size="small" />}
              />
            ))}
          </div>

          <p className="playlist-detail-footnote">
            Bundled preview playlist · the desktop app browses YouTube Music playlists natively.
          </p>
        </div>
      </div>
    </div>
  );
}
