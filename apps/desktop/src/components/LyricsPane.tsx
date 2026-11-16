import { useEffect, useRef } from "react";
import { lyricsFor } from "../data/lyrics";
import type { Track } from "../data/types";
import "./LyricsPane.css";

export type LyricsPaneSyllable = {
  timeMs: number;
  durationMs?: number;
  text: string;
  isBackground?: boolean;
};

export type LyricsPaneLine = {
  timeMs: number;
  durationMs?: number;
  text: string;
  syllables?: LyricsPaneSyllable[];
  isBackground?: boolean;
};

export type LyricsPaneData = {
  lines?: LyricsPaneLine[];
  plainLyrics?: string | null;
  instrumental?: boolean;
};

export type LyricsPaneProps = {
  /** Track used to derive preview lyrics when `lyrics` is not supplied. */
  track?: Track | null;
  /** Compose-style lyrics payload. `null` means "no lyrics loaded". */
  lyrics?: LyricsPaneData | null;
  busy?: boolean;
  error?: string | null;
  instrumental?: boolean;
  plainText?: string | null;
  positionMs?: number;
  /** Positive values move the highlight earlier. */
  offsetMs?: number;
  fontScale?: number;
  isPlaying?: boolean;
  onSeek?: (positionMs: number) => void;
  onRetry?: () => void;
  className?: string;
};

const PREVIEW_TRACK: Track = {
  id: "preview",
  title: "Preview track",
  artist: "LastWave",
  album: "Preview",
  durationMs: 180_000,
  seed: "lastwave",
};

function addSyllables(lines: { timeMs: number; text: string }[]): LyricsPaneLine[] {
  return lines.map((line, index) => {
    const next = lines[index + 1]?.timeMs ?? line.timeMs + 4000;
    const words = line.text.split(/\s+/).filter(Boolean);
    const span = Math.max(1000, next - line.timeMs);
    const step = words.length > 0 ? span / words.length : span;
    const syllables: LyricsPaneSyllable[] = words.map((word, wordIndex) => ({
      timeMs: Math.round(line.timeMs + step * wordIndex),
      text: word,
    }));
    return { timeMs: line.timeMs, text: line.text, syllables };
  });
}

function currentLyricIndex(lines: LyricsPaneLine[], positionMs: number): number {
  if (lines.length === 0) return -1;
  let index = -1;
  for (let i = 0; i < lines.length; i += 1) {
    if (lines[i].timeMs <= positionMs) index = i;
    else break;
  }
  return index;
}

/**
 * Synced lyrics pane — port of the `PortLyricsPane` layer in
 * `PortLyricsView.kt`: loading, empty/error with retry, instrumental,
 * plain/unsynced and synced lines with distance styling and syllable
 * colouring. UI only — lyrics are preview data.
 */
