import { useState } from "react";
import { Artwork } from "../components/Artwork";
import { ExpressiveHeader, HeaderAction } from "../components/ExpressiveHeader";
import { MoodMosaic } from "../components/MoodMosaic";
import { moodCategory, moodTiles, type MoodTile } from "../data/moods";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./MoodsScreen.css";

/**
 * Moods & moments — port of `MoodsPortScreen`: the wrapping mood mosaic, a
 * clear-selection header action while a mood is open, then the mood's shelf
 * cards below the mosaic.
 *
 * Categories and shelves are generated from the bundled catalogue; the native
 * mood catalogue is not wired into this build.
 */
export function MoodsScreen() {
  const { pop } = useNavigation();
  const { playQueue } = usePlayer();
  const { toast } = useUi();
  const [selected, setSelected] = useState<string | null>(null);

  const category = selected ? moodCategory(selected) : null;

  const selectTile = (tile: MoodTile) => {
    setSelected((current) => (current === tile.key ? null : tile.key));
  };

  return (
    <div className="moods-screen">
      <div className="moods-inner">
        <ExpressiveHeader
          title="Moods & moments"
          subtitle="Choose a feeling. Find the sound that belongs with it."
          onBack={pop}
          actions={
            <>
              {selected ? (
                <HeaderAction icon="close" label="Clear selection" onClick={() => setSelected(null)} />
              ) : null}
              <HeaderAction
                icon="auto-awesome"
                label="Refresh"
                onClick={() => toast("Mood categories are a bundled preview snapshot")}
              />
            </>
          }
        />

        <div className="moods-scroll">
          <MoodMosaic tiles={moodTiles} selectedKey={selected} onSelect={selectTile} />

          {category ? (
            <section className="moods-category">
              <h2>{category.title}</h2>
              {category.shelves.length === 0 ? (
                <p className="moods-hint">Nothing playable in this category right now.</p>
              ) : null}
              {category.shelves.map((shelf) => (
                <div className="moods-shelf" key={shelf.title}>
                  <h3>{shelf.title}</h3>
                  <div className="moods-shelf-row">
                    {shelf.tracks.map((track, index) => (
                      <button
                        key={`${shelf.title}-${track.id}-${index}`}
                        type="button"
                        className="moods-card"
                        onClick={() => playQueue(shelf.tracks, index, shelf.title)}
                      >
                        <Artwork seed={track.seed} style={{ width: 132, height: 132 }} radius="12px" />
                        <span className="moods-card-title truncate">{track.title}</span>
                        <span className="moods-card-sub truncate">{track.artist}</span>
                      </button>
                    ))}
                  </div>
                </div>
              ))}
            </section>
          ) : null}

          <p className="moods-footnote">
            Mood shelves are generated from the bundled preview catalogue · the desktop app loads
            them from YouTube Music.
          </p>
        </div>
      </div>
    </div>
  );
}
