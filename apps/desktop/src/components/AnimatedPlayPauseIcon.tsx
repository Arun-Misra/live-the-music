import { useEffect, useState } from "react";
import { Icon } from "./Icon";
import "./AnimatedPlayPauseIcon.css";

/**
 * Port of `AnimatedPlayPauseIconPort` — quick cross-fade with the outgoing glyph
 * scaling down to 0.7 and the incoming one springing up from 0.7.
 */
export function AnimatedPlayPauseIcon({
  playing,
  size = 27,
  className,
}: {
  playing: boolean;
  size?: number;
  className?: string;
}) {
  const [shown, setShown] = useState(playing);
  const [phase, setPhase] = useState<"idle" | "out" | "in">("idle");

  useEffect(() => {
    if (playing === shown) return;
    setPhase("out");
    const swap = window.setTimeout(() => {
      setShown(playing);
      setPhase("in");
    }, 90);
    const settle = window.setTimeout(() => setPhase("idle"), 260);
    return () => {
      window.clearTimeout(swap);
      window.clearTimeout(settle);
    };
  }, [playing, shown]);

  const classes = ["animated-play-pause", `phase-${phase}`];
  if (className) classes.push(className);

  return (
    <span className={classes.join(" ")} style={{ width: size, height: size }} aria-hidden="true">
      <span className="animated-play-pause-glyph">
        <Icon name={shown ? "pause" : "play-arrow"} size={size} filled />
      </span>
    </span>
  );
}
