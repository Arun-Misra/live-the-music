import { Icon } from "./Icon";
import { useUi } from "../state/ui";
import "./DownloadProgressStrip.css";

/**
 * Floating download progress — port of the shell's `DraggableDownloadOverlay`
 * strip: a top-centre pill above every route with stage, progress and an
 * action label. The desktop engine owns real progress; this port shows the
 * preview state set by download actions.
 */
export function DownloadProgressStrip() {
  const { downloadNotice, clearDownloadNotice, toast } = useUi();

  if (!downloadNotice) return null;

  return (
    <button
      type="button"
      className="download-strip"
      onClick={() => {
        clearDownloadNotice();
        toast(downloadNotice.error ? "Download dismissed" : "Folder opening needs the native shell");
      }}
    >
      <Icon name="download" size={17} />
      <span className="download-strip-stage">{downloadNotice.stage}</span>
      <span className="download-strip-action">
        {downloadNotice.error ? "Dismiss" : "Open folder"}
      </span>
    </button>
  );
}
