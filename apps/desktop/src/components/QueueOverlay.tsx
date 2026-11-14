import { Icon } from "./Icon";
import { usePlayer } from "../state/player";
import "./QueueOverlay.css";

/**
 * Queue panel — port of the `PLAYING QUEUE` layer in `NowPlayingScenePort`:
 * dimmed backdrop, 560px glass card, current row tinted with the accent and
 * every row jumping the queue on click.
 */
export function QueueOverlay({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { player, jumpTo } = usePlayer();

  if (!open) return null;

  return (
    <div className="queue-overlay" onClick={onClose}>
      <div className="queue-panel" onClick={(event) => event.stopPropagation()}>
        <header className="queue-head">
          <h2>Playing queue</h2>
          <button type="button" className="queue-close" aria-label="Close queue" onClick={onClose}>
            <Icon name="close" size={18} />
          </button>
        </header>

        <div className="queue-list">
          {player.queue.length === 0 ? (
            <p className="queue-empty">The queue is empty.</p>
          ) : (
            player.queue.map((track, index) => {
              const current = index === player.index;
              return (
                <button
                  key={`${track.id}-${index}`}
                  type="button"
                  className={current ? "queue-row current" : "queue-row"}
                  onClick={() => jumpTo(index)}
                >
                  <Icon name="music-note" size={18} />
                  <span className="queue-row-text">
                    <span className="queue-row-title truncate">{track.title}</span>
                    <span className="queue-row-artist truncate">{track.artist}</span>
                  </span>
                  {current ? <span className="queue-row-dot" aria-label="Now playing" /> : null}
                </button>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
