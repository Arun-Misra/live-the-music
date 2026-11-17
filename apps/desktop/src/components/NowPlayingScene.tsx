import { useMemo, useState, type CSSProperties } from "react";
import { AnimatedPlayPauseIcon } from "./AnimatedPlayPauseIcon";
import { Artwork } from "./Artwork";
import { Icon, type IconName } from "./Icon";
import { LyricsOverlay } from "./LyricsOverlay";
import { Marquee } from "./Marquee";
import { LyricsOffsetDialog, SleepTimerDialog } from "./PlayerUtilityDialogs";
import { QueueOverlay } from "./QueueOverlay";
import { SignalPathDialog } from "./SignalPathDialog";
import { TrackContextMenu } from "./TrackContextMenu";
import { TrackDetailsDialog } from "./TrackDetailsDialog";
import { WavySeekBar } from "./WavySeekBar";
import { coverColors, formatTime } from "../lib/artwork";
import { useLibrary } from "../state/library";
import { useNavigation, TAB_LABELS, TAB_ORDER, type TabId } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./NowPlayingScene.css";

const TAB_ICONS: Record<TabId, IconName> = {
  feed: "home",
  stats: "leaderboard",
  playlists: "queue-music",
};

/**
 * Expanded player — port of `NowPlayingScenePort`. The layout keeps the Compose
 * scene geometry: cover at 7.3%/37.8%, title block at 25.5%/46.4%, action
 * cluster at 70%/55%, waveform at 66%, transport at 75.2% and the floating dock
 * at the bottom.
 *
 * Colours follow the cover palette, and every control is wired to the real
 * player state. Canvas artwork, stream quality and lyrics are labelled where the
 * native engine is not connected.
 */
