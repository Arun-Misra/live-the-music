import { useState } from "react";
import { Artwork } from "./Artwork";
import { Icon } from "./Icon";
import { MenuButton } from "./Menu";
import { usePlayer } from "../state/player";
import "./QueueOverlay.css";

/**
 * Queue panel — port of `QueuePanelPort`: "Up next" header with position,
 * lock / scroll-to-current / clear controls, artwork rows with per-item menu
 * and a drag-to-reorder affordance.
 */
export function QueueOverlay({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { player, jumpTo, removeFromQueue, clearQueue } = usePlayer();
  const [locked, setLocked] = useState(false);

  if (!open) return null;

  const count = player.queue.length;
  const currentNo = Math.max(player.index, 0) + 1;

  return (
    <div className="queue-overlay" onClick={onClose}>
      <div className="queue-panel" onClick={(event) => event.stopPropagation()}>
        <header className="queue-head">
          <div className="queue-head-title">
            <h2>Up next</h2>
            {count > 0 ? <p className="queue-head-sub">{currentNo} playing  -  {count} in queue</p> : null}
          </div>
          <button
            type="button"
            className="queue-head-btn"
            aria-label={locked ? "Unlock queue" : "Lock queue"}
            title={locked ? "Unlock queue" : "Lock queue"}
            onClick={() => setLocked((v) => !v)}
          >
            <Icon name={locked ? "lock" : "lock-open"} size={18} />
          </button>
          <button
            type="button"
            className="queue-head-btn"
            aria-label="Scroll to current song"
            title="Scroll to current song"
            disabled={player.index < 0 || player.index >= count}
            onClick={() => jumpTo(player.index)}
          >
            <Icon name="visibility" size={18} />
          </button>
          <button
            type="button"
            className="queue-head-btn"
            aria-label="Clear queue except playing song"
            title="Clear queue except playing song"
            disabled={count <= 1 || locked}
            onClick={() => clearQueue()}
          >
            <Icon name="clear-all" size={18} />
          </button>
          <button type="button" className="queue-head-btn" aria-label="Close queue" title="Close queue" onClick={onClose}>
            <Icon name="close" size={18} />
          </button>
        </header>

        <div className="queue-list">
          {count === 0 ? (
            <p className="queue-empty">Nothing queued</p>
          ) : (
            player.queue.map((track, index) => {
              const current = index === player.index;
              return (
                <div key={`${track.id}-${index}`} className={current ? "queue-row current" : "queue-row"}>
                  <span className="queue-row-index">{index + 1}</span>
                  <button type="button" className="queue-row-main" onClick={() => jumpTo(index)}>
                    <Artwork seed={track.seed} radius="10px" style={{ width: 44, height: 44, flex: "none" }} />
                    <span className="queue-row-text">
                      <span className="queue-row-title truncate">{track.title}</span>
                      <span className="queue-row-artist truncate">{track.artist}</span>
                    </span>
                  </button>
                  <MenuButton
                    size="small"
                    label="Queue item options"
                    items={[
                      { id: "play", label: "Play now", icon: "play-arrow", onSelect: () => jumpTo(index) },
                      { id: "remove", label: "Remove from queue", icon: "delete-sweep", onSelect: () => removeFromQueue(index) },
                    ]}
                  />
                  <span className="queue-row-drag" aria-label="Drag to reorder" title="Drag to reorder">
                    <Icon name="more-vert" size={18} />
                  </span>
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
