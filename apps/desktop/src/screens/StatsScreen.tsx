import { useEffect, useMemo, useRef, useState } from "react";
import { Artwork } from "../components/Artwork";
import { ExpressiveHeader, HeaderAction, ProfileAvatar } from "../components/ExpressiveHeader";
import { Icon } from "../components/Icon";
import { Menu } from "../components/Menu";
import { PlayingBars } from "../components/PlayingBars";
import { albums, artists, getTrack, getTracks } from "../data/catalogue";
import {
  STATS_MODES,
  formatListeningTime,
  formatStatsCount,
  statsCaption,
  statsRows,
  statsSummary,
  type StatsMode,
  type StatsTrackRow,
} from "../data/stats";
import type { Track } from "../data/types";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./StatsScreen.css";

/**
 * Stats tab — port of `StatsPortScreen`: username + lifetime listen pills, the
 * Material 3 expressive stats hero (scrobbles, track/artist/album pills) and
 * the sortable listening list with date headers and now-playing highlight.
 *
 * The Compose screen reads the local history store or Last.fm. This build uses
 * the bundled preview snapshot and says so in the hero's source label.
 */
export function StatsScreen() {
  const { push } = useNavigation();
  const { toast } = useUi();
  const { currentTrack, playQueue, isPlayingId } = usePlayer();
  const [mode, setMode] = useState<StatsMode>("recent");
  const [menuOpen, setMenuOpen] = useState(false);
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  const sortButtonRef = useRef<HTMLButtonElement | null>(null);

  const rows = useMemo(() => statsRows(mode), [mode]);

  const queue = useMemo(
    () =>
      rows
        .filter((row): row is StatsTrackRow => row.kind === "track")
        .map((row) => getTrack(row.trackId))
        .filter((track): track is Track => Boolean(track)),
    [rows],
  );

  const playRow = (row: StatsTrackRow) => {
    const index = queue.findIndex((track) => track.id === row.trackId);
    playQueue(queue, index < 0 ? 0 : index, "Statistics");
  };

  const activeMode = STATS_MODES.find((entry) => entry.mode === mode) ?? STATS_MODES[0];
  const showNowPlaying = mode === "recent" && currentTrack !== null;

  return (
    <div className="stats-screen">
      <div className="stats-inner">
        <ExpressiveHeader
          title="Statistics"
          actions={
            <>
              <HeaderAction
                icon="refresh"
                label="Refresh stats"
                onClick={() => toast("Stats are a bundled preview snapshot")}
              />
              <HeaderAction icon="download" label="Downloads" onClick={() => push("downloads")} />
              <HeaderAction icon="search" label="Search" onClick={() => push("search")} />
              <ProfileAvatar label="Open account" onClick={() => push("settings")} />
            </>
          }
        />

        <div className="stats-identity">
          <button type="button" className="stats-pill" onClick={() => push("friends")}>
            Malle Jalle
          </button>
          <span className="stats-pill stats-listen">
            <Icon name="headphones" size={18} filled />
            {formatListeningTime(statsSummary.listeningMs)}
          </span>
        </div>

        <StatsCard onOpenGenres={() => push("genres")} />

        <section className="stats-list-card">
          <header className="stats-list-header">
            <h2>List</h2>
            <button
              ref={sortButtonRef}
              type="button"
              className="stats-sort"
              onClick={() => {
                setAnchor(sortButtonRef.current?.getBoundingClientRect() ?? null);
                setMenuOpen((value) => !value);
              }}
            >
              <Icon name={activeMode.icon} size={15} />
              {activeMode.label}
              <Icon name="expand-more" size={15} />
            </button>
          </header>
          <Menu
            open={menuOpen}
            onClose={() => setMenuOpen(false)}
            anchor={anchor}
            items={STATS_MODES.map((entry) => ({
              id: entry.mode,
              label: entry.label,
              icon: entry.icon,
              onSelect: () => setMode(entry.mode),
            }))}
          />
          <div className="stats-list-scroll">
            <p className="stats-caption">{statsCaption[mode]}</p>

            {showNowPlaying ? (
              <NowPlayingRow
                track={currentTrack}
                playing={isPlayingId(currentTrack.id)}
                onClick={() => playQueue([currentTrack, ...queue], 0, "Statistics")}
              />
            ) : null}

            {rows.length === 0 ? (
              <p className="stats-empty">
                No listening history yet. Completed plays land here automatically once the native
                player records them.
              </p>
            ) : null}

            {rows.map((row, index) => {
              if (row.kind === "date") {
                return (
                  <h3 className="stats-date" key={`date-${row.label}-${index}`}>
                    {row.label}
                  </h3>
                );
              }
              if (row.kind === "artist") {
                const artist = artists.find((entry) => entry.id === row.artistId);
                if (!artist) return null;
                return (
                  <div
                    key={`artist-${artist.id}`}
                    className="stats-row"
                    role="button"
                    tabIndex={0}
                    onClick={() => push("artist", { id: artist.id })}
                    onKeyDown={(event) => {
                      if (event.key === "Enter" || event.key === " ") {
                        event.preventDefault();
                        push("artist", { id: artist.id });
                      }
                    }}
                  >
                    <Artwork
                      seed={artist.seed}
                      radius="50%"
                      style={{ width: 52, height: 52, flex: "none" }}
                      icon="person"
                    />
                    <div className="stats-row-text">
                      <span className="stats-row-title truncate">{artist.name}</span>
                      <span className="stats-row-subtitle">{row.plays} plays</span>
                    </div>
                    <span className="stats-row-count">{row.plays}×</span>
                  </div>
                );
              }
              if (row.kind === "album") {
                const album = albums.find((entry) => entry.id === row.albumId);
                if (!album) return null;
                const tracks = getTracks(album.trackIds);
                return (
                  <div
                    key={`album-${album.id}`}
                    className="stats-row"
                    role="button"
                    tabIndex={0}
                    onClick={() => push("album", { id: album.id })}
                    onKeyDown={(event) => {
                      if (event.key === "Enter" || event.key === " ") {
                        event.preventDefault();
                        push("album", { id: album.id });
                      }
                    }}
                    onContextMenu={(event) => {
                      if (tracks.length === 0) return;
                      event.preventDefault();
                      playQueue(tracks, 0, album.title);
                    }}
                  >
                    <Artwork seed={album.seed} style={{ width: 52, height: 52, flex: "none" }} />
                    <div className="stats-row-text">
                      <span className="stats-row-title truncate">{album.title}</span>
                      <span className="stats-row-subtitle truncate">{album.artist}</span>
                    </div>
                    <span className="stats-row-count">{row.plays}×</span>
                  </div>
                );
              }
              const track = getTrack(row.trackId);
              if (!track) return null;
              return (
                <div
                  key={`track-${row.trackId}-${row.atMs ?? index}`}
                  className="stats-row"
                  role="button"
                  tabIndex={0}
                  onClick={() => playRow(row)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter" || event.key === " ") {
                      event.preventDefault();
                      playRow(row);
                    }
                  }}
                >
                  <Artwork
                    seed={track.seed}
                    playing={isPlayingId(track.id)}
                    style={{ width: 52, height: 52, flex: "none" }}
                  />
                  <div className="stats-row-text">
                    <span className="stats-row-title truncate">{track.title}</span>
                    <span className="stats-row-subtitle truncate">{track.artist}</span>
                  </div>
                  {row.badge ? <span className="stats-row-count">{row.badge}</span> : null}
                </div>
              );
            })}
          </div>
        </section>
      </div>
    </div>
  );
}

