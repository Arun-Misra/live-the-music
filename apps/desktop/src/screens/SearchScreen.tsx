import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Artwork } from "../components/Artwork";
import { EmptyState } from "../components/EmptyState";
import { Icon, type IconName } from "../components/Icon";
import { TrackActionsButton } from "../components/TrackActionsButton";
import { formatTime } from "../lib/artwork";
import type { YouTubeSearchResult } from "../lib/desktop";
import { albums, artists, getTrack, getTracks, playlists as cataloguePlaylists } from "../data/catalogue";
import { podcastShows } from "../data/podcasts";
import { friends } from "../data/social";
import type { Track } from "../data/types";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./SearchScreen.css";

type SearchTabId = "tracks" | "podcasts" | "artists" | "albums" | "playlists" | "users";

const TABS: { id: SearchTabId; label: string }[] = [
  { id: "tracks", label: "Tracks" },
  { id: "podcasts", label: "Podcasts" },
  { id: "artists", label: "Artists" },
  { id: "albums", label: "Albums" },
  { id: "playlists", label: "Playlists" },
  { id: "users", label: "Users" },
];

const EXPLORE_GENRES = [
  "Pop",
  "Hip-Hop",
  "Rock",
  "Electronic",
  "R&B",
  "Indie",
  "Jazz",
  "Metal",
  "Classical",
];

const TOP_LABEL: Record<SearchTabId, string> = {
  tracks: "TOP SONG",
  podcasts: "TOP PODCAST",
  artists: "TOP ARTIST",
  albums: "TOP ALBUM",
  playlists: "TOP PLAYLIST",
  users: "",
};

type Kind = "track" | "artist" | "album" | "playlist";

/** Preview results carry their kind in the artist field; native results are tracks. */
function kindOf(result: YouTubeSearchResult): Kind {
  if (result.artist === "Artist") return "artist";
  if (result.artist === "Playlist") return "playlist";
  if (result.album && result.album === result.title) return "album";
  return "track";
}

function toTrack(result: YouTubeSearchResult): Track {
  const known = getTrack(result.videoId);
  if (known) return known;
  return {
    id: result.videoId,
    title: result.title,
    artist: result.artist,
    album: result.album ?? "",
    durationMs: result.durationMs ?? 0,
    seed: `${result.title}-${result.artist}`,
  };
}

/** Compose `TopResultCardPort` — the featured first result of a search tab. */
function TopResultCard({
  label,
  title,
  subtitle,
  seed,
  round,
  onClick,
}: {
  label: string;
  title: string;
  subtitle?: string;
  seed: string;
  round?: boolean;
  onClick?: () => void;
}) {
  return (
    <div className="search-top-result" role="button" tabIndex={0} onClick={onClick}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onClick?.();
        }
      }}
    >
      <Artwork seed={seed} radius={round ? "50%" : "14px"} style={{ width: 84, height: 84, flex: "none" }} />
      <div className="search-top-result-text">
        <span className="search-top-result-label">{label}</span>
        <span className="search-top-result-title truncate">{title}</span>
        {subtitle ? <span className="search-top-result-sub truncate">{subtitle}</span> : null}
      </div>
      <Icon name="play-arrow" size={34} className="search-top-result-play" />
    </div>
  );
}

/**
 * Full-route search — port of `SearchPortScreen`: bottom-rounded header with the
 * 46px search pill, mic affordance and the six filter chips, then recent
 * searches and genre chips when idle, and result rows grouped by tab.
 *
 * In the browser preview the UiProvider searches the bundled catalogue; inside
 * Tauri the same field drives the native YouTube Music command.
 */
