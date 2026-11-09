import "./FeedChips.css";

export type FeedChipsProps = {
  chips: string[];
  selected: string | null;
  onSelect: (chip: string | null) => void;
  className?: string;
};

/**
 * Pinned filter chips above the feed — port of `PinnedChipsBarAndroidPort`.
 * A tonal 20px capsule holding 38px "All" + chip buttons.
 */
export function FeedChips({ chips, selected, onSelect, className }: FeedChipsProps) {
  if (chips.length === 0) return null;
  const classes = ["feed-chips"];
  if (className) classes.push(className);

  return (
    <div className={classes.join(" ")} role="tablist" aria-label="Feed filters">
      <div className="feed-chips-track">
        <Chip label="All" selected={selected === null} wide onClick={() => onSelect(null)} />
        {chips.map((chip) => (
          <Chip
            key={chip}
            label={chip}
            selected={selected?.toLowerCase() === chip.toLowerCase()}
            onClick={() => onSelect(chip)}
          />
        ))}
      </div>
    </div>
  );
}

function Chip({
  label,
  selected,
  wide = false,
  onClick,
}: {
  label: string;
  selected: boolean;
  wide?: boolean;
  onClick: () => void;
}) {
  const classes = ["feed-chip"];
  if (selected) classes.push("selected");
  if (wide) classes.push("wide");
  return (
    <button
      type="button"
      role="tab"
      aria-selected={selected}
      className={classes.join(" ")}
      onClick={onClick}
    >
      {label}
    </button>
  );
}
