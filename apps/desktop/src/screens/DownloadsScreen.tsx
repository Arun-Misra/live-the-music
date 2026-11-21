import { useMemo, useState } from "react";
import { EmptyState } from "../components/EmptyState";
import { HeaderAction } from "../components/ExpressiveHeader";
import { Icon } from "../components/Icon";
import { PortPage } from "../components/PortPage";
import { getTracks } from "../data/catalogue";
import type { Track } from "../data/types";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { useUi } from "../state/ui";
import "./DownloadsScreen.css";

const FILTERS = ["All", "Songs"] as const;
/** Preview stand-in for Compose's settings.downloadDir. */
const DOWNLOAD_DIR = "Downloads";

/** Approximate lossless file size for the bundled preview rows (no disk scan). */
function downloadSize(track: Track): string {
  const mb = (track.durationMs / 1000) * 0.14;
  return `${mb.toFixed(1)} MB`;
}

/**
 * Downloads — port of `DownloadsPortScreen`: folder-level header action, the
 * All/Songs chips and the downloaded-file rows with their sizes.
 *
 * This build has no file-system scan; the list is driven by the preview
 * download toggles from the library state, and the folder action says so.
 */
export function DownloadsScreen() {
  const { pop } = useNavigation();
  const { library } = useLibrary();
  const { toast } = useUi();
  const [filter, setFilter] = useState<(typeof FILTERS)[number]>("All");

  const tracks = useMemo(() => getTracks(library.downloadedIds), [library.downloadedIds]);

  const openFolder = () => toast("Opening the download folder needs the native shell");

  return (
    <PortPage
      title="Downloads"
      subtitle={
        tracks.length === 0
          ? `No downloaded files in ${DOWNLOAD_DIR}`
          : `${tracks.length} songs in ${DOWNLOAD_DIR}`
      }
      onBack={pop}
      actions={<HeaderAction icon="download" label="Open download folder" onClick={openFolder} />}
    >
      <div className="downloads-scroll">
        <div className="downloads-filters">
          {FILTERS.map((label) => (
            <button
              key={label}
              type="button"
              className={filter === label ? "downloads-chip selected" : "downloads-chip"}
              onClick={() => setFilter(label)}
            >
              {label}
            </button>
          ))}
        </div>

        {tracks.length === 0 ? (
          <EmptyState
            icon="download"
            title="No downloads yet"
            body="Download a track from the player or a track menu; files land in the folder set in Settings."
            primaryLabel="Open folder"
            onPrimary={openFolder}
          />
        ) : null}

        {tracks.map((track) => (
          <div key={track.id} className="downloads-row">
            <span className="downloads-row-art" aria-hidden="true">
              <Icon name="music-note" size={22} />
            </span>
            <span className="downloads-row-text">
              <span className="downloads-row-title truncate">{track.title}</span>
              <span className="downloads-row-sub truncate">
                {[track.artist, track.album].filter(Boolean).join(" · ") || "Downloaded file"}
              </span>
            </span>
            <span className="downloads-row-meta">{downloadSize(track)}</span>
            <button
              type="button"
              className="downloads-row-menu"
              aria-label={`Download options for ${track.title}`}
              onClick={openFolder}
            >
              <Icon name="more-vert" size={20} />
            </button>
          </div>
        ))}

        {tracks.length > 0 ? (
          <p className="downloads-footnote">
            Preview download list · this build does not scan a folder on disk yet.
          </p>
        ) : null}
      </div>
    </PortPage>
  );
}
