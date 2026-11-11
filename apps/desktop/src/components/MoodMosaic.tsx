import type { CSSProperties } from "react";
import type { MoodTile } from "../data/moods";
import "./MoodMosaic.css";

type GridTile = { col: number; row: number; cols: number; rows: number };

/** Port of `moodBlock` — up to six tiles arranged into one three-row band. */
function moodBlock(count: number, variation: number): GridTile[] {
  switch (count) {
    case 1:
      return [{ col: 0, row: 0, cols: 1, rows: 1 }];
    case 2:
      return variation % 2 === 0
        ? [
            { col: 0, row: 0, cols: 1, rows: 2 },
            { col: 0, row: 2, cols: 1, rows: 1 },
          ]
        : [
            { col: 0, row: 0, cols: 1, rows: 1 },
            { col: 0, row: 1, cols: 1, rows: 2 },
          ];
    case 3:
      return [
        { col: 0, row: 0, cols: 2, rows: 1 },
        { col: 0, row: 1, cols: 1, rows: 2 },
        { col: 1, row: 1, cols: 1, rows: 2 },
      ];
    case 4: {
      const tall = variation % 2;
      return [
        { col: 0, row: 0, cols: 2, rows: 1 },
        { col: tall, row: 1, cols: 1, rows: 2 },
        { col: 1 - tall, row: 1, cols: 1, rows: 1 },
        { col: 1 - tall, row: 2, cols: 1, rows: 1 },
      ];
    }
    case 5:
      return [
        { col: 0, row: 0, cols: 1, rows: 2 },
        { col: 1, row: 0, cols: 2, rows: 1 },
        { col: 1, row: 1, cols: 2, rows: 1 },
        { col: 0, row: 2, cols: 2, rows: 1 },
        { col: 2, row: 2, cols: 1, rows: 1 },
      ];
    case 6:
      return variation % 2 === 0
        ? [
            { col: 0, row: 0, cols: 2, rows: 1 },
            { col: 2, row: 0, cols: 1, rows: 2 },
            { col: 0, row: 1, cols: 1, rows: 1 },
            { col: 1, row: 1, cols: 1, rows: 1 },
            { col: 0, row: 2, cols: 2, rows: 1 },
            { col: 2, row: 2, cols: 1, rows: 1 },
          ]
        : [
            { col: 0, row: 0, cols: 1, rows: 1 },
            { col: 1, row: 0, cols: 2, rows: 1 },
            { col: 0, row: 1, cols: 1, rows: 2 },
            { col: 1, row: 1, cols: 1, rows: 1 },
            { col: 2, row: 1, cols: 1, rows: 2 },
            { col: 1, row: 2, cols: 1, rows: 1 },
          ];
    default:
      return [];
  }
}

/** Lays tiles out in three-column bands, exactly like `moodPattern(vertical = true)`. */
function moodLayout(count: number): GridTile[] {
  const grid: GridTile[] = [];
  let remaining = count;
  let block = 0;
  while (remaining > 0) {
    const size = Math.min(remaining, 6);
    for (const tile of moodBlock(size, block)) {
      grid.push({ ...tile, row: tile.row + block * 3 });
    }
    remaining -= size;
    block += 1;
  }
  return grid;
}

/**
 * Wrapping mood mosaic — port of `PortMoodMosaic` with `wrapVertically = true`.
 * Tiles keep the Compose mosaic spans (8px gutters, 4px corners), the vertical
 * gradient face, the radial sheen and the 3px accent strip.
 */
export function MoodMosaic({
  tiles,
  selectedKey,
  onSelect,
}: {
  tiles: MoodTile[];
  selectedKey?: string | null;
  onSelect: (tile: MoodTile) => void;
}) {
  const cells = moodLayout(tiles.length);

  return (
    <div className="mood-mosaic">
      {tiles.map((tile, index) => {
        const cell = cells[index];
        if (!cell) return null;
        const style = {
          gridColumn: `${cell.col + 1} / span ${cell.cols}`,
          gridRow: `${cell.row + 1} / span ${cell.rows}`,
          backgroundImage: `linear-gradient(180deg, ${tile.from}, ${tile.to})`,
          "--mood-accent": tile.accent,
        } as CSSProperties;

        return (
          <button
            key={tile.key}
            type="button"
            className={selectedKey === tile.key ? "mood-tile selected" : "mood-tile"}
            style={style}
            aria-pressed={selectedKey === tile.key}
            onClick={() => onSelect(tile)}
          >
            <span className="mood-tile-sheen" aria-hidden="true" />
            <span className="mood-tile-accent" aria-hidden="true" />
            <span className="mood-tile-label">{tile.label}</span>
          </button>
        );
      })}
    </div>
  );
}
