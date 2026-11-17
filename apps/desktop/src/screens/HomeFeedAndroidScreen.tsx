import { useMemo, useState, useEffect, type ReactNode } from "react";
import { AdaptiveShelfRow } from "../components/AdaptiveShelfRow";
import { ChartCard } from "../components/ChartCard";
import { EmptyState } from "../components/EmptyState";
import { ExpressiveHeader, HeaderAction, ProfileAvatar } from "../components/ExpressiveHeader";
import { FeedChips } from "../components/FeedChips";
import { GreetingHeader } from "../components/GreetingHeader";
import { InfiniteRadioHero } from "../components/InfiniteRadioHero";
import { LibraryCollageCard } from "../components/LibraryCollageCard";
import { MediaCard } from "../components/MediaCard";
import { QuickTile } from "../components/QuickTile";
import { SectionHeader } from "../components/SectionHeader";
import { FeedSkeleton } from "../components/Skeleton";
import { SpotlightCard } from "../components/SpotlightCard";
import { TrackMiniTray } from "../components/TrackMiniTray";
import { TrackRow } from "../components/TrackRow";
import { ArtistCard } from "../components/ArtistCard";
import {
  albums,
  getAlbumForTrack,
  getPlaylist,
  getTrack,
  getTracks,
  playlistTracks,
  trackArtist,
} from "../data/catalogue";
import {
  becauseYouListen,
  chartEntries,
  discoveryTracks,
  featuredMixes,
  freshFinds,
  heavyRotation,
  infiniteRadioPicks,
  jumpBackIn,
  quickPicks,
  quickTiles,
  shelves,
  spotlight,
  tasteTags,
  topArtists,
} from "../data/feed";
import { libraryCards, mixesToExplore } from "../data/homeNative";
import { podcastShows } from "../data/podcasts";
import type { Track } from "../data/types";
import { cardDimensions } from "../lib/cards";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./HomeFeedAndroidScreen.css";

const CHIPS = [
  "Podcasts",
  "Romance",
  "Feel good",
  "Relax",
  "Party",
  "Sad",
  "Energize",
  "Sleep",
  "Workout",
  "Commute",
  "Focus",
];

type FeedItem = {
  id: string;
  tags: string[];
  spotlight?: boolean;
  render: (shape: { top: boolean; bottom: boolean }) => ReactNode;
};

/**
 * Home feed — desktop port of Compose `HomeFeedAndroidScreen`.
 *
 * Mirrors the Android feed's section catalogue, rounded container shapes,
 * chips, greeting, Infinite Radio, quick access, and section pipeline. This
 * build renders the bundled preview catalogue so the screen is fully
 * navigable; refresh reports preview content instead of fetching.
 */
