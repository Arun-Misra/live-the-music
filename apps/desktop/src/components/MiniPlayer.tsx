import { useRef, useState, type PointerEvent } from "react";
import { Artwork } from "./Artwork";
import { AnimatedPlayPauseIcon } from "./AnimatedPlayPauseIcon";
import { Icon } from "./Icon";
import { Marquee } from "./Marquee";
import { usePlayer } from "../state/player";
import { useTheme } from "../theme/ThemeProvider";
import "./MiniPlayer.css";

export type MiniPlayerProps = {
  onExpand: () => void;
  /** Space kept between the bar and the bottom navigation. */
  bottomPadding?: number;
  className?: string;
};

const DRAG_THRESHOLD = 72;

/**
 * Direct port of Android `PlayerHost.MiniPlayer`'s non-edge-to-edge branch:
 * a glass pill with 56px artwork, bold title / 70%-alpha artist, 48px primary
 * play, 44px secondary-container next and a 3px progress rail. Dragging up
 * expands the player; dragging sideways scrubs ±1/12 of the track.
 */
export function MiniPlayer({ onExpand, bottomPadding = 80, className }: MiniPlayerProps) {
  const { currentTrack, player, progress, toggle, next, seek } = usePlayer();
  const { dark } = useTheme();
  const [offset, setOffset] = useState({ x: 0, y: 0 });
  const [dragging, setDragging] = useState(false);
  const drag = useRef({ x: 0, y: 0, pointerId: -1 });

  if (!currentTrack) return null;

  const duration = player.durationMs > 0 ? player.durationMs : currentTrack.durationMs;

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    const target = event.target as HTMLElement;
    if (target.closest("button")) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { x: 0, y: 0, pointerId: event.pointerId };
    setDragging(true);
  };

  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    if (!dragging || drag.current.pointerId !== event.pointerId) return;
    drag.current.x += event.movementX;
    drag.current.y += event.movementY;
    if (Math.abs(drag.current.x) > Math.abs(drag.current.y)) {
      drag.current.y = 0;
      setOffset({ x: drag.current.x, y: 0 });
    } else {
      drag.current.x = 0;
      setOffset({ x: 0, y: Math.max(0, drag.current.y) });
    }
  };

  const endDrag = () => {
    if (!dragging) return;
    const { x, y } = drag.current;
    setDragging(false);
    setOffset({ x: 0, y: 0 });
    if (y < -DRAG_THRESHOLD) {
      onExpand();
    } else if (x < -DRAG_THRESHOLD) {
      seek(Math.min(duration, player.positionMs + duration / 12));
    } else if (x > DRAG_THRESHOLD) {
      seek(Math.max(0, player.positionMs - duration / 12));
    }
  };

  const pull = Math.abs(offset.x) + Math.max(0, offset.y);
  const alpha = Math.min(1, Math.max(0.55, 1 - pull / (DRAG_THRESHOLD * 4)));

  const classes = ["mini-player"];
  if (className) classes.push(className);

  return (
    <div className={classes.join(" ")} style={{ paddingBottom: bottomPadding }}>
      <div
        className={dragging ? "mini-player-pill glass-strong dragging" : "mini-player-pill glass-strong"}
        style={{
          transform: `translate(${offset.x}px, ${offset.y}px)`,
          opacity: alpha,
          transition: dragging ? "none" : undefined,
        }}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
      >
        <div
          className="mini-player-main"
          role="button"
          tabIndex={0}
          aria-label="Open now playing"
          onClick={onExpand}
          onKeyDown={(event) => {
            if (event.key === "Enter" || event.key === " ") {
              event.preventDefault();
              onExpand();
            }
          }}
        >
          <Artwork
            seed={currentTrack.seed}
            size="md"
            radius="18px"
            playing={player.playing}
            className="mini-player-art"
          />
          <div className="mini-player-text">
            <Marquee className={dark ? "mini-player-title" : "mini-player-title light"}>
              {currentTrack.title}
            </Marquee>
            <Marquee className="mini-player-artist">{currentTrack.artist}</Marquee>
          </div>
          <button
            type="button"
            className="mini-player-play"
            aria-label={player.playing ? "Pause" : "Play"}
            style={{ transform: `scale(${player.playing ? 1.035 : 1})` }}
            onClick={(event) => {
              event.stopPropagation();
              toggle();
            }}
          >
            <AnimatedPlayPauseIcon playing={player.playing} size={27} />
          </button>
          <button
            type="button"
            className="mini-player-next"
            aria-label="Next track"
            onClick={(event) => {
              event.stopPropagation();
              next();
            }}
          >
            <Icon name="skip-next" size={24} />
          </button>
        </div>
        <div className="mini-player-rail" aria-hidden="true">
          <span className="mini-player-rail-fill" style={{ transform: `scaleX(${progress})` }} />
        </div>
      </div>
    </div>
  );
}
