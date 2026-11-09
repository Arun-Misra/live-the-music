import { useMemo, useState } from "react";
import { Artwork } from "../components/Artwork";
import { Dialog, DialogButton } from "../components/Dialog";
import { EmptyState } from "../components/EmptyState";
import { ExpressiveHeader, HeaderAction } from "../components/ExpressiveHeader";
import { Icon } from "../components/Icon";
import { TrackRow } from "../components/TrackRow";
import { formatTime } from "../lib/artwork";
import { getTracks, playlists as cataloguePlaylists } from "../data/catalogue";
import type { Track } from "../data/types";
import { useLibrary, type UserPlaylist } from "../state/library";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./PlaylistsScreen.css";

const SORTS = ["Recent", "Name", "Updated"] as const;

/**
 * Playlists tab — port of `PlaylistsPortScreen`. Local editable playlists,
 * Liked Songs and the bundled YouTube Music catalogue share one list; the local
 * ones open inline with rename/delete/reorder, exactly like the Compose screen,
 * while catalogue playlists push the playlist detail route.
 */
export function PlaylistsScreen() {
  const { push } = useNavigation();
  const library = useLibrary();
  const { playQueue, isPlayingId } = usePlayer();
  const { toast } = useUi();

  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<(typeof SORTS)[number]>("Recent");
  const [createOpen, setCreateOpen] = useState(false);
  const [draft, setDraft] = useState("");
  const [importOpen, setImportOpen] = useState(false);
  const [importUrl, setImportUrl] = useState("");
  const [importName, setImportName] = useState("");
  const [openId, setOpenId] = useState<string | null>(null);
  const [likedOpen, setLikedOpen] = useState(false);

  const likedTracks = getTracks(library.library.likedIds);
  const synced = cataloguePlaylists.filter((playlist) => !playlist.system);
  const openPlaylist = openId ? library.playlistById(openId) : undefined;

  const visibleLocal = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const filtered = library.userPlaylists.filter(
      (playlist) =>
        !needle ||
        playlist.name.toLowerCase().includes(needle) ||
        playlist.description.toLowerCase().includes(needle),
    );
    if (sort === "Name") return [...filtered].sort((a, b) => a.name.localeCompare(b.name));
    if (sort === "Updated") return [...filtered].sort((a, b) => b.updatedAt - a.updatedAt);
    return filtered;
  }, [library.userPlaylists, query, sort]);

  const visibleSynced = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return synced;
    return synced.filter((playlist) => playlist.title.toLowerCase().includes(needle));
  }, [query, synced]);

  if (openPlaylist) {
    return (
      <LocalPlaylistDetail
        playlist={openPlaylist}
        onBack={() => setOpenId(null)}
        onDeleted={() => setOpenId(null)}
      />
    );
  }

  if (likedOpen) {
    return <LikedSongsDetail tracks={likedTracks} onBack={() => setLikedOpen(false)} />;
  }

  const playPlaylist = (playlist: UserPlaylist, shuffle = false) => {
    const tracks = getTracks(playlist.trackIds);
    if (tracks.length === 0) return;
    playQueue(shuffle ? [...tracks].sort(() => Math.random() - 0.5) : tracks, 0, playlist.name);
  };

  return (
    <div className="playlists-screen">
      <div className="playlists-inner">
        <ExpressiveHeader
          title="Playlists"
          subtitle={`${library.userPlaylists.length} yours · ${synced.length} from YouTube Music`}
          actions={
            <>
              <HeaderAction icon="cloud-download" label="Import YouTube playlist" onClick={() => setImportOpen(true)} />
              <HeaderAction icon="add" label="Create playlist" onClick={() => setCreateOpen(true)} />
            </>
          }
        />

        <div className="playlists-search">
          <Icon name="search" size={20} />
          <input
            type="search"
            value={query}
            placeholder="Search playlists"
            aria-label="Search playlists"
            onChange={(event) => setQuery(event.target.value)}
          />
        </div>

        <div className="playlists-sort">
          {SORTS.map((label) => (
            <button
              key={label}
              type="button"
              className={sort === label ? "playlists-chip selected" : "playlists-chip"}
              onClick={() => setSort(label)}
            >
              {label}
            </button>
          ))}
          <span className="playlists-sort-gap" />
          <button type="button" className="playlists-generate" onClick={() => push("generator")}>
            Generate
          </button>
        </div>

        <div className="playlists-scroll">
          <button type="button" className="liked-card" onClick={() => setLikedOpen(true)}>
            <span className="liked-card-art">
              <Icon name="favorite" size={30} filled />
            </span>
            <span className="liked-card-text">
              <span className="liked-card-title">Liked Songs</span>
              <span className="liked-card-subtitle">
                {likedTracks.length} songs · saved on this device
              </span>
            </span>
            <span
              role="button"
              tabIndex={0}
              className="icon-btn liked-card-play"
              aria-label="Play liked songs"
              onClick={(event) => {
                event.stopPropagation();
                if (likedTracks.length > 0) playQueue(likedTracks, 0, "Liked Songs");
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter" || event.key === " ") {
                  event.stopPropagation();
                  event.preventDefault();
                  if (likedTracks.length > 0) playQueue(likedTracks, 0, "Liked Songs");
                }
              }}
            >
              <Icon name="play-arrow" size={24} filled />
            </span>
          </button>

          {library.userPlaylists.length === 0 ? (
            <div className="playlists-empty-card">
              <h3>No playlists yet</h3>
              <p>
                Create one here, or save a track to a playlist from any track menu. Playlists are
                stored locally in this browser profile.
              </p>
              <button type="button" className="btn btn-filled" onClick={() => setCreateOpen(true)}>
                Create playlist
              </button>
            </div>
          ) : null}

          {visibleLocal.map((playlist) => {
            const tracks = getTracks(playlist.trackIds);
            const playing = playlist.trackIds.some((id) => isPlayingId(id));
            return (
              <div
                key={playlist.id}
                className="playlist-row"
                role="button"
                tabIndex={0}
                onClick={() => setOpenId(playlist.id)}
                onKeyDown={(event) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    setOpenId(playlist.id);
                  }
                }}
              >
                <Artwork
                  seed={`playlist-${playlist.id}`}
                  size="sm"
                  radius="14px"
                  icon="queue-music"
                  playing={playing}
                  style={{ width: 62, height: 62 }}
                />
                <div className="playlist-row-text">
                  <span className="playlist-row-title truncate">{playlist.name}</span>
                  <span className="playlist-row-subtitle">
                    {playlist.trackIds.length} songs
                    {playlist.description ? ` · ${playlist.description}` : ""}
                  </span>
                </div>
                <button
                  type="button"
                  className="icon-btn playlist-row-play"
                  aria-label={`Play ${playlist.name}`}
                  disabled={tracks.length === 0}
                  onClick={(event) => {
                    event.stopPropagation();
                    playPlaylist(playlist);
                  }}
                >
                  <Icon name="play-arrow" size={22} filled />
                </button>
              </div>
            );
          })}

          {visibleSynced.length > 0 ? (
            <>
              <h2 className="playlists-section-title">YouTube Music playlists</h2>
              {visibleSynced.map((playlist) => (
                <div
                  key={playlist.id}
                  className="playlist-row"
                  role="button"
                  tabIndex={0}
                  onClick={() => push("playlist", { id: playlist.id })}
                  onKeyDown={(event) => {
                    if (event.key === "Enter" || event.key === " ") {
                      event.preventDefault();
                      push("playlist", { id: playlist.id });
                    }
                  }}
                >
                  <Artwork seed={playlist.seed} size="sm" radius="12px" style={{ width: 58, height: 58 }} />
                  <div className="playlist-row-text">
                    <span className="playlist-row-title truncate">{playlist.title}</span>
                    <span className="playlist-row-subtitle truncate">{playlist.description}</span>
                  </div>
                  <Icon name="queue-music" size={22} />
                </div>
              ))}
            </>
          ) : null}

          {visibleLocal.length === 0 && visibleSynced.length === 0 ? (
            <EmptyState
              icon="search-off"
              title="No playlists match"
              body="Try a different name, or clear the search to see every playlist."
              primaryLabel="Clear search"
              onPrimary={() => setQuery("")}
            />
          ) : null}

          <p className="playlists-footnote">
            YouTube Music playlists are bundled preview data in this build; nothing is synced with
            an account.
          </p>
        </div>
      </div>

      <Dialog
        open={createOpen}
        title="New playlist"
        onClose={() => setCreateOpen(false)}
        actions={
          <>
            <DialogButton onClick={() => setCreateOpen(false)}>Cancel</DialogButton>
            <DialogButton
              variant="filled"
              disabled={draft.trim().length === 0}
              onClick={() => {
                const created = library.createPlaylist(draft);
                if (!created) return;
                setDraft("");
                setCreateOpen(false);
                setOpenId(created.id);
                toast(`Created “${created.name}”`);
              }}
            >
              Create
            </DialogButton>
          </>
        }
      >
        <label className="text-field">
          <span className="text-field-label">Name</span>
          <input
            value={draft}
            autoFocus
            placeholder="Mixtape for the drive home"
            onChange={(event) => setDraft(event.target.value)}
          />
        </label>
      </Dialog>

      <Dialog
        open={importOpen}
        title="Import YouTube playlist"
        wide
        onClose={() => setImportOpen(false)}
        actions={
          <>
            <DialogButton onClick={() => setImportOpen(false)}>Cancel</DialogButton>
            <DialogButton
              variant="filled"
              disabled={importName.trim().length === 0}
              onClick={() => {
                const created = library.createPlaylist(importName);
                if (!created) return;
                setImportName("");
                setImportUrl("");
                setImportOpen(false);
                setOpenId(created.id);
                toast("Created an empty local playlist");
              }}
            >
              Create empty
            </DialogButton>
          </>
        }
      >
        <label className="text-field">
          <span className="text-field-label">Playlist link, id or URL</span>
          <input
            value={importUrl}
            placeholder="https://music.youtube.com/playlist?list=…"
            onChange={(event) => setImportUrl(event.target.value)}
          />
        </label>
        <label className="text-field">
          <span className="text-field-label">Local name (optional)</span>
          <input value={importName} placeholder="Imported mix" onChange={(event) => setImportName(event.target.value)} />
        </label>
        <p className="playlists-import-note">
          Resolving a YouTube playlist needs the native transport. It is not connected in this
          build, so the link is kept only as a label — create an empty local playlist instead and
          fill it from track menus.
        </p>
      </Dialog>
    </div>
  );
}