export function NowPlayingScene({ onCollapse }: { onCollapse: () => void }) {
  const { currentTrack, player, progress, toggle, next, previous, seek, toggleShuffle, cycleRepeat } =
    usePlayer();
  const { isLiked, toggleLike } = useLibrary();
  const { tab, setTab } = useNavigation();
  const { sleepTimerRemainingMs, startSleepTimer, cancelSleepTimer, toast } = useUi();

  const [canvasOn, setCanvasOn] = useState(true);
  const [queueOpen, setQueueOpen] = useState(false);
  const [lyricsOpen, setLyricsOpen] = useState(false);
  const [lyricsOffset, setLyricsOffset] = useState(0);
  const [sleepOpen, setSleepOpen] = useState(false);
  const [offsetOpen, setOffsetOpen] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [detailsOpen, setDetailsOpen] = useState(false);
  const [signalOpen, setSignalOpen] = useState(false);

  const sleepMinutes = sleepTimerRemainingMs > 0 ? Math.round(sleepTimerRemainingMs / 60_000) : null;

  const colors = useMemo(
    () => coverColors(currentTrack?.seed ?? "lastwave"),
    [currentTrack?.seed],
  );

  const accent = colors.from;
  const accentLight = colors.via;
  const liked = currentTrack ? isLiked(currentTrack.id) : false;

  const sceneStyle = {
    "--np-accent": accent,
    "--np-accent-light": accentLight,
    "--np-accent-deep": colors.to,
    "--np-progress": `${Math.round(progress * 360)}deg`,
  } as CSSProperties;

  const goToTab = (id: TabId) => {
    setTab(id);
    onCollapse();
  };

  return (
    <div className={canvasOn ? "now-playing canvas-on" : "now-playing"} style={sceneStyle}>
      <div className="np-backdrop" aria-hidden="true">
        <Artwork
          seed={currentTrack?.seed ?? "lastwave"}
          className="np-backdrop-art"
          style={{ width: "100%", height: "100%", borderRadius: 0 }}
        />
        <span className="np-backdrop-scrim" />
        <span className="np-glow np-glow-one" />
        <span className="np-glow np-glow-two" />
        <span className="np-vignette" />
      </div>

      <div className="np-cover">
        <Artwork
          seed={currentTrack?.seed ?? "lastwave"}
          icon="music-note"
          radius="22px"
          style={{ width: "100%", height: "100%" }}
        />
      </div>

      <div className="np-info">
        <h1 className="np-title">
          <Marquee>{currentTrack?.title ?? "Nothing playing"}</Marquee>
        </h1>
        <div className="np-artist">
          <Icon name="person-outline" size={19} />
          <Marquee>{currentTrack?.artist || "Unknown artist"}</Marquee>
        </div>
        <button
          type="button"
          className="np-quality"
          onClick={() => setSignalOpen(true)}
          title="Open the audio signal path"
        >
          <span className="np-quality-badge">ϟ {currentTrack?.qualityLabel ?? "STREAM"}</span>
          {currentTrack?.qualityDetail ? (
            <span className="np-quality-detail">{currentTrack.qualityDetail}</span>
          ) : null}
        </button>
      </div>

      <div className="np-top">
        <button type="button" className="np-glass np-back" aria-label="Collapse player" onClick={onCollapse}>
          <Icon name="keyboard-arrow-down" size={24} />
        </button>
        <div className="np-now">
          <Icon name="graphic-eq" size={19} />
          <span className="np-now-line" />
          <span className="np-now-label">Now playing</span>
          <span className="np-now-line" />
          <Icon name="graphic-eq" size={19} />
        </div>
        <button
          type="button"
          className={sleepMinutes !== null ? "np-glass np-timer accent" : "np-glass np-timer"}
          aria-label="Sleep timer"
          aria-pressed={sleepMinutes !== null}
          onClick={() => setSleepOpen(true)}
        >
          <Icon name="schedule" size={22} />
        </button>
        <button
          type="button"
          className="np-glass np-more"
          aria-label="Track menu"
          onClick={() => setMenuOpen(true)}
        >
          <Icon name="more-horiz" size={24} />
        </button>
      </div>

      <div className="np-actions">
        <button
          type="button"
          className={liked ? "np-glass np-action accent" : "np-glass np-action"}
          aria-label={liked ? "Remove from Liked Songs" : "Add to Liked Songs"}
          aria-pressed={liked}
          onClick={() => currentTrack && toggleLike(currentTrack.id)}
        >
          <Icon name="favorite" size={24} filled={liked} />
        </button>
        <button
          type="button"
          className="np-glass np-action"
          aria-label="Lyrics"
          onClick={() => setLyricsOpen(true)}
        >
          <Icon name="format-quote" size={24} />
        </button>
        <button
          type="button"
          className="np-glass np-action"
          aria-label="Queue"
          onClick={() => setQueueOpen(true)}
        >
          <Icon name="queue-music" size={24} />
        </button>
        <button
          type="button"
          className={canvasOn ? "np-glass np-action accent" : "np-glass np-action"}
          aria-label="Motion artwork"
          aria-pressed={canvasOn}
          onClick={() => setCanvasOn((value) => !value)}
        >
          <Icon name="smart-display" size={24} />
        </button>
      </div>

      <div className="np-seek">
        <WavySeekBar
          progress={progress}
          playing={player.playing}
          palette={{ primary: accent, secondary: accentLight, tertiary: colors.to }}
          onSeek={(fraction) => seek(fraction * (player.durationMs || currentTrack?.durationMs || 0))}
        />
      </div>

      <div className="np-times">
        <span>{formatTime(player.positionMs)}</span>
        <span>{formatTime(player.durationMs || currentTrack?.durationMs || 0)}</span>
      </div>

      <div className="np-transport">
        <button
          type="button"
          className={player.shuffle ? "np-glass np-transport-btn accent" : "np-glass np-transport-btn"}
          aria-label="Shuffle"
          aria-pressed={player.shuffle}
          onClick={toggleShuffle}
        >
          <Icon name="shuffle" size={26} />
        </button>
        <button type="button" className="np-glass np-transport-btn" aria-label="Previous" onClick={previous}>
          <Icon name="skip-previous" size={26} filled />
        </button>
        <button type="button" className="np-play" aria-label={player.playing ? "Pause" : "Play"} onClick={toggle}>
          <AnimatedPlayPauseIcon playing={player.playing} size={34} />
        </button>
        <button type="button" className="np-glass np-transport-btn" aria-label="Next" onClick={next}>
          <Icon name="skip-next" size={26} filled />
        </button>
        <button
          type="button"
          className={player.repeat !== "off" ? "np-glass np-transport-btn accent" : "np-glass np-transport-btn"}
          aria-label={player.repeat === "one" ? "Repeat one" : "Repeat"}
          aria-pressed={player.repeat !== "off"}
          onClick={cycleRepeat}
        >
          <Icon name={player.repeat === "one" ? "repeat-one" : "repeat"} size={26} />
        </button>
      </div>

      <nav className="np-dock" aria-label="Primary">
        {TAB_ORDER.map((id) => {
          const selected = tab === id;
          return (
            <button
              key={id}
              type="button"
              className={selected ? "np-dock-item selected" : "np-dock-item"}
              aria-current={selected ? "page" : undefined}
              onClick={() => goToTab(id)}
            >
              <Icon name={TAB_ICONS[id]} size={23} />
              <span>{TAB_LABELS[id]}</span>
            </button>
          );
        })}
      </nav>

      <QueueOverlay open={queueOpen} onClose={() => setQueueOpen(false)} />
      <LyricsOverlay
        open={lyricsOpen}
        track={currentTrack}
        positionMs={player.positionMs}
        offsetMs={lyricsOffset}
        onClose={() => setLyricsOpen(false)}
        onOpenOffset={() => {
          setLyricsOpen(false);
          setOffsetOpen(true);
        }}
        onSeek={seek}
      />
      <SleepTimerDialog
        open={sleepOpen}
        selectedMinutes={sleepMinutes}
        onSelect={(minutes) => {
          if (minutes === null) cancelSleepTimer();
          else if (minutes === 0) toast("Stopping at the end of the track needs the native engine");
          else startSleepTimer(minutes);
        }}
        onClose={() => setSleepOpen(false)}
      />
      <LyricsOffsetDialog
        open={offsetOpen}
        offsetMs={lyricsOffset}
        onSelect={setLyricsOffset}
        onClose={() => setOffsetOpen(false)}
      />
      <TrackContextMenu
        open={menuOpen}
        onClose={() => setMenuOpen(false)}
        onDetails={() => {
          setMenuOpen(false);
          setDetailsOpen(true);
        }}
      />
      <TrackDetailsDialog open={detailsOpen} onClose={() => setDetailsOpen(false)} />
      <SignalPathDialog open={signalOpen} onClose={() => setSignalOpen(false)} />
    </div>
  );
}
