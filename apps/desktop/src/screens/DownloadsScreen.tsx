import { useMemo, useState } from "react";
import { Artwork } from "../components/Artwork";
import { EmptyState } from "../components/EmptyState";
import { ExpressiveHeader, HeaderAction } from "../components/ExpressiveHeader";
import { MenuButton } from "../components/Menu";
import { getTracks } from "../data/catalogue";
import { formatTime } from "../lib/artwork";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./DownloadsScreen.css";

const FILTERS = ["All", "Songs"] as const;

/**
 * Downloads — port of `DownloadsPortScreen`: folder-level header action, the
 * All/Songs chips and the downloaded-file rows with their sizes.
 *
 * This build has no file-system scan; the list is driven by the preview
 * download toggles from the library state, and the folder action says so.
 */
export function DownloadsScreen() {
  const { pop } = useNavigation();
  const { playQueue, isPlayingId } = usePlayer();
  const { library, toggleDownload } = useLibrary();
  const { toast } = useUi();
  const [filter, setFilter] = useState<(typeof FILTERS)[number]>("All");

  const tracks = useMemo(() => getTracks(library.downloadedIds), [library.downloadedIds]);

  const openFolder = () => toast("Opening the download folder needs the native shell");

  return (
    <div className="downloads-screen">
      <div className="downloads-inner">
        <ExpressiveHeader
          title="Downloads"
          subtitle={
            tracks.length === 0
              ? "No downloaded files on this device"
              : `${tracks.length} saved songs on this device`
          }
          onBack={pop}
          actions={<HeaderAction icon="download" label="Open download folder" onClick={openFolder} />}
        />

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
              body="Save a track from any menu and it lands here. The native download folder is set in Settings."
              primaryLabel="Open folder"
              onPrimary={openFolder}
            />
          ) : null}

          {tracks.map((track, index) => (
            <div
              key={track.id}
              className="downloads-row"
              role="button"
              tabIndex={0}
              onClick={() => playQueue(tracks, index, "Downloads")}
              onKeyDown={(event) => {
                if (event.key === "Enter" || event.key === " ") {
                  event.preventDefault();
                  playQueue(tracks, index, "Downloads");
                }
              }}
            >
              <Artwork seed={track.seed} playing={isPlayingId(track.id)} radius="12px" style={{ width: 52, height: 52 }} />
              <span className="downloads-row-text">
                <span className="downloads-row-title truncate">{track.title}</span>
                <span className="downloads-row-sub truncate">
                  {[track.artist, track.album].filter(Boolean).join(" · ") || "Downloaded file"}
                </span>
              </span>
              <span className="downloads-row-meta">{formatTime(track.durationMs)}</span>
              <MenuButton
                size="small"
                label={`Download options for ${track.title}`}
                items={[
                  {
                    id: "open-folder",
                    label: "Open download folder",
                    icon: "download",
                    onSelect: openFolder,
                  },
                  {
                    id: "remove",
                    label: "Remove download",
                    icon: "delete-sweep",
                    danger: true,
                    divider: true,
                    onSelect: () => {
                      toggleDownload(track.id);
                      toast(`Removed “${track.title}” from downloads`);
                    },
                  },
                ]}
              />
            </div>
          ))}

          {tracks.length > 0 ? (
            <p className="downloads-footnote">
              Preview download list · this build does not scan a folder on disk yet.
            </p>
          ) : null}
        </div>
      </div>
    </div>
  );
}