function LocalPlaylistDetail({
  playlist,
  onBack,
  onDeleted,
}: {
  playlist: UserPlaylist;
  onBack: () => void;
  onDeleted: () => void;
}) {
  const library = useLibrary();
  const { playQueue, currentTrack, isPlayingId } = usePlayer();
  const { toast } = useUi();
  const [renameOpen, setRenameOpen] = useState(false);
  const [renameDraft, setRenameDraft] = useState(playlist.name);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const [editOrder, setEditOrder] = useState(false);

  const tracks = getTracks(playlist.trackIds);

  const playFrom = (index: number) => {
    if (tracks.length === 0) return;
    playQueue(tracks, index, playlist.name);
  };

  return (
    <div className="playlists-screen">
      <div className="playlists-inner">
        <ExpressiveHeader
          title={playlist.name}
          subtitle={`${playlist.trackIds.length} songs · local playlist`}
          onBack={onBack}
          actions={
            <HeaderAction
              icon={editOrder ? "check" : "more-vert"}
              label={editOrder ? "Done reordering" : "Reorder"}
              onClick={() => setEditOrder((value) => !value)}
            />
          }
        />

        <div className="playlists-scroll detail">
          <div className="local-hero">
            <Artwork
              seed={`playlist-${playlist.id}`}
              radius="18px"
              icon="queue-music"
              style={{ width: 154, height: 154, flex: "none" }}
            />
            <div className="local-hero-text">
              <h2 className="local-hero-title clamp-2">{playlist.name}</h2>
              <p className="local-hero-subtitle">
                {playlist.trackIds.length} songs
                {playlist.description ? ` · ${playlist.description}` : ""}
              </p>
              <div className="local-hero-actions">
                <button
                  type="button"
                  className="btn btn-filled"
                  disabled={tracks.length === 0}
                  onClick={() => playFrom(0)}
                >
                  <Icon name="play-arrow" size={18} filled />
                  Play
                </button>
                <button
                  type="button"
                  className="icon-btn filled-tonal"
                  aria-label="Shuffle"
                  disabled={tracks.length === 0}
                  onClick={() => playQueue([...tracks].sort(() => Math.random() - 0.5), 0, playlist.name)}
                >
                  <Icon name="shuffle" size={18} />
                </button>
                <button
                  type="button"
                  className="icon-btn filled-tonal"
                  aria-label="Rename"
                  onClick={() => {
                    setRenameDraft(playlist.name);
                    setRenameOpen(true);
                  }}
                >
                  <Icon name="text-fields" size={18} />
                </button>
                <button
                  type="button"
                  className="icon-btn danger"
                  aria-label="Delete"
                  onClick={() => setDeleteOpen(true)}
                >
                  <Icon name="delete-sweep" size={18} />
                </button>
              </div>
            </div>
          </div>

          {tracks.length === 0 ? (
            <EmptyState
              icon="queue-music"
              title="This playlist is empty"
              body="Add songs from any track menu — the queue, a search result, or a shelf."
            />
          ) : null}

          <div className="local-tracks">
            {tracks.map((track: Track, index: number) => (
              <TrackRow
                key={`${track.id}-${index}`}
                index={index + 1}
                title={track.title}
                subtitle={[track.artist, track.album].filter(Boolean).join(" · ")}
                seed={track.seed}
                active={currentTrack?.id === track.id}
                playing={isPlayingId(track.id)}
                durationLabel={formatTime(track.durationMs)}
                onClick={() => playFrom(index)}
                trailing={
                  editOrder ? (
                    <span className="local-move">
                      <button
                        type="button"
                        className="icon-btn small"
                        aria-label="Move up"
                        disabled={index === 0}
                        onClick={(event) => {
                          event.stopPropagation();
                          library.movePlaylistTrack(playlist.id, index, index - 1);
                        }}
                      >
                        <Icon name="keyboard-arrow-up" size={18} />
                      </button>
                      <button
                        type="button"
                        className="icon-btn small"
                        aria-label="Move down"
                        disabled={index === tracks.length - 1}
                        onClick={(event) => {
                          event.stopPropagation();
                          library.movePlaylistTrack(playlist.id, index, index + 1);
                        }}
                      >
                        <Icon name="keyboard-arrow-down" size={18} />
                      </button>
                    </span>
                  ) : (
                    <button
                      type="button"
                      className="icon-btn small"
                      aria-label={`Remove ${track.title}`}
                      onClick={(event) => {
                        event.stopPropagation();
                        library.removeFromPlaylist(playlist.id, index);
                        toast(`Removed “${track.title}”`);
                      }}
                    >
                      <Icon name="close" size={16} />
                    </button>
                  )
                }
              />
            ))}
          </div>
        </div>
      </div>

      <Dialog
        open={renameOpen}
        title="Rename playlist"
        onClose={() => setRenameOpen(false)}
        actions={
          <>
            <DialogButton onClick={() => setRenameOpen(false)}>Cancel</DialogButton>
            <DialogButton
              variant="filled"
              disabled={renameDraft.trim().length === 0}
              onClick={() => {
                library.renamePlaylist(playlist.id, renameDraft);
                setRenameOpen(false);
              }}
            >
              Save
            </DialogButton>
          </>
        }
      >
        <label className="text-field">
          <span className="text-field-label">Name</span>
          <input value={renameDraft} autoFocus onChange={(event) => setRenameDraft(event.target.value)} />
        </label>
      </Dialog>

      <Dialog
        open={deleteOpen}
        title="Delete playlist?"
        onClose={() => setDeleteOpen(false)}
        actions={
          <>
            <DialogButton onClick={() => setDeleteOpen(false)}>Cancel</DialogButton>
            <DialogButton
              variant="danger"
              onClick={() => {
                library.deletePlaylist(playlist.id);
                setDeleteOpen(false);
                toast(`Deleted “${playlist.name}”`);
                onDeleted();
              }}
            >
              Delete
            </DialogButton>
          </>
        }
      >
        <p>“{playlist.name}” will be removed from this device. This cannot be undone.</p>
      </Dialog>
    </div>
  );
}

