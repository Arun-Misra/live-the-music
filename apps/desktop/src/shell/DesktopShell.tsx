import { useEffect } from "react";
import { EmptyState } from "../components/EmptyState";
import { ExpressiveHeader } from "../components/ExpressiveHeader";
import { MiniPlayer } from "../components/MiniPlayer";
import { NavBar } from "../components/NavBar";
import { ToastHost } from "../components/ToastHost";
import { DiscoverScreen } from "../screens/DiscoverScreen";
import { AuthScreen } from "../screens/AuthScreen";
import { AlbumDetailScreen } from "../screens/AlbumDetailScreen";
import { ArtistScreen } from "../screens/ArtistScreen";
import { DownloadsScreen } from "../screens/DownloadsScreen";
import { FeedScreen } from "../screens/FeedScreen";
import { FriendProfileScreen } from "../screens/FriendProfileScreen";
import { FriendsScreen } from "../screens/FriendsScreen";
import { GenresScreen } from "../screens/GenresScreen";
import { GeneratorScreen } from "../screens/GeneratorScreen";
import { JamScreen } from "../screens/JamScreen";
import { MoodsScreen } from "../screens/MoodsScreen";
import { NewReleasesScreen } from "../screens/NewReleasesScreen";
import { PodcastsScreen } from "../screens/PodcastsScreen";
import { PlaylistDetailScreen } from "../screens/PlaylistDetailScreen";
import { PodcastShowScreen } from "../screens/PodcastShowScreen";
import { PlaylistsScreen } from "../screens/PlaylistsScreen";
import { RoutePlaceholder } from "../screens/RoutePlaceholder";
import { SearchScreen } from "../screens/SearchScreen";
import { SettingsScreen } from "../screens/SettingsScreen";
import { StatsScreen } from "../screens/StatsScreen";
import { useNavigation, TAB_LABELS, type Route, type RouteName } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import { useTheme } from "../theme/ThemeProvider";
import "./DesktopShell.css";

const ROUTE_TITLES: Record<RouteName, string> = {
  discover: "Discover",
  genres: "Genres",
  moods: "Moods",
  "new-releases": "New releases",
  podcasts: "Podcasts",
  friends: "Friends",
  generator: "Generate",
  jam: "Jam",
  downloads: "Downloads",
  "podcast-show": "Podcast",
  playlist: "Playlist",
  artist: "Artist",
  album: "Album",
  friend: "Profile",
  auth: "Sign in",
  settings: "Settings",
  search: "Search",
};

/**
 * Port of `LastWaveDesktopApp` in DesktopShell.kt: one full-bleed tab viewport,
 * the mini player floating above the bottom navigation, pushed routes covering
 * the shell, and the expanded player as a full-screen overlay.
 *
 * Chrome hides exactly where the Compose shell hides it — behind a pushed route
 * or the expanded player — and Escape unwinds player → route, like the Compose
 * preview-key handler.
 */
export function DesktopShell() {
  const { tab, current, pop } = useNavigation();
  const { overlay, openOverlay, closeOverlay } = useUi();
  const { settings } = useTheme();
  const { currentTrack } = usePlayer();

  const expanded = overlay.expandedPlayer;
  const showChrome = !expanded && current === null;

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      if (expanded) {
        event.preventDefault();
        closeOverlay("expandedPlayer");
      } else if (current) {
        event.preventDefault();
        pop();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [expanded, current, closeOverlay, pop]);

  return (
    <div className="desktop-shell">
      <div className="shell-content">
        <div className="shell-tab" key={tab}>
          {tab === "feed" ? (
            <FeedScreen />
          ) : tab === "stats" ? (
            <StatsScreen />
          ) : tab === "playlists" ? (
            <PlaylistsScreen />
          ) : (
            <RoutePlaceholder title={TAB_LABELS[tab]} />
          )}
        </div>
      </div>

      {current ? (
        <div className="shell-route" key={`${current.name}:${JSON.stringify(current.params)}`}>
          {renderRoute(current, pop)}
        </div>
      ) : null}

      {showChrome ? (
        <div className="shell-chrome">
          {currentTrack ? (
            <div className="shell-mini">
              <MiniPlayer
                onExpand={() => openOverlay("expandedPlayer")}
                bottomPadding={settings.md3NavBar ? 84 : 80}
              />
            </div>
          ) : null}
          <div className="shell-nav">
            <NavBar />
          </div>
        </div>
      ) : null}

      {expanded ? (
        <div className="shell-expanded">
          <ExpressiveHeader
            title="Now playing"
            onBack={() => closeOverlay("expandedPlayer")}
          />
          <EmptyState
            fill
            icon="graphic-eq"
            title="Now Playing scene is next"
            body="The full player surface is being ported next. Collapse to keep browsing."
          />
        </div>
      ) : null}

      <ToastHost />
    </div>
  );
}

function renderRoute(route: Route, onBack: () => void) {
  switch (route.name) {
    case "search":
      return <SearchScreen />;
    case "discover":
      return <DiscoverScreen />;
    case "downloads":
      return <DownloadsScreen />;
    case "auth":
      return <AuthScreen />;
    case "settings":
      return <SettingsScreen />;
    case "genres":
      return <GenresScreen />;
    case "moods":
      return <MoodsScreen />;
    case "new-releases":
      return <NewReleasesScreen />;
    case "podcasts":
      return <PodcastsScreen />;
    case "playlist":
      return <PlaylistDetailScreen playlistId={route.params.id ?? ""} onBack={onBack} />;
    case "podcast-show":
      return <PodcastShowScreen showId={route.params.id ?? ""} onBack={onBack} />;
    case "album":
      return <AlbumDetailScreen albumId={route.params.id ?? ""} onBack={onBack} />;
    case "artist":
      return <ArtistScreen artistId={route.params.id ?? ""} onBack={onBack} />;
    case "friends":
      return <FriendsScreen />;
    case "friend":
      return <FriendProfileScreen friendId={route.params.id ?? ""} onBack={onBack} />;
    case "generator":
      return <GeneratorScreen />;
    case "jam":
      return <JamScreen />;
    default:
      return <RoutePlaceholder title={ROUTE_TITLES[route.name]} onBack={onBack} />;
  }
}