export function SearchScreen() {
  const { pop, push } = useNavigation();
  const { playQueue, isPlayingId } = usePlayer();
  const { userPlaylists } = useLibrary();
  const { search } = useUi();
  const { run, clear, recent, results, loading, error, native, removeRecent, clearRecent } = search;

  const [query, setQuery] = useState(search.query);
  const trimmedQuery = query.trim();
  const [tab, setTab] = useState<SearchTabId>("tracks");
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  useEffect(() => {
    search.setQuery(query);
    const handle = window.setTimeout(() => {
      if (query.trim()) void run(query);
      else clear();
    }, 350);
    return () => window.clearTimeout(handle);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query]);

  const trackResults = useMemo(() => (results ?? []).filter((result) => kindOf(result) === "track"), [results]);
  const artistResults = useMemo(() => {
    const rows = (results ?? []).filter((result) => kindOf(result) === "artist");
    return rows.filter((row, index) => rows.findIndex((other) => other.title === row.title) === index);
  }, [results]);
  const albumResults = useMemo(() => {
    const rows = (results ?? []).filter((result) => kindOf(result) === "album");
    return rows.filter(
      (row, index) => rows.findIndex((other) => other.title === row.title && other.artist === row.artist) === index,
    );
  }, [results]);
  const playlistResults = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const catalogue = (results ?? [])
      .filter((result) => kindOf(result) === "playlist")
      .map((result) => ({ id: result.videoId, title: result.title, subtitle: "YouTube Music", seed: `playlist-${result.videoId}` }));
    const local = userPlaylists
      .filter((playlist) => !needle || playlist.name.toLowerCase().includes(needle))
      .map((playlist) => ({
        id: playlist.id,
        title: playlist.name,
        subtitle: `${playlist.trackIds.length} songs · local playlist`,
        seed: `playlist-${playlist.id}`,
      }));
    return [...local, ...catalogue];
  }, [results, query, userPlaylists]);

  const podcastResults = useMemo(() => {
    const needle = trimmedQuery.toLowerCase();
    return podcastShows
      .filter((show) => !needle || show.title.toLowerCase().includes(needle) || show.publisher.toLowerCase().includes(needle))
      .map((show) => ({ id: show.id, title: show.title, subtitle: show.publisher, seed: show.seed }));
  }, [trimmedQuery]);

  const userResults = useMemo(() => {
    const needle = trimmedQuery.toLowerCase();
    return friends
      .filter((friend) => !needle || friend.name.toLowerCase().includes(needle))
      .map((friend) => ({ id: friend.id, title: friend.name, subtitle: "Last.fm listener · preview", seed: friend.seed }));
  }, [trimmedQuery]);

  const queue = useMemo(() => trackResults.map(toTrack), [trackResults]);

  const playResult = (result: YouTubeSearchResult) => {
    const index = queue.findIndex((track) => track.id === result.videoId);
    playQueue(queue, index < 0 ? 0 : index, query.trim() || "Search");
  };

  const trimmed = query.trim();
  const showIdle = trimmed.length === 0;
  const currentCount =
    tab === "tracks"
      ? trackResults.length
      : tab === "artists"
        ? artistResults.length
        : tab === "albums"
          ? albumResults.length
          : tab === "playlists"
            ? playlistResults.length
            : tab === "podcasts"
              ? podcastResults.length
              : tab === "users"
                ? userResults.length
                : 0;

  return (
    <div className="search-screen">
      <div className="search-inner">
        <div className="search-header">
          <div className="search-header-row">
            <button type="button" className="icon-btn filled-tonal" aria-label="Back" onClick={pop}>
              <Icon name="arrow-back" size={20} filled />
            </button>
            <div className="search-pill">
              <Icon name="search" size={20} className={trimmed ? "search-pill-icon active" : "search-pill-icon"} />
              <input
                ref={inputRef}
                value={query}
                placeholder={tab === "users" ? "Search for a Last.fm user" : "Search YouTube Music."}
                aria-label="Search"
                onChange={(event) => setQuery(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === "Enter" && trimmed) void run(trimmed);
                }}
              />
              {query ? (
                <button
                  type="button"
                  className="search-pill-clear"
                  aria-label="Clear search"
                  onClick={() => {
                    setQuery("");
                    inputRef.current?.focus();
                  }}
                >
                  <Icon name="close" size={17} />
                </button>
              ) : null}
            </div>
            <button type="button" className="icon-btn search-mic" aria-label="Voice search" disabled>
              <Icon name="mic" size={21} filled />
            </button>
          </div>

          <div className="search-tabs" role="tablist" aria-label="Search filters">
            {TABS.map((entry) => (
              <button
                key={entry.id}
                type="button"
                role="tab"
                aria-selected={tab === entry.id}
                className={tab === entry.id ? "search-tab selected" : "search-tab"}
                onClick={() => setTab(entry.id)}
              >
                {entry.label}
              </button>
            ))}
          </div>
        </div>

        <div className="search-scroll">
          {showIdle ? (
            <>
              {recent.length > 0 ? (
                <>
                  <div className="search-section-head">
                    <h2>Recent searches</h2>
                    <button type="button" className="search-clear-all" onClick={clearRecent}>
                      Clear all
                    </button>
                  </div>
                  {recent.map((term) => (
                    <div
                      key={term}
                      className="search-history-row"
                      role="button"
                      tabIndex={0}
                      onClick={() => setQuery(term)}
                      onKeyDown={(event) => {
                        if (event.key === "Enter" || event.key === " ") {
                          event.preventDefault();
                          setQuery(term);
                        }
                      }}
                    >
                      <Icon name="history" size={20} />
                      <span className="search-history-term truncate">{term}</span>
                      <button
                        type="button"
                        className="search-history-remove"
                        aria-label={`Remove ${term}`}
                        onClick={(event) => {
                          event.stopPropagation();
                          removeRecent(term);
                        }}
                      >
                        <Icon name="close" size={15} />
                      </button>
                    </div>
                  ))}
                </>
              ) : null}

              <div className="search-explore">
                <h2>
                  <Icon name="explore" size={18} filled />
                  Explore genres &amp; moods
                </h2>
                <div className="search-genres">
                  {EXPLORE_GENRES.map((genre) => (
                    <button key={genre} type="button" className="search-genre" onClick={() => setQuery(genre)}>
                      {genre}
                    </button>
                  ))}
                </div>
              </div>
            </>
          ) : null}

          {!showIdle && loading ? (
            <div className="search-status">
              <span className="search-spinner" aria-hidden="true" />
              <p>Searching…</p>
            </div>
          ) : null}

          {!showIdle && !loading && currentCount === 0 ? (
            <EmptyState
              fill
              icon="search"
              title={error ?? `No results found for “${trimmed}”`}
            />
          ) : null}

          {!showIdle && !loading && currentCount > 0 ? (
            <div className="search-results">
              {!native ? (
                <p className="search-source">
                  Bundled preview catalogue · the desktop app searches YouTube Music natively
                </p>
              ) : null}

              {tab === "tracks" && trackResults.length > 0 ? (
                <TopResultCard
                  label={TOP_LABEL.tracks}
                  title={trackResults[0].title}
                  subtitle={[trackResults[0].artist, trackResults[0].album].filter(Boolean).join(" · ")}
                  seed={`${trackResults[0].title}-${trackResults[0].artist}`}
                  onClick={() => playResult(trackResults[0])}
                />
              ) : null}
              {tab === "tracks"
                ? trackResults.slice(1).map((result) => (
                    <ResultRow
                      key={`track-${result.videoId}`}
                      title={result.title}
                      subtitle={[result.artist, result.album].filter(Boolean).join(" · ")}
                      seed={`${result.title}-${result.artist}`}
                      playing={isPlayingId(result.videoId)}
                      trailing={result.durationMs ? formatTime(result.durationMs) : undefined}
                      trailingAction={<TrackActionsButton track={toTrack(result)} size="small" />}
                      onClick={() => playResult(result)}
                    />
                  ))
                : null}

              {tab === "artists" && artistResults.length > 0 ? (
                <TopResultCard
                  label={TOP_LABEL.artists}
                  title={artistResults[0].title}
                  subtitle="Artist"
                  seed={artists.find((artist) => artist.name === artistResults[0].title)?.seed ?? `artist-${artistResults[0].title}`}
                  round
                  onClick={() => {
                    const known = artists.find((artist) => artist.name === artistResults[0].title);
                    if (known) push("artist", { id: known.id });
                  }}
                />
              ) : null}
              {tab === "artists"
                ? artistResults.slice(1).map((result) => {
                    const known = artists.find((artist) => artist.name === result.title);
                    return (
                      <ResultRow
                        key={`artist-${result.videoId}`}
                        title={result.title}
                        subtitle="Artist"
                        seed={known?.seed ?? `artist-${result.title}`}
                        round
                        onClick={() => (known ? push("artist", { id: known.id }) : undefined)}
                      />
                    );
                  })
                : null}

              {tab === "albums" && albumResults.length > 0 ? (
                <TopResultCard
                  label={TOP_LABEL.albums}
                  title={albumResults[0].title}
                  subtitle={albumResults[0].artist}
                  seed={albums.find((album) => album.title === albumResults[0].title)?.seed ?? `album-${albumResults[0].title}`}
                  onClick={() => {
                    const known = albums.find((album) => album.title === albumResults[0].title);
                    if (known) push("album", { id: known.id });
                  }}
                />
              ) : null}
              {tab === "albums"
                ? albumResults.slice(1).map((result) => {
                    const known = albums.find((album) => album.title === result.title);
                    return (
                      <ResultRow
                        key={`album-${result.videoId}`}
                        title={result.title}
                        subtitle={result.artist}
                        seed={known?.seed ?? `album-${result.title}`}
                        onClick={() => (known ? push("album", { id: known.id }) : undefined)}
                      />
                    );
                  })
                : null}

              {tab === "playlists" && playlistResults.length > 0 ? (
                <TopResultCard
                  label={TOP_LABEL.playlists}
                  title={playlistResults[0].title}
                  subtitle={playlistResults[0].subtitle}
                  seed={cataloguePlaylists.find((p) => p.id === playlistResults[0].id)?.seed ?? playlistResults[0].seed}
                  onClick={() => {
                    const known = cataloguePlaylists.find((p) => p.id === playlistResults[0].id);
                    if (known) push("playlist", { id: known.id });
                  }}
                />
              ) : null}
              {tab === "playlists"
                ? playlistResults.slice(1).map((entry) => {
                    const known = cataloguePlaylists.find((playlist) => playlist.id === entry.id);
                    return (
                      <ResultRow
                        key={`playlist-${entry.id}`}
                        title={entry.title}
                        subtitle={entry.subtitle}
                        seed={known?.seed ?? entry.seed}
                        trailingIcon="queue-music"
                        onClick={() => {
                          if (userPlaylists.some((playlist) => playlist.id === entry.id)) {
                            const playlist = userPlaylists.find((item) => item.id === entry.id);
                            if (playlist) playQueue(getTracks(playlist.trackIds), 0, playlist.name);
                          } else if (known) {
                            push("playlist", { id: known.id });
                          }
                        }}
                      />
                    );
                  })
                : null}

              {tab === "podcasts" && podcastResults.length > 0 ? (
                <TopResultCard
                  label={TOP_LABEL.podcasts}
                  title={podcastResults[0].title}
                  subtitle={podcastResults[0].subtitle}
                  seed={podcastResults[0].seed}
                  onClick={() => push("podcast-show", { id: podcastResults[0].id })}
                />
              ) : null}
              {tab === "podcasts"
                ? podcastResults.slice(1).map((show) => (
                    <ResultRow
                      key={`podcast-${show.id}`}
                      title={show.title}
                      subtitle={show.subtitle}
                      seed={show.seed}
                      iconOverride="mic"
                      onClick={() => push("podcast-show", { id: show.id })}
                    />
                  ))
                : null}

              {tab === "users"
                ? userResults.map((user) => (
                    <ResultRow
                      key={`user-${user.id}`}
                      title={user.title}
                      subtitle={user.subtitle}
                      seed={user.seed}
                      round
                      iconOverride="person"
                      trailingAction={
                        <>
                          <button type="button" className="search-follow-btn" aria-label={`Follow ${user.title}`} title={`Follow ${user.title}`}>
                            <Icon name="person-add" size={20} />
                          </button>
                          <button type="button" className="search-follow-btn" aria-label={`Unfollow ${user.title}`} title={`Unfollow ${user.title}`}>
                            <Icon name="person-remove" size={20} />
                          </button>
                        </>
                      }
                      onClick={() => push("friend", { id: user.id })}
                    />
                  ))
                : null}
            </div>
          ) : null}
        </div>
      </div>
    </div>
  );
}

