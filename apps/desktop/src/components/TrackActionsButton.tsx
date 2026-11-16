import type { Track } from "../data/types";
import { useLibrary } from "../state/library";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import { MenuButton, type MenuItem } from "./Menu";

export type TrackActionsButtonProps = {
  track: Track;
  /** Adds the Details entry that opens the track sheet. */
  onDetails?: () => void;
  className?: string;
  size?: "small" | "regular";
};

/**
 * Overflow actions shared by every backend row — port of
 * `PortTrackActionsButton`: queue, radio, download and like. Actions that need
 * the native transport say so instead of pretending to run.
 */
export function TrackActionsButton({ track, onDetails, className, size }: TrackActionsButtonProps) {
  const { playNext, addToQueue } = usePlayer();
  const { isLiked, toggleLike, isDownloaded, toggleDownload } = useLibrary();
  const { toast, showDownloadNotice } = useUi();

  const liked = isLiked(track.id);
  const downloaded = isDownloaded(track.id);

  const items: MenuItem[] = [
    {
      id: "play-next",
      label: "Play next",
      icon: "queue-play-next",
      onSelect: () => {
        playNext(track);
        toast(`“${track.title}” plays next`);
      },
    },
    {
      id: "queue",
      label: "Add to queue",
      icon: "queue-music",
      onSelect: () => {
        addToQueue(track);
        toast(`Added “${track.title}” to the queue`);
      },
    },
    {
      id: "radio",
      label: "Start radio",
      icon: "all-inclusive",
      onSelect: () => toast("Radio needs the native stream resolver"),
    },
    {
      id: "download",
      label: downloaded ? "Remove download" : "Download",
      icon: "download",
      onSelect: () => {
        toggleDownload(track.id);
        toast(downloaded ? "Removed from downloads" : `Saved “${track.title}” to downloads`);
        showDownloadNotice(downloaded ? "Download removed" : `Downloading “${track.title}”`);
      },
    },
    {
      id: "like",
      label: liked ? "Remove from Liked Songs" : "Add to Liked Songs",
      icon: "favorite",
      divider: true,
      onSelect: () => {
        toggleLike(track.id);
        toast(liked ? "Removed from Liked Songs" : "Added to Liked Songs");
      },
    },
  ];

  if (onDetails) {
    items.push({
      id: "details",
      label: "Details",
      icon: "play-arrow",
      onSelect: onDetails,
    });
  }

  return (
    <MenuButton
      items={items}
      label={`Actions for ${track.title}`}
      className={className}
      size={size}
    />
  );
}
