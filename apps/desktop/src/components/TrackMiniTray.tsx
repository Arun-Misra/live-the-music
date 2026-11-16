import { createPortal } from "react-dom";
import { Artwork } from "./Artwork";
import { Icon, type IconName } from "./Icon";
import "./TrackMiniTray.css";

export type TrackMiniTrayData = {
  title: string;
  artist: string;
  album?: string | null;
  artworkUrl?: string | null;
};

export type TrackMiniTrayActions = {
  play: () => void;
  playNext: () => void;
  addToQueue: () => void;
  download: () => void;
  addToPlaylist: () => void;
  openAlbum?: () => void;
  openArtist?: () => void;
};

export type TrackMiniTrayProps = {
  open: boolean;
  onClose: () => void;
  data: TrackMiniTrayData;
  actions: TrackMiniTrayActions;
};

type TrayActionProps = {
  icon: IconName;
  label: string;
  onClick: () => void;
};

function TrayAction({ icon, label, onClick }: TrayActionProps) {
  return (
    <button type="button" className="track-mini-tray-action" onClick={onClick}>
      <span className="track-mini-tray-action-icon">
        <Icon name={icon} size={20} />
      </span>
      <span className="track-mini-tray-action-label">{label}</span>
    </button>
  );
}

/**
 * Compact track tray — port of `PortTrackMiniTray`: a 420px rounded surface
 * with the track header and the play / queue / download / playlist / album /
 * artist actions. Presentation only; action callbacks come from the caller.
 */
export function TrackMiniTray({ open, onClose, data, actions }: TrackMiniTrayProps) {
  if (!open) return null;

  return createPortal(
    <div className="track-mini-tray-scrim" onClick={onClose}>
      <div
        className="track-mini-tray"
        role="dialog"
        aria-modal="true"
        aria-label={data.title}
        onClick={(event) => event.stopPropagation()}
      >
        <span className="track-mini-tray-handle" aria-hidden="true" />

        <div className="track-mini-tray-head">
          <Artwork
            seed={data.title || "track"}
            src={data.artworkUrl ?? null}
            icon="music-note"
            radius="12px"
            style={{ width: 48, height: 48, flex: "none" }}
          />
          <div className="track-mini-tray-head-text">
            <span className="track-mini-tray-title">{data.title}</span>
            <span className="track-mini-tray-artist">{data.artist}</span>
          </div>
        </div>

        <div className="track-mini-tray-actions">
          <TrayAction icon="play-arrow" label="Play" onClick={actions.play} />
          <TrayAction icon="queue-play-next" label="Play next" onClick={actions.playNext} />
          <TrayAction icon="queue-music" label="Add to queue" onClick={actions.addToQueue} />
          <TrayAction icon="download" label="Download" onClick={actions.download} />
          <TrayAction icon="playlist-add" label="Add to playlist" onClick={actions.addToPlaylist} />
          {data.album != null && actions.openAlbum ? (
            <TrayAction icon="album" label="Go to album" onClick={actions.openAlbum} />
          ) : null}
          {actions.openArtist ? (
            <TrayAction icon="person" label="Go to artist" onClick={actions.openArtist} />
          ) : null}
        </div>
      </div>
    </div>,
    document.body,
  );
}