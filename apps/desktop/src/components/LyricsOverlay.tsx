import { useState } from "react";
import { Icon } from "./Icon";
import { LyricsSettingsDialog, LyricsShareDialog } from "./LyricsToolsDialog";
import { useUi } from "../state/ui";
import type { Track } from "../data/types";
import { LyricsPane } from "./LyricsPane";
import "./LyricsOverlay.css";

export type LyricsOverlayProps = {
  open: boolean;
  track: Track | null;
  positionMs: number;
  /** Positive values move the highlight earlier. */
  offsetMs?: number;
  busy?: boolean;
  error?: string | null;
  instrumental?: boolean;
  plainText?: string | null;
  onClose: () => void;
  onSeek: (positionMs: number) => void;
  onOpenOffset?: () => void;
  onRetry?: () => void;
};

/**
 * Full-screen lyrics overlay. Keeps the header and provider tools and delegates
 * the lyrics body (loading, empty/error, plain and synced lines with syllable
 * colouring and click-to-seek) to the ported `LyricsPane`.
 */
export function LyricsOverlay({
  open,
  track,
  positionMs,
  offsetMs = 0,
  busy = false,
  error = null,
  instrumental = false,
  plainText = null,
  onClose,
  onSeek,
  onOpenOffset,
  onRetry,
}: LyricsOverlayProps) {
  const { settings, updateSettings } = useUi();
  const [toolsOpen, setToolsOpen] = useState(false);
  const [shareOpen, setShareOpen] = useState(false);
  const [source, setSource] = useState("Synced lyrics");
  const [fontScale, setFontScale] = useState(1);
  const [translated, setTranslated] = useState(false);
  const [romanized, setRomanized] = useState(false);

  if (!open) return null;

  return (
    <div className="lyrics-overlay" onClick={onClose}>
      <div className="lyrics-overlay-card" onClick={(event) => event.stopPropagation()}>
        <header className="lyrics-head">
          <div className="lyrics-head-text">
            <h2>{track?.title ?? "Nothing playing"}</h2>
            <p>{track?.artist ?? "Lyrics"}</p>
          </div>
          {onOpenOffset ? (
            <button type="button" className="lyrics-sync" onClick={onOpenOffset}>
              Sync
            </button>
          ) : null}
          <button type="button" className="lyrics-tool" onClick={() => setToolsOpen(true)}>
            Settings
          </button>
          <button type="button" className="lyrics-tool" onClick={() => setShareOpen(true)}>
            Share
          </button>
          <button type="button" className="scene-glass" aria-label="Close lyrics" onClick={onClose}>
            <Icon name="close" size={20} />
          </button>
        </header>

        <div className="lyrics-providers">
          {(["local", "online"] as const).map((provider) => (
            <button
              key={provider}
              type="button"
              className={
                settings.lyricsProvider === provider
                  ? "lyrics-provider selected"
                  : "lyrics-provider"
              }
              onClick={() => updateSettings({ lyricsProvider: provider })}
            >
              {provider === "local" ? "Local files" : "Online"}
            </button>
          ))}
        </div>

        <LyricsPane
          track={track}
          positionMs={positionMs}
          offsetMs={offsetMs}
          busy={busy}
          error={error}
          instrumental={instrumental}
          plainText={plainText}
          onSeek={onSeek}
          onRetry={onRetry}
        />
      </div>

      <LyricsSettingsDialog
        open={toolsOpen}
        source={source}
        onSource={setSource}
        fontScale={fontScale}
        onFontScale={setFontScale}
        translated={translated}
        onTranslated={setTranslated}
        romanized={romanized}
        onRomanized={setRomanized}
        onClose={() => setToolsOpen(false)}
      />
      <LyricsShareDialog open={shareOpen} onClose={() => setShareOpen(false)} />
    </div>
  );
}