function ResultRow({
  title,
  subtitle,
  seed,
  round = false,
  playing = false,
  iconOverride,
  trailing,
  trailingIcon,
  trailingAction,
  onClick,
}: {
  title: string;
  subtitle?: string;
  seed: string;
  round?: boolean;
  playing?: boolean;
  iconOverride?: IconName;
  trailing?: string;
  trailingIcon?: IconName;
  trailingAction?: ReactNode;
  onClick?: () => void;
}) {
  return (
    <div
      className="search-result"
      role="button"
      tabIndex={0}
      onClick={onClick}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onClick?.();
        }
      }}
    >
      <Artwork
        seed={seed}
        radius={round ? "50%" : "10px"}
        icon={iconOverride ?? (round ? "person" : "music-note")}
        playing={playing}
        style={{ width: 44, height: 44, flex: "none" }}
      />
      <div className="search-result-text">
        <span className="search-result-title truncate">{title}</span>
        {subtitle ? <span className="search-result-sub truncate">{subtitle}</span> : null}
      </div>
      {trailing ? <span className="search-result-trailing">{trailing}</span> : null}
      {trailingIcon ? <Icon name={trailingIcon} size={20} /> : null}
      {trailingAction ? <span className="search-result-action">{trailingAction}</span> : null}
    </div>
  );
}
