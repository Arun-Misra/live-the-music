import { Icon } from "./Icon";
import type { CSSProperties } from "react";
import "./VolumeSlider.css";

export type VolumeSliderProps = {
  /** Volume 0..1. */
  volume: number;
  onVolumeChange: (volume: number) => void;
  translucent?: boolean;
  className?: string;
};

/**
 * Volume slider — port of `VolumeSliderPort`: mute/unmute toggle, a rounded
 * track with active/inactive halves and a vertical thumb, plus a max-volume
 * button. Volume is local preview state in this port.
 */
export function VolumeSlider({ volume, onVolumeChange, translucent = false, className }: VolumeSliderProps) {
  const classes = ["volume-slider"];
  if (translucent) classes.push("translucent");
  if (className) classes.push(className);

  const display = Math.min(1, Math.max(0, volume));

  const mute = () => {
    if (volume > 0.001) onVolumeChange(0);
    else onVolumeChange(0.75);
  };

  return (
    <div className={classes.join(" ")}>
      <button type="button" className="volume-slider-mute" aria-label={display <= 0.001 ? "Unmute" : "Mute"} onClick={mute}>
        <Icon name={display <= 0.001 ? "volume-mute" : "volume-down"} size={20} />
      </button>
      <input
        type="range"
        className="volume-slider-range"
        min={0}
        max={1}
        step={0.01}
        value={display}
        aria-label="Volume"
        style={{ "--value": display } as CSSProperties}
        onChange={(event) => onVolumeChange(Number(event.target.value))}
      />
      <button
        type="button"
        className="volume-slider-max"
        aria-label="Maximum volume"
        onClick={() => onVolumeChange(1)}
      >
        <Icon name="volume-up" size={20} />
      </button>
    </div>
  );
}
