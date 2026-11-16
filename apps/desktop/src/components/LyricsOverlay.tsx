import { useEffect, useRef } from "react";
import { Icon } from "./Icon";
import { useUi } from "../state/ui";
import { lyricsFor } from "../data/lyrics";
import type { Track } from "../data/types";
import "./LyricsOverlay.css";

export type LyricsOverlayProps = {
  open: boolean;
  track: Track | null;
  positionMs: number;
  /** Positive values move the highlight earlier. */
  offsetMs?: number;
  onClose: () => void;
  onSeek: (positionMs: number) => void;
  onOpenOffset?: () => void;
};

/**
 * Full-screen lyrics pane — port of the `PortLyricsPane` layer in
 * `NowPlayingScenePort`: dimmed backdrop, large centred lines, the current line
 * highlighted and click-to-seek.
 *
 * Lines are preview text; the native synced lyrics provider is not connected.
 */
export function LyricsOverlay({
  open,
  track,
  positionMs,
  offsetMs = 0,
  onClose,
  onSeek,
  onOpenOffset,
}: LyricsOverlayProps) {
  const lines = lyricsFor(track);
  const { settings, updateSettings } = useUi();
  const listRef = useRef<HTMLDivElement | null>(null);
  const activeRef = useRef<HTMLButtonElement | null>(null);

  const shifted = positionMs + offsetMs;
  const activeIndex = lines.reduce(
    (found, line, index) => (line.timeMs <= shifted ? index : found),
    0,
  );

  useEffect(() => {
    if (open && activeRef.current) {
      activeRef.current.scrollIntoView({ block: "center", behavior: "smooth" });
    }
  }, [open, activeIndex]);

  if (!open) return null;

  return (
    <div className="lyrics-overlay" onClick={onClose}>
      <div className="lyrics-pane" onClick={(event) => event.stopPropagation()}>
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

        <div className="lyrics-scroll" ref={listRef}>
          {lines.length === 0 ? (
            <p className="lyrics-empty">Nothing playing, so there are no lyrics to show.</p>
          ) : (
            lines.map((line, index) => {
              const distance = Math.abs(index - activeIndex);
              const size = index === activeIndex ? 30 : distance === 1 ? 22 : 19;
              const alpha =
                index === activeIndex ? 1 : distance === 1 ? 0.55 : distance === 2 ? 0.36 : 0.22;
              return (
                <button
                  key={`${line.timeMs}-${index}`}
                  ref={index === activeIndex ? activeRef : undefined}
                  type="button"
                  className={index === activeIndex ? "lyrics-line active" : "lyrics-line"}
                  style={{
                    fontSize: `${size}px`,
                    lineHeight: `${Math.round(size * 1.25)}px`,
                    opacity: alpha,
                  }}
                  onClick={() => onSeek(line.timeMs)}
                >
                  {line.text}
                </button>
              );
            })
          )}
        </div>

        <p className="lyrics-note">
          Preview lyrics · the desktop app loads synced lyrics from the native provider.
        </p>
      </div>
    </div>
  );
}