function LikedSongsDetail({ tracks, onBack }: { tracks: Track[]; onBack: () => void }) {
  const { playQueue, currentTrack, isPlayingId } = usePlayer();

  return (
    <div className="playlists-screen">
      <div className="playlists-inner">
        <ExpressiveHeader
          title="Liked Songs"
          subtitle={`${tracks.length} songs`}
          onBack={onBack}
          actions={
            <>
              <HeaderAction
                icon="play-arrow"
                label="Play all"
                onClick={() => tracks.length > 0 && playQueue(tracks, 0, "Liked Songs")}
              />
              <HeaderAction
                icon="shuffle"
                label="Shuffle"
                onClick={() =>
                  tracks.length > 0 &&
                  playQueue([...tracks].sort(() => Math.random() - 0.5), 0, "Liked Songs")
                }
              />
            </>
          }
        />
        <div className="playlists-scroll detail">
          {tracks.length === 0 ? (
            <EmptyState
              icon="favorite"
              title="Nothing liked yet"
              body="Tap the heart on any track and it lands here."
            />
          ) : null}
          <div className="local-tracks">
            {tracks.map((track, index) => (
              <TrackRow
                key={`${track.id}-${index}`}
                title={track.title}
                subtitle={track.artist}
                seed={track.seed}
                active={currentTrack?.id === track.id}
                playing={isPlayingId(track.id)}
                durationLabel={formatTime(track.durationMs)}
                onClick={() => playQueue(tracks, index, "Liked Songs")}
              />
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
