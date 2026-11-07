import "./PlayingBars.css";

/**
 * Four pulsing equalizer bars — port of `PlayingWaveBarsPort`, shown on
 * now-playing artwork and in compact track rows.
 */
export function PlayingBars({
  className,
  paused = false,
}: {
  className?: string;
  paused?: boolean;
}) {
  const classes = ["playing-bars"];
  if (paused) classes.push("paused");
  if (className) classes.push(className);
  return (
    <span className={classes.join(" ")} aria-hidden="true">
      <span />
      <span />
      <span />
      <span />
    </span>
  );
}