export function HomeFeedAndroidScreen() {
  const { push, setTab } = useNavigation();
  const { toast, showDownloadNotice } = useUi();
  const { playQueue, currentTrack, isPlayingId, addToQueue, playNext } = usePlayer();
  const library = useLibrary();
  const [chip, setChip] = useState<string | null>(null);
  const [trayTrack, setTrayTrack] = useState<Track | null>(null);
  const [loading, setLoading] = useState(true);
  const [updatedAt] = useState(() => new Date());

  useEffect(() => {
    const handle = window.setTimeout(() => setLoading(false), 450);
    return () => window.clearTimeout(handle);
  }, []);

  const openTrackMenu = (track: Track, source: string) => {
    const items = [
      { id: "play", label: "Play now", icon: "play-arrow" as const, onSelect: () => playQueue([track], 0, source) },
      { id: "next", label: "Play next", icon: "queue-play-next" as const, onSelect: () => playNext(track) },
      { id: "queue", label: "Add to queue", icon: "queue-music" as const, onSelect: () => addToQueue(track) },
      {
        id: "like",
        label: library.isLiked(track.id) ? "Remove from Liked Songs" : "Save to Liked Songs",
        icon: "favorite" as const,
        onSelect: () => {
          library.toggleLike(track.id);
          toast(library.isLiked(track.id) ? "Removed from Liked Songs" : "Saved to Liked Songs");
        },
      },
      {
        id: "artist",
        label: "Go to artist",
        icon: "person" as const,
        onSelect: () => push("artist", { id: trackArtist(track)?.id ?? "" }),
      },
      {
        id: "album",
        label: "Go to album",
        icon: "album" as const,
        onSelect: () => push("album", { id: albums.find((album) => album.title === track.album)?.id ?? "" }),
      },
    ];
    return items;
  };

  const cardMenu = (id: string) => ({
    pinned: library.isSectionPinned(id),
    onTogglePin: () => library.toggleSectionPinned(id),
    onHide: () => library.toggleSectionHidden(id),
  });

  const shufflable = (tracks: Track[], label: string) => () => {
    if (tracks.length === 0) return;
    playQueue([...tracks].sort(() => Math.random() - 0.5), 0, label);
  };

  const playFrom = (tracks: Track[], index: number, label: string) => {
    playQueue(tracks, index, label);
  };

  const trackRow = (track: Track, tracks: Track[], index: number, source: string) => (
    <TrackRow
      key={track.id}
      title={track.title}
      subtitle={track.artist}
      seed={track.seed}
      multiline
      active={currentTrack?.id === track.id}
      playing={isPlayingId(track.id)}
      menuItems={openTrackMenu(track, source)}
      onMenu={() => setTrayTrack(track)}
      onClick={() => playFrom(tracks, index, source)}
    />
  );

  const cardRow = (tracks: Track[], source: string, icon?: "explore", badge?: string) => (
    <div className="feed-row">
      {tracks.map((track, index) => (
        <MediaCard
          key={track.id}
          title={track.title}
          subtitle={track.artist}
          seed={track.seed}
          icon={icon}
          badge={badge}
          playing={isPlayingId(track.id)}
          onClick={() => playFrom(tracks, index, source)}
          onMenu={() => setTrayTrack(track)}
        />
      ))}
    </div>
  );

  const items = useMemo<FeedItem[]>(() => {
    const list: FeedItem[] = [
      {
        id: "taste_strip",
        tags: ["Made for you"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader title="My genres" subtitle="Tap a vibe to start instant radio" />
            <div className="feed-row feed-tags">
              {tasteTags.map((tag) => (
                <button
                  key={tag}
                  type="button"
                  className="feed-tag"
                  onClick={() => push("genres")}
                >
                  <span className="feed-tag-dot" />
                  {tag.charAt(0).toUpperCase() + tag.slice(1)}
                </button>
              ))}
            </div>
          </SectionSurface>
        ),
      },
      {
        id: "from_your_library",
        tags: ["Made for you"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader title="From your library" subtitle="Playlists and saved music" menu={cardMenu("from_your_library")} />
            <div className="feed-row">
              {libraryCards.map((card) => (
                <LibraryCollageCard
                  key={card.id}
                  title={card.title}
                  subtitle={card.subtitle}
                  seed={card.seed}
                  icon="playlist-play"
                  onClick={() => setTab("playlists")}
                  onMenu={() => setTab("playlists")}
                />
              ))}
            </div>
          </SectionSurface>
        ),
      },
      {
        id: "mixes_to_explore",
        tags: ["Made for you"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader title="Mixes to explore" subtitle="Familiar favorites, fresh combinations" menu={cardMenu("mixes_to_explore")} />
            <div className="feed-row">
              {mixesToExplore.map((card) => (
                <MediaCard
                  key={card.id}
                  title={card.title}
                  subtitle={card.subtitle}
                  seed={card.seed}
                  icon="auto-awesome"
                  onClick={() => playQueue(discoveryTracks, 0, card.title)}
                  onMenu={() => playQueue(discoveryTracks, 0, card.title)}
                />
              ))}
            </div>
          </SectionSurface>
        ),
      },
      {
        id: "discover_new_music",
        tags: ["Made for you", "Discover"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader
              title="Discover New Music"
              subtitle="Handpicked tracks matched to your taste"
              actionText="See all"
              actionIcon="arrow-forward-ios"
              onAction={() => push("discover")}
              menu={cardMenu("discover_new_music")}
            />
            <AdaptiveShelfRow
              itemCount={discoveryTracks.length}
              compactItemWidth={(availableWidth) => cardDimensions(availableWidth).squareWidth}
              item={(index, width) => {
                const track = discoveryTracks[index];
                return (
                  <MediaCard
                    title={track.title}
                    subtitle={track.artist}
                    seed={track.seed}
                    icon="explore"
                    badge="DISCOVER"
                    width={width}
                    playing={isPlayingId(track.id)}
                    onClick={() => playFrom(discoveryTracks, index, "Discover New Music")}
                    onMenu={() => setTrayTrack(track)}
                  />
                );
              }}
            />
          </SectionSurface>
        ),
      },
      {
        id: "quick_picks",
        tags: ["Made for you"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader
              title="Quick picks"
              subtitle="Trending songs worth playing now"
              onShuffle={shufflable(quickPicks, "Quick Picks")}
              menu={cardMenu("quick_picks")}
            />
            <QuickPicks
              tracks={quickPicks}
              renderRow={(track, index) => trackRow(track, quickPicks, index, "Quick Picks")}
            />
          </SectionSurface>
        ),
      },
      {
        id: "because_you_listen_to",
        tags: ["Made for you"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader
              title="Because you listen to Kestrel & Kite"
              subtitle="Similar moods, new names"
              onShuffle={shufflable(becauseYouListen, "Because you listen to Kestrel & Kite")}
              menu={cardMenu("because_you_listen_to")}
            />
            {cardRow(becauseYouListen, "Because you listen to Kestrel & Kite")}
          </SectionSurface>
        ),
      },
      {
        id: "fresh_finds",
        tags: ["Made for you", "Discover"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader
              title="Fresh finds"
              subtitle="New tracks beyond your usual rotation"
              onShuffle={shufflable(freshFinds, "Fresh finds")}
              menu={cardMenu("fresh_finds")}
            />
            {cardRow(freshFinds, "Fresh finds", undefined, "NEW")}
          </SectionSurface>
        ),
      },
      {
        id: "jump_back_in",
        tags: ["Made for you"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader
              title="Jump back in"
              subtitle="Pick up where you left off"
              onShuffle={shufflable(jumpBackIn, "Jump back in")}
              menu={cardMenu("jump_back_in")}
            />
            {cardRow(jumpBackIn, "Jump back in")}
          </SectionSurface>
        ),
      },
      {
        id: "mixed_for_you",
        tags: ["Made for you"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader
              title="Mixed for you"
              subtitle="A station for every part of the day"
              onShuffle={shufflable(discoveryTracks, "Mixed for you")}
              menu={cardMenu("mixed_for_you")}
            />
            <div className="feed-row">
              {featuredMixes.map((mix) => {
                const tracks = getTracks(mix.trackIds);
                return (
                  <MediaCard
                    key={mix.id}
                    title={mix.title}
                    subtitle={mix.subtitle}
                    seed={mix.seed}
                    icon="auto-awesome"
                    playing={tracks.some((track) => isPlayingId(track.id))}
                    onClick={() => playFrom(tracks, 0, mix.title)}
                    onMenu={() => playFrom(tracks, 0, mix.title)}
                  />
                );
              })}
            </div>
          </SectionSurface>
        ),
      },
      {
        id: "spotlight_hero",
        tags: ["Made for you"],
        spotlight: true,
        render: () => {
          const artist = getTracks([spotlight.topTrackId])[0];
          return (
            <div className="feed-spotlight">
              <SpotlightCard
                artist={spotlight.headline}
                seed="artist-spotlight-juniper"
                topTrackTitle={artist?.title}
                label={spotlight.label}
                onOpenArtist={() => push("artist", { id: spotlight.artistId })}
                onPlayRadio={() => playQueue(discoveryTracks, 0, "Artist Spotlight")}
              />
            </div>
          );
        },
      },
      {
        id: "top_artists",
        tags: ["Made for you"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader
              title="Top artists"
              subtitle="Your most-played voices this month"
              actionText="See all"
              onAction={() => setTab("stats")}
              menu={cardMenu("top_artists")}
            />
            <div className="feed-row feed-artists">
              {topArtists.map((artist) => (
                <ArtistCard
                  key={artist.id}
                  name={artist.name}
                  seed={artist.seed}
                  top={topArtists.indexOf(artist) < 3}
                  onClick={() => push("artist", { id: artist.id })}
                />
              ))}
            </div>
          </SectionSurface>
        ),
      },
      {
        id: "heavy_rotation",
        tags: ["Made for you"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader
              title="Heavy rotation"
              subtitle="On repeat lately"
              onShuffle={shufflable(heavyRotation, "Heavy rotation")}
              menu={cardMenu("heavy_rotation")}
            />
            {cardRow(heavyRotation, "Heavy rotation")}
          </SectionSurface>
        ),
      },
      {
        id: "albums_in_rotation",
        tags: ["Made for you"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader
              title="Albums in rotation"
              subtitle="Full records worth the time"
              menu={cardMenu("albums_in_rotation")}
            />
            <div className="feed-row">
              {albums.slice(0, 8).map((album) => (
                <MediaCard
                  key={album.id}
                  title={album.title}
                  subtitle={album.artist}
                  seed={album.seed}
                  icon="album"
                  onClick={() => push("album", { id: album.id })}
                  onMenu={() => push("album", { id: album.id })}
                />
              ))}
            </div>
          </SectionSurface>
        ),
      },
      {
        id: "trending_charts",
        tags: ["Charts"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader
              title="Trending now"
              subtitle="Most popular right now · tap a rank to play"
              onShuffle={() => {
                const chartTracks = chartEntries
                  .map((entry) => getTrack(entry.trackId))
                  .filter((track): track is Track => Boolean(track));
                if (chartTracks.length > 0) playQueue([...chartTracks].sort(() => Math.random() - 0.5), 0, "Top Charts");
              }}
              menu={cardMenu("trending_charts")}
            />
            <div className="feed-row feed-charts">
              {chartEntries.map((entry) => {
                const track = getTrack(entry.trackId);
                if (!track) return null;
                const index = chartEntries.findIndex((candidate) => candidate.trackId === entry.trackId);
                return (
                  <ChartCard
                    key={entry.trackId}
                    rank={index + 1}
                    title={track.title}
                    artist={track.artist}
                    seed={track.seed}
                    onClick={() =>
                      playFrom(
                        chartEntries.map((candidate) => getTrack(candidate.trackId)).filter(Boolean) as Track[],
                        index,
                        "Top Charts",
                      )
                    }
                    onMenu={() => setTrayTrack(track)}
                  />
                );
              })}
            </div>
          </SectionSurface>
        ),
      },
      {
        id: "moods_genres",
        tags: ["Made for you"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader
              title="Moods & genres"
              subtitle="Choose a feeling or a sound"
              actionText="See all"
              actionIcon="arrow-forward-ios"
              onAction={() => push("moods")}
              menu={cardMenu("moods_genres")}
            />
            <div className="feed-row feed-tags">
              {["Chill", "Focus", "Energy", "Late night"].map((tag) => (
                <button
                  key={tag}
                  type="button"
                  className="feed-tag"
                  onClick={() => push("moods")}
                >
                  <span className="feed-tag-dot" />
                  {tag}
                </button>
              ))}
            </div>
          </SectionSurface>
        ),
      },
      {
        id: "podcasts",
        tags: ["Made for you", "Discover", "Podcasts"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader
              title="Podcasts"
              subtitle="Shows and episodes for you"
              actionText="See all"
              actionIcon="arrow-forward-ios"
              onAction={() => push("podcasts")}
              menu={cardMenu("podcasts")}
            />
            <div className="feed-row">
              {podcastShows.slice(0, 6).map((show) => (
                <MediaCard
                  key={show.id}
                  title={show.title}
                  subtitle={show.publisher}
                  seed={show.seed}
                  icon="smart-display"
                  onClick={() => push("podcast-show", { id: show.id })}
                  onMenu={() => push("podcast-show", { id: show.id })}
                />
              ))}
            </div>
          </SectionSurface>
        ),
      },
      {
        id: "new_releases",
        tags: ["New releases"],
        render: (shape) => (
          <SectionSurface {...shape}>
            <SectionHeader
              title="New releases"
              subtitle="Out this week"
              actionText="See all"
              actionIcon="arrow-forward-ios"
              onAction={() => push("new-releases")}
              menu={cardMenu("new_releases")}
            />
            <div className="feed-row">
              {shelves
                .find((shelf) => shelf.id === "new")
                ?.entries.map((entry) => (
                  <MediaCard
                    key={entry.id}
                    title={entry.title}
                    subtitle={entry.subtitle}
                    seed={entry.seed}
                    icon="album"
                    badge="New"
                    onClick={() => push("album", { id: entry.id })}
                    onMenu={() => push("album", { id: entry.id })}
                  />
                ))}
            </div>
          </SectionSurface>
        ),
      },
    ];
    return list;
  }, [currentTrack, library, push, isPlayingId]);

  const visible = items
    .filter(
      (item) =>
        !library.isSectionHidden(item.id) && (chip === null || item.tags.includes(chip)),
    )
    .sort((a, b) => {
      const order = library.homeSectionsOrder;
      if (order.length === 0) return 0;
      const aIndex = order.indexOf(a.id);
      const bIndex = order.indexOf(b.id);
      if (aIndex < 0 && bIndex < 0) return 0;
      if (aIndex < 0) return 1;
      if (bIndex < 0) return -1;
      return aIndex - bIndex;
    });

  const hasSectionsBelow = visible.length > 0;
  const quickAccess = chip === null;

  return (
    <div className="home-feed-android-screen">
      <div className="home-feed-android-inner">
        <ExpressiveHeader
        title="Home"
        actions={
          <>
            <HeaderAction
              icon="refresh"
              label="Refresh home"
              onClick={() => toast("Feed is showing bundled preview content")}
            />
            <HeaderAction icon="download" label="Downloads" onClick={() => push("downloads")} />
            <HeaderAction icon="search" label="Search" onClick={() => push("search")} />
            <ProfileAvatar label="Open account" onClick={() => push("settings")} />
          </>
        }
      />

      <FeedChips chips={CHIPS} selected={chip} onSelect={setChip} />

      <div className="home-feed-android-scroll">
        {loading ? (
          <FeedSkeleton />
        ) : (
          <>
            {chip === null ? <GreetingHeader name="Kanha" /> : null}

        {chip === null ? (
          <InfiniteRadioHero
            enabled={infiniteRadioPicks.length > 0}
            onPlay={() => playQueue(infiniteRadioPicks, 0, "Infinite Radio")}
          />
        ) : null}

        {quickAccess ? (
          <SectionSurface top={false} bottom={hasSectionsBelow}>
            <SectionHeader title="Quick access" />
            <div className="feed-row feed-tiles">
              {quickTiles.map((tile) => (
                <QuickTile
                  key={tile.id}
                  tile={tile}
                  onClick={() => {
                    if (tile.kind === "playlist" && tile.playlistId) {
                      push("playlist", { id: tile.playlistId });
                      return;
                    }
                    if (tile.kind === "new") {
                      push("new-releases");
                      return;
                    }
                    if (tile.kind === "discover") {
                      push("discover");
                      return;
                    }
                    const playlist = tile.playlistId ? getPlaylist(tile.playlistId) : undefined;
                    const tracks = playlist ? playlistTracks(playlist) : getTracks(tile.trackIds);
                    if (tracks.length > 0) playQueue(tracks, 0, tile.title);
                  }}
                />
              ))}
            </div>
          </SectionSurface>
        ) : null}

        {visible.length === 0 ? (
          <EmptyState
            icon="search-off"
            title="Nothing in this filter yet"
            body="This preview feed has no shelves tagged with that filter. Pick another chip or head back to All."
            primaryLabel="Show all"
            onPrimary={() => setChip(null)}
            secondaryLabel="Search music"
            onSecondary={() => push("search")}
          />
        ) : null}

        {visible.map((item, index) => {
          const previous = visible[index - 1];
          const following = visible[index + 1];
          if (item.spotlight) return <div key={item.id}>{item.render({ top: true, bottom: true })}</div>;
          const top = (index === 0 && !quickAccess) || previous?.spotlight === true;
          const bottom = !following || following.spotlight === true;
          return <div key={item.id}>{item.render({ top, bottom })}</div>;
        })}

        {visible.length > 0 ? (
          <footer className="feed-footer">
            Updated{" "}
            {updatedAt.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })} · Made for
            you from your taste
          </footer>
        ) : null}
        </>
      )}
      </div>
      </div>

      {trayTrack ? (
        <TrackMiniTray
          open
          onClose={() => setTrayTrack(null)}
          data={{ title: trayTrack.title, artist: trayTrack.artist, album: trayTrack.album }}
          actions={{
            play: () => {
              playQueue(quickPicks, Math.max(0, quickPicks.findIndex((t) => t.id === trayTrack.id)), "Quick Picks");
              setTrayTrack(null);
            },
            playNext: () => {
              playNext(trayTrack);
              setTrayTrack(null);
            },
            addToQueue: () => {
              addToQueue(trayTrack);
              setTrayTrack(null);
            },
            download: () => {
              library.toggleDownload(trayTrack.id);
              showDownloadNotice(`Downloading “${trayTrack.title}”`);
              setTrayTrack(null);
            },
            addToPlaylist: () => {
              setTab("playlists");
              setTrayTrack(null);
            },
            openAlbum: (() => {
              const album = getAlbumForTrack(trayTrack);
              return album ? () => { push("album", { id: album.id }); setTrayTrack(null); } : undefined;
            })(),
            openArtist: (() => {
              const artist = trackArtist(trayTrack);
              return artist ? () => { push("artist", { id: artist.id }); setTrayTrack(null); } : undefined;
            })(),
          }}
        />
      ) : null}
    </div>
  );
}

function SectionSurface({
  top = true,
  bottom = true,
  children,
}: {
  top?: boolean;
  bottom?: boolean;
  children: ReactNode;
}) {
  const classes = ["feed-section"];
  if (top) classes.push("round-top");
  if (bottom) classes.push("round-bottom");
  return (
    <section className={classes.join(" ")}>
      <div className="feed-section-inner">{children}</div>
    </section>
  );
}

function QuickPicks({
  tracks,
  renderRow,
}: {
  tracks: Track[];
  renderRow: (track: Track, index: number) => ReactNode;
}) {
  const columns: Track[][] = [];
  const columnCount = 3;
  const perColumn = Math.ceil(tracks.length / columnCount);
  for (let index = 0; index < tracks.length; index += perColumn) {
    columns.push(tracks.slice(index, index + perColumn));
  }
  return (
    <div className="feed-row feed-quick-picks">
      {columns.map((column, columnIndex) => (
        <div className="feed-quick-picks-column" key={columnIndex}>
          {column.map((track, rowIndex) => renderRow(track, columnIndex * 3 + rowIndex))}
        </div>
      ))}
    </div>
  );
}
