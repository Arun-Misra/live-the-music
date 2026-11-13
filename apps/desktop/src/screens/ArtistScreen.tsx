import { useMemo } from "react";
import { Artwork } from "../components/Artwork";
import { EmptyState } from "../components/EmptyState";
import { ExpressiveHeader } from "../components/ExpressiveHeader";
import { Icon } from "../components/Icon";
import { TrackActionsButton } from "../components/TrackActionsButton";
import { albums as catalogueAlbums, getArtist, getTracks } from "../data/catalogue";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./ArtistScreen.css";

function formatListeners(value: number): string {
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1).replace(/\.0$/, "")}M monthly listeners`;
  if (value >= 1_000) return `${Math.round(value / 1_000)}K monthly listeners`;
  return `${value} monthly listeners`;
}

/**
 * Artist detail — port of `ArtistDetailPortScreen`: the wide motion banner
 * (static gradient stands in for the canvas clip), circular portrait, counts,
 * Artist radio, top tracks and the album shelf.
 *
 * The Compose screen resolves artists through the search transport and streams
 * a canvas clip; this build reads the bundled catalogue artist.
 */
export function ArtistScreen({ artistId, onBack }: { artistId: string; onBack: () => void }) {
  const { push } = useNavigation();
  const { playQueue, currentTrack, isPlayingId } = usePlayer();
  const { toast } = useUi();
  const artist = getArtist(artistId);
  const tracks = useMemo(() => (artist ? getTracks(artist.topTrackIds) : []), [artist]);
  const albums = useMemo(
    () => (artist ? catalogueAlbums.filter((album) => album.artist === artist.name) : []),
    [artist],
  );

  if (!artist) {
    return (
      <div className="artist-screen">
        <ExpressiveHeader title="Artist" onBack={onBack} />
        <EmptyState
          fill
          icon="person"
          title="Artist not found"
          body="This artist is not part of the bundled preview catalogue."
        />
      </div>
    );
  }

  return (
    <div className="artist-screen">
      <div className="artist-inner">
        <ExpressiveHeader title={artist.name} subtitle="Artist" onBack={onBack} />

        <div className="artist-scroll">
          <div className="artist-banner">
            <Artwork seed={artist.seed} radius="22px" style={{ width: "100%", height: 220 }} />
            <span className="artist-banner-scrim" aria-hidden="true" />
          </div>

          <div className="artist-head">
            <Artwork
              seed={artist.seed}
              radius="50%"
              icon="person"
              style={{ width: 132, height: 132, flex: "none" }}
            />
            <div className="artist-head-text">
              <p className="artist-count">
                {tracks.length} songs · {albums.length} albums
              </p>
              <p className="artist-listeners">{formatListeners(artist.monthlyListeners)}</p>
              <button
                type="button"
                className="btn btn-filled artist-radio"
                disabled={tracks.length === 0}
                onClick={() => playQueue(tracks, 0, `${artist.name} radio`)}
              >
                <Icon name="graphic-eq" size={18} />
                Artist radio
              </button>
            </div>
          </div>

          <p className="artist-bio">{artist.bio}</p>
          <div className="artist-genres">
            {artist.genres.map((genre) => (
              <span key={genre} className="artist-genre">
                {genre}
              </span>
            ))}
          </div>

          <h2 className="artist-section">Top tracks</h2>
          {tracks.length === 0 ? (
            <p className="artist-empty">Nothing playable found for this artist.</p>
          ) : null}

          <div className="artist-tracks">
            {tracks.map((track, index) => (
              <div
                key={track.id}
                className={currentTrack?.id === track.id ? "artist-row active" : "artist-row"}
                role="button"
                tabIndex={0}
                onClick={() => playQueue(tracks, index, artist.name)}
                onKeyDown={(event) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    playQueue(tracks, index, artist.name);
                  }
                }}
              >
                <Artwork
                  seed={track.seed}
                  playing={isPlayingId(track.id)}
                  radius="12px"
                  style={{ width: 52, height: 52, flex: "none" }}
                />
                <span className="artist-row-text">
                  <span className="artist-row-title truncate">{track.title}</span>
                  <span className="artist-row-sub truncate">
                    {[track.artist, track.album].filter(Boolean).join(" · ")}
                  </span>
                </span>
                <TrackActionsButton track={track} size="small" />
              </div>
            ))}
          </div>

          {albums.length > 0 ? (
            <>
              <h2 className="artist-section">Albums</h2>
              <div className="artist-albums">
                {albums.map((album) => (
                  <button
                    key={album.id}
                    type="button"
                    className="artist-album"
                    onClick={() => push("album", { id: album.id })}
                  >
                    <Artwork seed={album.seed} radius="8px" style={{ width: 132, height: 132 }} />
                    <span className="artist-album-title truncate">{album.title}</span>
                  </button>
                ))}
              </div>
            </>
          ) : null}

          <div className="artist-manage">
            <button
              type="button"
              className="btn btn-outlined"
              onClick={() => toast("Artist following needs the native account bridge")}
            >
              Follow artist
            </button>
          </div>

          <p className="artist-footnote">
            Bundled preview artist · radio, canvas clips and following need the native transport.
          </p>
        </div>
      </div>
    </div>
  );
}
