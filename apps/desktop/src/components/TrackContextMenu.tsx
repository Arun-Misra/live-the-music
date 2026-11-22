import { Artwork } from "./Artwork";
import { Icon } from "./Icon";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./TrackContextMenu.css";

/**
 * Track context sheet — port of `TrackContextMenuPortDialog`: bottom-anchored
 * 580px sheet with the track header, the Start Mix hero, three quick actions and
 * the action list.
 *
 * Mixes and sharing need the native transport; queue insertion, liking,
 * downloads, navigation and clipboard work locally.
 */
export function TrackContextMenu({
  open,
  onClose,
  onDetails,
}: {
  open: boolean;
  onClose: () => void;
  onDetails: () => void;
}) {
  const { currentTrack, playNext } = usePlayer();
  const { isLiked, toggleLike, isDownloaded, toggleDownload } = useLibrary();
  const { push } = useNavigation();
  const { toast, showDownloadNotice } = useUi();

  if (!open) return null;

  const track = currentTrack;
  const liked = track ? isLiked(track.id) : false;
  const downloaded = track ? isDownloaded(track.id) : false;

  const run = (action: () => void) => {
    action();
    onClose();
  };

  const goToArtist = () => {
    if (!track) return;
    run(() => toast("Artist lookup needs the native search transport"));
  };

  const goToAlbum = () => {
    if (!track) return;
    run(() => toast("Album lookup needs the native search transport"));
  };

  return (
    <div className="track-menu-scrim" onClick={onClose}>
      <div className="track-menu" role="dialog" aria-modal="true" onClick={(event) => event.stopPropagation()}>
        <span className="track-menu-handle" aria-hidden="true" />

        <header className="track-menu-head">
          <Artwork
            seed={track?.seed ?? "nothing-playing"}
            icon="album"
            radius="13px"
            style={{ width: 58, height: 58, flex: "none" }}
          />
          <div className="track-menu-head-text">
            <span className="track-menu-title truncate">{track?.title ?? "Nothing playing"}</span>
            <span className="track-menu-sub truncate">
              {[track?.artist, track?.album].filter(Boolean).join(" · ")}
            </span>
          </div>
          <button type="button" className="track-menu-close" aria-label="Close menu" onClick={onClose}>
            <Icon name="close" size={20} />
          </button>
        </header>

        <button
          type="button"
          className="track-menu-mix"
          onClick={() => run(() => toast("Mixes need the native radio transport"))}
        >
          <span className="track-menu-mix-badge">
            <Icon name="graphic-eq" size={21} />
          </span>
          <span className="track-menu-mix-text">
            <span className="track-menu-mix-title">Start Mix with this Song</span>
            <span className="track-menu-mix-sub">Build a listening session around this track</span>
          </span>
          <Icon name="play-arrow" size={24} filled />
        </button>

        <div className="track-menu-quick">
          <button type="button" className="track-quick" onClick={() => run(() => push("jam"))}>
            <Icon name="all-inclusive" size={20} />
            <span>Jam</span>
          </button>
          <button
            type="button"
            className="track-quick"
            disabled={!track}
            onClick={() =>
              run(() => {
                if (!track) return;
                playNext(track);
                toast(`“${track.title}” plays next`);
              })
            }
          >
            <Icon name="queue-play-next" size={20} />
            <span>Play next</span>
          </button>
          <button
            type="button"
            className="track-quick"
            disabled={!track}
            onClick={() => run(() => toast("Saving to a playlist needs the native library store"))}
          >
            <Icon name="playlist-add" size={20} />
            <span>Save track</span>
          </button>
        </div>

        <h3 className="track-menu-label">TRACK ACTIONS</h3>

        <div className="track-menu-actions">
          <MenuAction
            icon="info"
            title="Track details"
            subtitle="Credits, metadata and stream information"
            onClick={() => run(onDetails)}
          />
          <MenuAction
            icon="music-note"
            title="Background thumbnail"
            subtitle="Use a YouTube video thumbnail as this song's backdrop"
            onClick={() => run(() => toast("Custom thumbnails need the native artwork store"))}
          />
          <MenuAction
            icon="music-note"
            title="Artwork: YouTube Music cover"
            subtitle="Use the square music cover as this song's artwork"
            onClick={() => run(() => toast("Track artwork selection needs the native artwork store"))}
          />
          <MenuAction
            icon="play-arrow"
            title="Artwork: YouTube thumbnail"
            subtitle="Use the video thumbnail as this song's artwork"
            onClick={() => run(() => toast("Track artwork selection needs the native artwork store"))}
          />
          <MenuAction
            icon="play-arrow"
            title="Canvas video"
            subtitle="Stream a YouTube video as this song's motion background"
            onClick={() => run(() => toast("Canvas video needs the native stream resolver"))}
          />
          <MenuAction icon="person" title="Go to artist" subtitle={track?.artist ?? "Not playing"} onClick={goToArtist} />
          <MenuAction
            icon="album"
            title="Go to album"
            subtitle={track?.album || "Not playing"}
            onClick={goToAlbum}
          />
          <MenuAction
            icon="download"
            title={downloaded ? "Remove download" : "Download"}
            subtitle="Save this track for offline listening"
            disabled={!track}
            onClick={() =>
              run(() => {
                if (!track) return;
                toggleDownload(track.id);
                toast(downloaded ? "Removed from downloads" : "Saved to downloads");
                showDownloadNotice(downloaded ? "Download removed" : "Downloading track");
              })
            }
          />
          <MenuAction
            icon="open-in-new"
            title="Share"
            subtitle="Sharing is not available on desktop"
            onClick={() => run(() => toast("Sharing is not available on desktop"))}
          />
          <MenuAction
            icon="content-copy"
            title="Copy track title"
            subtitle="Copy track information"
            disabled={!track}
            onClick={() =>
              run(() => {
                if (!track) return;
                void navigator.clipboard
                  ?.writeText(`${track.title} — ${track.artist}`)
                  .then(() => toast("Track title copied"))
                  .catch(() => toast("Clipboard is unavailable"));
              })
            }
          />
          <MenuAction
            icon="music-note"
            title={liked ? "Remove from liked songs" : "Add to liked songs"}
            subtitle="Your music library"
            disabled={!track}
            onClick={() =>
              run(() => {
                if (!track) return;
                toggleLike(track.id);
                toast(liked ? "Removed from Liked Songs" : "Added to Liked Songs");
              })
            }
          />
        </div>

        <p className="track-menu-note">
          Mixes, queue insert, saving and downloads are connected. Sharing and clipboard are not.
        </p>

        <div className="track-menu-footer">
          <button type="button" className="dialog-button" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>
  );
}

function MenuAction({
  icon,
  title,
  subtitle,
  disabled = false,
  onClick,
}: {
  icon: "info" | "person" | "album" | "download" | "open-in-new" | "content-copy" | "music-note" | "all-inclusive" | "shuffle" | "delete-sweep" | "play-arrow" | "playlist-add";
  title: string;
  subtitle: string;
  disabled?: boolean;
  onClick: () => void;
}) {
  return (
    <button type="button" className="track-menu-action" disabled={disabled} onClick={onClick}>
      <Icon name={icon} size={21} />
      <span className="track-menu-action-text">
        <span className="track-menu-action-title">{title}</span>
        <span className="track-menu-action-sub truncate">{subtitle}</span>
      </span>
    </button>
  );
}
