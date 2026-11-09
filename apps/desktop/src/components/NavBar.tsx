import { Icon, type IconName } from "./Icon";
import { useNavigation, TAB_LABELS, TAB_ORDER, type TabId } from "../state/navigation";
import { useTheme } from "../theme/ThemeProvider";
import "./NavBar.css";

const TAB_ICONS: Record<TabId, IconName> = {
  feed: "home",
  stats: "leaderboard",
  playlists: "queue-music",
};

/**
 * Bottom navigation — port of `FloatingNavBarPort`. Renders the classic
 * full-width Material 3 bar by default, or the floating 32px dock (selected tab
 * expands into an icon + label pill) when `md3NavBar` is enabled.
 */
export function NavBar({ className }: { className?: string }) {
  const { tab, setTab } = useNavigation();
  const { settings } = useTheme();
  const dock = settings.md3NavBar;
  const classes = ["nav-bar"];
  if (className) classes.push(className);

  if (dock) {
    classes.push("dock-mode");
    return (
      <nav className={classes.join(" ")} aria-label="Primary">
        <div className="nav-dock glass-strong">
          {TAB_ORDER.map((id) => {
            const selected = tab === id;
            return (
              <button
                key={id}
                type="button"
                className={selected ? "nav-dock-item selected" : "nav-dock-item"}
                aria-current={selected ? "page" : undefined}
                onClick={() => setTab(id)}
              >
                <Icon name={TAB_ICONS[id]} size={24} />
                <span className="nav-dock-label">{TAB_LABELS[id]}</span>
              </button>
            );
          })}
        </div>
      </nav>
    );
  }

  return (
    <nav className={classes.join(" ")} aria-label="Primary">
      <div className="nav-classic glass">
        {TAB_ORDER.map((id) => {
          const selected = tab === id;
          return (
            <button
              key={id}
              type="button"
              className={selected ? "nav-item selected" : "nav-item"}
              aria-current={selected ? "page" : undefined}
              onClick={() => setTab(id)}
            >
              <span className="nav-indicator">
                <Icon name={TAB_ICONS[id]} size={24} />
              </span>
              <span className="nav-label">{TAB_LABELS[id]}</span>
            </button>
          );
        })}
      </div>
    </nav>
  );
}
