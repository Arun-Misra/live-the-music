import { useEffect } from "react";
import { DownloadProgressStrip } from "../components/DownloadProgressStrip";
import { MiniPlayer } from "../components/MiniPlayer";
import { NavBar } from "../components/NavBar";
import { NowPlayingScene } from "../components/NowPlayingScene";
import { ToastHost } from "../components/ToastHost";
import { WobbleOverscroll } from "../components/WobbleOverscroll";
import { AlbumDetailScreen } from "../screens/AlbumDetailScreen";
import { ArtistScreen } from "../screens/ArtistScreen";
import { AuthScreen } from "../screens/AuthScreen";
import { DiscoverScreen } from "../screens/DiscoverScreen";
import { DownloadsScreen } from "../screens/DownloadsScreen";
import { HomeFeedAndroidScreen } from "../screens/HomeFeedAndroidScreen";
import { FriendProfileScreen } from "../screens/FriendProfileScreen";
import { FriendsScreen } from "../screens/FriendsScreen";
import { GeneratorScreen } from "../screens/GeneratorScreen";
import { GenresScreen } from "../screens/GenresScreen";
import { JamScreen } from "../screens/JamScreen";
import { MoodsScreen } from "../screens/MoodsScreen";
import { NewReleasesScreen } from "../screens/NewReleasesScreen";
import { PlaylistDetailScreen } from "../screens/PlaylistDetailScreen";
import { PlaylistsScreen } from "../screens/PlaylistsScreen";
import { PodcastShowScreen } from "../screens/PodcastShowScreen";
import { PodcastsScreen } from "../screens/PodcastsScreen";
import { SearchScreen } from "../screens/SearchScreen";
import { SettingsScreen } from "../screens/SettingsScreen";
import { StatsScreen } from "../screens/StatsScreen";
import { useNavigation, type Route } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import { useTheme } from "../theme/ThemeProvider";
import "./DesktopShell.css";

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
            <HomeFeedAndroidScreen />
          ) : tab === "stats" ? (
            <StatsScreen />
          ) : (
            <PlaylistsScreen />
          )}
        </div>
      </div>

      {current ? (
        <div className="shell-route" key={`${current.name}:${JSON.stringify(current.params)}`}>
          <WobbleOverscroll className="shell-route-wobble" style={{ height: "100%" }}>
            {renderRoute(current, pop)}
          </WobbleOverscroll>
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
          <NowPlayingScene onCollapse={() => closeOverlay("expandedPlayer")} />
        </div>
      ) : null}

      {expanded ? null : <DownloadProgressStrip />}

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
      return null;
  }
}
