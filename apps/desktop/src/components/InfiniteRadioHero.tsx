import { Icon } from "./Icon";
import { useViewportWidth } from "../lib/cards";
import "./InfiniteRadioHero.css";

export type InfiniteRadioHeroProps = {
  enabled?: boolean;
  onPlay?: () => void;
  className?: string;
};

/**
 * "Made for you" banner — port of `InfiniteRadioHeroPort`. Rounded top corners
 * only, so it reads as the first sheet of the feed stack.
 */
export function InfiniteRadioHero({ enabled = true, onPlay, className }: InfiniteRadioHeroProps) {
  const wide = useViewportWidth() >= 1120;
  const classes = ["radio-hero"];
  if (wide) classes.push("wide");
  if (className) classes.push(className);

  return (
    <section className={classes.join(" ")}>
      <div className="radio-hero-body">
        <span className="radio-hero-eyebrow">
          <Icon name="auto-awesome" size={12} filled />
          Made for you
        </span>
        <h2 className="radio-hero-title">Infinite Radio</h2>
        <p className="radio-hero-subtitle">An endless station shaped by your listening</p>
        <button type="button" className="btn btn-filled radio-hero-play" onClick={onPlay} disabled={!enabled}>
          <Icon name="play-arrow" size={18} filled />
          Play
        </button>
      </div>
      <div className="radio-hero-art" aria-hidden="true">
        <span className="radio-hero-ring ring-1" />
        <span className="radio-hero-ring ring-2" />
        <span className="radio-hero-ring ring-3" />
      </div>
    </section>
  );
}
