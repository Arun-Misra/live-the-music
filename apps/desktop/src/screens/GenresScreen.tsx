import { useEffect, useRef, useState } from "react";
import { Dialog, DialogButton } from "../components/Dialog";
import { ExpressiveHeader, HeaderAction } from "../components/ExpressiveHeader";
import { Menu } from "../components/Menu";
import { GENRE_PERIODS, genreStats, genreTracks, type GenrePeriod } from "../data/genres";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./GenresScreen.css";

/**
 * Genres route — port of `GenresPortScreen`: header actions for moods, the
 * period dropdown and refresh, then the animated share bars. Selecting a bar
 * opens the genre sheet with its top tracks and a Start mix action.
 *
 * The Compose screen reads Last.fm tags; this build derives the percentages
 * from the bundled catalogue, which the footnote says.
 */
export function GenresScreen() {
  const { pop, push } = useNavigation();
  const { playQueue } = usePlayer();
  const { toast } = useUi();

  const [period, setPeriod] = useState<GenrePeriod>("overall");
  const [menuOpen, setMenuOpen] = useState(false);
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const periodButtonRef = useRef<HTMLButtonElement | null>(null);

  const stats = genreStats(period);
  const selectedStat = stats.find((row) => row.name === selected);
  const selectedTracks = selected ? genreTracks(selected) : [];

  const startMix = (genre: string) => {
    const queue = genreTracks(genre);
    if (queue.length === 0) {
      toast("No bundled tracks for this genre");
      return;
    }
    playQueue(queue, 0, `${genre} mix`);
    setSelected(null);
  };

  return (
    <div className="genres-screen">
      <div className="genres-inner">
        <ExpressiveHeader
          title="Genres"
          subtitle="Your listening, broken down by genre"
          onBack={pop}
          actions={
            <>
              <HeaderAction icon="auto-awesome" label="Moods & moments" onClick={() => push("moods")} />
              <button
                ref={periodButtonRef}
                type="button"
                className="header-action"
                aria-label="Period"
                title="Period"
                onClick={() => {
                  setAnchor(periodButtonRef.current?.getBoundingClientRect() ?? null);
                  setMenuOpen((value) => !value);
                }}
              >
                <span className="genres-period-label">
                  {GENRE_PERIODS.find((entry) => entry.value === period)?.label}
                </span>
              </button>
              <Menu
                open={menuOpen}
                onClose={() => setMenuOpen(false)}
                anchor={anchor}
                items={GENRE_PERIODS.map((entry) => ({
                  id: entry.value,
                  label: entry.label,
                  onSelect: () => setPeriod(entry.value),
                }))}
              />
              <HeaderAction
                icon="refresh"
                label="Refresh genres"
                onClick={() => toast("Genre stats are a bundled preview snapshot")}
              />
            </>
          }
        />

        <div className="genres-scroll">
          {stats.map((stat) => (
            <GenreBar
              key={stat.name}
              name={stat.name}
              percent={stat.percentOfTop}
              onClick={() => setSelected(stat.name)}
            />
          ))}
          <p className="genres-footnote">
            Derived from the bundled preview catalogue · the desktop app reads Last.fm tags through
            the native history store.
          </p>
        </div>
      </div>

      <Dialog
        open={selected !== null}
        wide
        title={selectedStat ? `${selectedStat.name} · ${Math.round(selectedStat.percentOfTop * 100)}% of your top genre` : "Genre"}
        onClose={() => setSelected(null)}
        actions={<DialogButton onClick={() => setSelected(null)}>Done</DialogButton>}
      >
        <button
          type="button"
          className="btn btn-filled genres-mix"
          onClick={() => selected && startMix(selected)}
        >
          Start mix
        </button>
        <div className="genres-sheet-tracks">
          {selectedTracks.map((track) => (
            <button
              key={track.id}
              type="button"
              className="genres-sheet-track"
              onClick={() => {
                playQueue(selectedTracks, selectedTracks.indexOf(track), selected ?? "Genre");
                setSelected(null);
              }}
            >
              <span className="genres-sheet-title truncate">{track.title}</span>
              <span className="genres-sheet-sub truncate">{track.artist}</span>
            </button>
          ))}
        </div>
      </Dialog>
    </div>
  );
}

function GenreBar({
  name,
  percent,
  onClick,
}: {
  name: string;
  percent: number;
  onClick: () => void;
}) {
  const [ready, setReady] = useState(false);

  useEffect(() => {
    const handle = window.requestAnimationFrame(() => setReady(true));
    return () => window.cancelAnimationFrame(handle);
  }, []);

  const width = ready ? `${Math.max(percent, 0.03) * 100}%` : "3%";

  return (
    <div
      className="genre-bar-row"
      role="button"
      tabIndex={0}
      onClick={onClick}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onClick();
        }
      }}
    >
      <div className="genre-bar-head">
        <span className="genre-bar-name">{name}</span>
        <span className="genre-bar-value">{Math.round(percent * 100)}%</span>
      </div>
      <span className="genre-bar-track">
        <span className="genre-bar-fill" style={{ width }} />
      </span>
    </div>
  );
}
