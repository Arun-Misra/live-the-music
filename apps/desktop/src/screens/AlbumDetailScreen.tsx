import { useMemo } from "react";
import { Artwork } from "../components/Artwork";
import { EmptyState } from "../components/EmptyState";
import { ExpressiveHeader, HeaderAction } from "../components/ExpressiveHeader";
import { Icon } from "../components/Icon";
import { TrackActionsButton } from "../components/TrackActionsButton";
import { albumTracks, getAlbum, getArtistByName } from "../data/catalogue";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import "./AlbumDetailScreen.css";

/**
 * Album detail — port of `AlbumDetailPortScreen`: 164px art, title/metadata,
 * Play, and the numbered track list with the shared actions menu.
 *
 * The Compose screen resolves albums through the search transport; this build
 * reads the bundled catalogue album of the same id.
 */
export function AlbumDetailScreen({ albumId, onBack }: { albumId: string; onBack: () => void }) {
  const { push } = useNavigation();
  const { playQueue, currentTrack, isPlayingId } = usePlayer();
  const album = getAlbum(albumId);
  const tracks = useMemo(() => (album ? albumTracks(album) : []), [album]);
  const artist = album ? getArtistByName(album.artist) : undefined;

  if (!album) {
    return (
      <div className="album-detail-screen">
        <ExpressiveHeader title="Album" onBack={onBack} />
        <EmptyState
          fill
          icon="album"
          title="Album not found"
          body="This album is not part of the bundled preview catalogue."
        />
      </div>
    );
  }

  return (
    <div className="album-detail-screen">
      <div className="album-detail-inner">
        <ExpressiveHeader
          title={album.title}
          subtitle={album.artist}
          onBack={onBack}
          actions={
            <>
              <HeaderAction
                icon="play-arrow"
                label="Play album"
                onClick={() => tracks.length > 0 && playQueue(tracks, 0, album.title)}
              />
              <HeaderAction
                icon="shuffle"
                label="Shuffle album"
                onClick={() =>
                  tracks.length > 0 &&
                  playQueue([...tracks].sort(() => Math.random() - 0.5), 0, album.title)
                }
              />
            </>
          }
        />

        <div className="album-detail-scroll">
          <div className="album-detail-hero">
            <Artwork
              seed={album.seed}
              radius="8px"
              style={{ width: 164, height: 164, flex: "none" }}
            />
            <div className="album-detail-hero-text">
              <h2 className="album-detail-title clamp-2">{album.title}</h2>
              <p className="album-detail-meta">
                {[album.artist, album.year ? String(album.year) : "", `${tracks.length} songs`]
                  .filter(Boolean)
                  .join(" · ")}
              </p>
              <button
                type="button"
                className="btn btn-filled album-detail-play"
                disabled={tracks.length === 0}
                onClick={() => playQueue(tracks, 0, album.title)}
              >
                <Icon name="play-arrow" size={18} filled />
                Play
              </button>
            </div>
          </div>

          {tracks.length === 0 ? (
            <EmptyState icon="album" title="No tracks found for this album" />
          ) : null}

          <div className="album-detail-tracks">
            {tracks.map((track, index) => (
              <div
                key={track.id}
                className={currentTrack?.id === track.id ? "album-detail-row active" : "album-detail-row"}
                role="button"
                tabIndex={0}
                onClick={() => playQueue(tracks, index, album.title)}
                onKeyDown={(event) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    playQueue(tracks, index, album.title);
                  }
                }}
              >
                <span className="album-detail-index">{index + 1}</span>
                <span className="album-detail-row-text">
                  <span className="album-detail-row-title truncate">{track.title}</span>
                  <span className="album-detail-row-artist truncate">{track.artist}</span>
                </span>
                {isPlayingId(track.id) ? (
                  <span className="album-detail-playing" aria-label="Playing" />
                ) : null}
                <TrackActionsButton track={track} size="small" />
              </div>
            ))}
          </div>

          <button
            type="button"
            className="album-detail-artist-link"
            disabled={!artist}
            onClick={() => artist && push("artist", { id: artist.id })}
          >
            <Icon name="person-outline" size={16} />
            {album.artist}
          </button>

          <p className="album-detail-footnote">
            Bundled preview album · the desktop app resolves albums through the native search
            transport.
          </p>
        </div>
      </div>
    </div>
  );
}
