import { Artwork } from "./Artwork";
import { Dialog, DialogButton } from "./Dialog";
import { Icon } from "./Icon";
import { usePlayer } from "../state/player";
import "./TrackDetailsDialog.css";

function formatDuration(ms: number): string {
  if (ms <= 0) return "—";
  const total = Math.floor(ms / 1000);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`
    : `${minutes}:${String(seconds).padStart(2, "0")}`;
}

/**
 * Track details — port of `TrackDetailsPortDialog`: cover preview, stream and
 * audio specs, metadata rows and the resolution note.
 *
 * Stream specs stay "not resolved" until the native engine reports them.
 */
export function TrackDetailsDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { currentTrack } = usePlayer();

  return (
    <Dialog
      open={open}
      wide
      title="Track details"
      onClose={onClose}
      actions={<DialogButton onClick={onClose}>Done</DialogButton>}
    >
      <div className="details-dialog">
        <div className="details-head">
          <Icon name="graphic-eq" size={20} />
          <div>
            <h3>{[currentTrack?.title, currentTrack?.artist].filter(Boolean).join(" · ") || "Nothing playing"}</h3>
            <p>Credits, metadata and stream information</p>
          </div>
        </div>

        <Artwork
          seed={currentTrack?.seed ?? "nothing-playing"}
          icon="album"
          radius="18px"
          style={{ width: "100%", height: 112 }}
        />

        <h4 className="details-label">Stream &amp; audio specs</h4>
        <SpecRow label="Quality" value="Not resolved" />
        <SpecRow label="Codec" value="Not resolved" />
        <SpecRow label="Resolution" value="Not resolved" />
        <SpecRow label="Bitrate" value="Not measured" />
        <SpecRow label="Duration" value={formatDuration(currentTrack?.durationMs ?? 0)} />

        <h4 className="details-label">Metadata</h4>
        <SpecRow label="Album" value={currentTrack?.album || "—"} />
        <SpecRow label="Artist" value={currentTrack?.artist || "—"} />
        <SpecRow label="Video id" value={currentTrack?.id || "—"} />
        <SpecRow label="Motion artwork" value="Disabled" />
        <SpecRow label="Output" value="Not negotiated" />

        <p className="details-note">
          Values come from the active resolved stream and the negotiated output endpoint. The native
          audio engine is not connected in this build.
        </p>
      </div>
    </Dialog>
  );
}

function SpecRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="details-row">
      <span>{label}</span>
      <span className="details-value truncate">{value}</span>
    </div>
  );
}