function StatsCard({ onOpenGenres }: { onOpenGenres: () => void }) {
  const scrobbles = useAnimatedCount(statsSummary.scrobbles);
  return (
    <section className="stats-hero">
      <div className="stats-hero-inner">
        <div className="stats-hero-count">
          <span className="stats-hero-number">{formatStatsCount(scrobbles)}</span>
          <span className="stats-hero-label">Scrobbles</span>
          <span className="stats-hero-source">{statsSummary.sourceLabel}</span>
        </div>
        <button type="button" className="stats-hero-arrow" aria-label="View genres" onClick={onOpenGenres}>
          <Icon name="arrow-forward" size={22} filled />
        </button>
      </div>
      <div className="stats-hero-pills">
        <StatPill label="Tracks" value={statsSummary.trackCount} />
        <StatPill label="Artists" value={statsSummary.artistCount} />
        <StatPill label="Albums" value={statsSummary.albumCount} />
      </div>
    </section>
  );
}

function StatPill({ label, value }: { label: string; value: number }) {
  const animated = useAnimatedCount(value);
  return (
    <div className="stats-pill-box">
      <span className="stats-pill-value">{formatStatsCount(animated)}</span>
      <span className="stats-pill-label">{label}</span>
    </div>
  );
}

function NowPlayingRow({
  track,
  playing,
  onClick,
}: {
  track: Track;
  playing: boolean;
  onClick: () => void;
}) {
  return (
    <div className="stats-row now-playing" role="button" tabIndex={0} onClick={onClick}>
      <span className="stats-row-art">
        <Artwork seed={track.seed} style={{ width: 52, height: 52 }} />
        <span className="stats-row-bars">
          <PlayingBars />
        </span>
      </span>
      <div className="stats-row-text">
        <span className="stats-row-title truncate">{track.title}</span>
        <span className="stats-row-subtitle truncate">{track.artist}</span>
      </div>
      <span className="stats-now-pill">
        <span className={playing ? "stats-now-dot live" : "stats-now-dot"} />
        Now Playing
      </span>
    </div>
  );
}

/** Bouncy count-up — port of `rememberAnimatedCount` (very low stiffness). */
function useAnimatedCount(target: number): number {
  const [value, setValue] = useState(0);
  const fromRef = useRef(0);

  useEffect(() => {
    const from = fromRef.current;
    const start = performance.now();
    const duration = 900;
    let frame = 0;

    const tick = (now: number) => {
      const progress = Math.min(1, (now - start) / duration);
      const eased = 1 - Math.pow(1 - progress, 3);
      const next = from + (target - from) * eased;
      fromRef.current = next;
      setValue(Math.round(next));
      if (progress < 1) frame = requestAnimationFrame(tick);
    };

    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [target]);

  return value;
}