export function LyricsPane({
  track,
  lyrics,
  busy = false,
  error = null,
  instrumental = false,
  plainText = null,
  positionMs = 0,
  offsetMs = 0,
  fontScale = 1,
  isPlaying = false,
  onSeek,
  onRetry,
  className,
}: LyricsPaneProps) {
  void isPlaying;
  const hasTrackProp = track !== undefined;
  const hasLyricsProp = lyrics !== undefined;

  const stateRequested =
    Boolean(busy) ||
    Boolean(instrumental) ||
    Boolean(plainText && plainText.trim()) ||
    Boolean(error && error.trim()) ||
    lyrics === null;

  const previewTrack =
    !hasTrackProp && !hasLyricsProp && !stateRequested
      ? PREVIEW_TRACK
      : track === undefined
        ? null
        : track;

  const previewLines = previewTrack ? addSyllables(lyricsFor(previewTrack)) : [];

  const lyricsObject: LyricsPaneData | null = hasLyricsProp
    ? lyrics ?? null
    : previewTrack
      ? { lines: previewLines, plainLyrics: plainText, instrumental }
      : null;

  const resolvedInstrumental = hasLyricsProp
    ? Boolean(lyricsObject?.instrumental)
    : instrumental;
  const resolvedPlainText = hasLyricsProp
    ? (lyricsObject?.plainLyrics ?? null)
    : plainText;

  const lines = lyricsObject?.lines ?? [];
  const syncedLines = lines.filter((line) => (line.timeMs ?? 0) > 0);

  const shifted = positionMs + offsetMs;
  const currentIndex = currentLyricIndex(syncedLines, shifted);

  const listRef = useRef<HTMLDivElement | null>(null);
  const activeRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (currentIndex >= 0 && activeRef.current) {
      activeRef.current.scrollIntoView({ block: "center", behavior: "smooth" });
    }
  }, [currentIndex, syncedLines.length]);

  const classes = ["lyrics-pane"];
  if (className) classes.push(className);

  if (busy) {
    return (
      <div className={classes.join(" ")}>
        <div className="lyrics-loading">
          <span className="lyrics-spinner" aria-hidden="true" />
          <p>Finding lyrics…</p>
        </div>
      </div>
    );
  }

  if (syncedLines.length === 0) {
    if (resolvedInstrumental || instrumental) {
      return (
        <div className={classes.join(" ")}>
          <div className="lyrics-empty-block">
            <p className="lyrics-empty instrumental">Instrumental</p>
            <p className="lyrics-empty">This track has no lyrics.</p>
          </div>
        </div>
      );
    }
    const hasPlain =
      Boolean(resolvedPlainText && resolvedPlainText.trim()) ||
      Boolean(plainText && plainText.trim()) ||
      lines.length > 0;
    if (!hasPlain) {
      return (
        <div className={classes.join(" ")}>
          <div className="lyrics-empty-block">
            <p className="lyrics-empty">
              {error?.trim() || "No lyrics found for this track."}
            </p>
            {onRetry ? (
              <button type="button" className="lyrics-retry" onClick={onRetry}>
                Try again
              </button>
            ) : null}
          </div>
        </div>
      );
    }
    const plainSource =
      resolvedPlainText && resolvedPlainText.trim()
        ? resolvedPlainText
        : plainText && plainText.trim()
          ? plainText
          : lines.map((line) => line.text).join("\n");
    return (
      <div className={classes.join(" ")}>
        <div className="lyrics-plain">
          <p>{plainSource}</p>
          <p className="lyrics-unsynced">Unsynced lyrics</p>
        </div>
      </div>
    );
  }

  return (
    <div className={classes.join(" ")}>
      <div className="lyrics-scroll" ref={listRef}>
        {syncedLines.map((line, index) => {
          const active = index === currentIndex;
          const distance = Math.abs(index - currentIndex);
          const alpha =
            active ? 1 : distance === 1 ? 0.55 : distance === 2 ? 0.36 : 0.22;
          const size = (active ? 30 : distance === 1 ? 22 : 19) * fontScale;
          const hasSyllables = Boolean(line.syllables && line.syllables.length > 0);
          const activeText =
            active && hasSyllables ? (
              <>
                {line.syllables!
                  .filter((syllable) => !syllable.isBackground)
                  .map((syllable, syllableIndex) => (
                    <span
                      key={syllableIndex}
                      style={{
                        color:
                          shifted >= syllable.timeMs
                            ? "#ffffff"
                            : "rgba(255, 255, 255, 0.52)",
                      }}
                    >
                      {syllableIndex > 0 ? " " : ""}
                      {syllable.text}
                    </span>
                  ))}
              </>
            ) : null;

          return (
            <button
              key={`${line.timeMs}-${index}`}
              ref={active ? activeRef : undefined}
              type="button"
              className={active ? "lyrics-line active" : "lyrics-line"}
              style={{
                fontSize: `${size}px`,
                lineHeight: `${Math.round(size * 1.25)}px`,
                opacity: alpha,
              }}
              onClick={() => onSeek?.(line.timeMs)}
            >
              {activeText !== null ? activeText : line.text}
              {line.isBackground && active ? (
                <span className="lyrics-backing">backing vocal</span>
              ) : null}
            </button>
          );
        })}
      </div>
      <p className="lyrics-note">
        Preview lyrics · the desktop app loads synced lyrics from the native
        provider.
      </p>
    </div>
  );
}

// Compatibility aliases for the Compose names.
export const PortLyricsPane = LyricsPane;
export const PortLyricsView = LyricsPane;
export default LyricsPane;