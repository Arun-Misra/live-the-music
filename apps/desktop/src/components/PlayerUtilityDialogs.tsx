import { Dialog, DialogButton } from "./Dialog";
import "./PlayerUtilityDialogs.css";

const SLEEP_MINUTES = [15, 30, 45, 60, 90];
const OFFSET_STEPS = [-1000, -250, 250, 1000];

/**
 * Sleep timer — port of `SleepTimerPortDialog`: five minute presets, an
 * end-of-track option and the current selection note.
 */
export function SleepTimerDialog({
  open,
  selectedMinutes,
  onSelect,
  onClose,
}: {
  open: boolean;
  selectedMinutes: number | null;
  onSelect: (minutes: number | null) => void;
  onClose: () => void;
}) {
  return (
    <Dialog
      open={open}
      title="Sleep timer"
      onClose={onClose}
      actions={
        <>
          {selectedMinutes !== null ? (
            <DialogButton onClick={() => onSelect(null)}>Cancel timer</DialogButton>
          ) : null}
          <DialogButton onClick={onClose}>Done</DialogButton>
        </>
      }
    >
      <p className="utility-copy">
        {selectedMinutes
          ? `Timer set for ${selectedMinutes} minutes.`
          : "Choose when LastWave should stop playback."}
      </p>
      <div className="utility-grid">
        {SLEEP_MINUTES.map((minutes) => (
          <button
            key={minutes}
            type="button"
            className={selectedMinutes === minutes ? "utility-pill selected" : "utility-pill"}
            onClick={() => onSelect(minutes)}
          >
            {minutes} min
          </button>
        ))}
      </div>
      <button type="button" className="utility-pill utility-wide" onClick={() => onSelect(0)}>
        End of current track
      </button>
      <p className="utility-note">
        The timer is wired to the local player preview; the native engine stop command is not
        connected.
      </p>
    </Dialog>
  );
}

/**
 * Lyrics offset — port of `LyricsOffsetPortDialog`: ±5s slider, four nudge
 * buttons, reset and the preview note.
 */
export function LyricsOffsetDialog({
  open,
  offsetMs,
  onSelect,
  onClose,
}: {
  open: boolean;
  offsetMs: number;
  onSelect: (ms: number) => void;
  onClose: () => void;
}) {
  const label =
    offsetMs === 0 ? "0 ms · Off" : `${offsetMs > 0 ? "+" : ""}${Math.round(offsetMs)} ms`;

  return (
    <Dialog
      open={open}
      title="Lyrics synchronisation"
      onClose={onClose}
      actions={<DialogButton onClick={onClose}>Done</DialogButton>}
    >
      <p className="utility-copy">
        Positive values move lyrics earlier; negative values delay them.
      </p>
      <p className="utility-offset-value">{label}</p>
      <input
        type="range"
        className="utility-slider"
        min={-5000}
        max={5000}
        step={50}
        value={Math.max(-5000, Math.min(5000, offsetMs))}
        aria-label="Lyrics offset"
        onChange={(event) => onSelect(Number(event.target.value))}
      />
      <div className="utility-nudge">
        {OFFSET_STEPS.map((delta) => (
          <button
            key={delta}
            type="button"
            className="utility-pill"
            onClick={() => onSelect(Math.max(-10000, Math.min(10000, offsetMs + delta)))}
          >
            {delta > 0 ? "+" : ""}
            {delta}ms
          </button>
        ))}
      </div>
      <DialogButton onClick={() => onSelect(0)}>Reset offset</DialogButton>
      <p className="utility-note">
        Preview control only · lyrics are not timed to a real stream in this build.
      </p>
    </Dialog>
  );
}
