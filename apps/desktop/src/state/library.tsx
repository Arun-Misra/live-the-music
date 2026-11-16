import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";

/** User-library state that the Compose app keeps in the local stores. */

/** Editable playlist owned by the listener — `LibraryPlaylist` in Compose. */
export type UserPlaylist = {
  id: string;
  name: string;
  description: string;
  trackIds: string[];
  updatedAt: number;
};

type LibraryState = {
  likedIds: string[];
  downloadedIds: string[];
  followedArtistIds: string[];
  pinnedPlaylistIds: string[];
  recentIds: string[];
  hiddenSectionIds: string[];
  pinnedSectionIds: string[];
  userPlaylists: UserPlaylist[];
  homeSectionsOrder: string[];
};

const STORAGE_KEY = "lastwave.library.v1";

const initialLibrary: LibraryState = {
  likedIds: ["t1", "t4", "t10", "t16", "t22", "t7", "t28", "t34", "t25"],
  downloadedIds: ["t1", "t4", "t10", "t25", "t28"],
  followedArtistIds: ["a1", "a4", "a8", "a9"],
  pinnedPlaylistIds: ["p1", "p2", "p8"],
  recentIds: ["t19", "t10", "t28", "t35", "t7", "t16"],
  hiddenSectionIds: [],
  pinnedSectionIds: ["quick_picks", "discover"],
  homeSectionsOrder: [],
  userPlaylists: [
    {
      id: "up-late-night-coding",
      name: "Late night coding",
      description: "Deep focus, no vocals",
      trackIds: ["t7", "t16", "t28", "t34"],
      updatedAt: Date.now() - 86_400_000,
    },
    {
      id: "up-sunday-slow-burn",
      name: "Sunday slow burn",
      description: "Coffee, windows open",
      trackIds: ["t1", "t4", "t10", "t22", "t25"],
      updatedAt: Date.now() - 4 * 86_400_000,
    },
  ],
};

function readStored(): LibraryState {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return initialLibrary;
    const parsed = JSON.parse(raw) as Partial<LibraryState>;
    return { ...initialLibrary, ...parsed };
  } catch {
    return initialLibrary;
  }
}

type LibraryContextValue = {
  library: LibraryState;
  isLiked: (id: string) => boolean;
  toggleLike: (id: string) => void;
  isDownloaded: (id: string) => boolean;
  toggleDownload: (id: string) => void;
  isFollowing: (artistId: string) => boolean;
  toggleFollow: (artistId: string) => void;
  isPinnedPlaylist: (id: string) => boolean;
  togglePinnedPlaylist: (id: string) => void;
  recordPlay: (id: string) => void;
  isSectionHidden: (id: string) => boolean;
  toggleSectionHidden: (id: string) => void;
  isSectionPinned: (id: string) => boolean;
  toggleSectionPinned: (id: string) => void;
  /** Persisted Home shelf order (falls back to catalogue order when empty). */
  homeSectionsOrder: string[];
  saveHomeSections: (ids: string[]) => void;
  /** Editable playlists, newest first. */
  userPlaylists: UserPlaylist[];
  playlistById: (id: string) => UserPlaylist | undefined;
  createPlaylist: (name: string, trackIds?: string[]) => UserPlaylist | null;
  renamePlaylist: (id: string, name: string) => void;
  deletePlaylist: (id: string) => void;
  addToPlaylist: (id: string, trackId: string) => void;
  removeFromPlaylist: (id: string, index: number) => void;
  movePlaylistTrack: (id: string, from: number, to: number) => void;
  likedCount: number;
};

const LibraryContext = createContext<LibraryContextValue | null>(null);

function toggleIn(list: string[], value: string): string[] {
  return list.includes(value) ? list.filter((entry) => entry !== value) : [...list, value];
}

export function LibraryProvider({ children }: { children: ReactNode }) {
  const [library, setLibrary] = useState<LibraryState>(readStored);

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(library));
    } catch {
      /* storage unavailable */
    }
  }, [library]);

  const value = useMemo<LibraryContextValue>(() => {
    const isLiked = (id: string) => library.likedIds.includes(id);
    const isDownloaded = (id: string) => library.downloadedIds.includes(id);
    const isFollowing = (id: string) => library.followedArtistIds.includes(id);
    const isPinnedPlaylist = (id: string) => library.pinnedPlaylistIds.includes(id);
    return {
      library,
      isLiked,
      toggleLike: (id) =>
        setLibrary((state) => ({ ...state, likedIds: toggleIn(state.likedIds, id) })),
      isDownloaded,
      toggleDownload: (id) =>
        setLibrary((state) => ({
          ...state,
          downloadedIds: toggleIn(state.downloadedIds, id),
        })),
      isFollowing,
      toggleFollow: (id) =>
        setLibrary((state) => ({
          ...state,
          followedArtistIds: toggleIn(state.followedArtistIds, id),
        })),
      isPinnedPlaylist,
      togglePinnedPlaylist: (id) =>
        setLibrary((state) => ({
          ...state,
          pinnedPlaylistIds: toggleIn(state.pinnedPlaylistIds, id),
        })),
      recordPlay: (id) =>
        setLibrary((state) => ({
          ...state,
          recentIds: [id, ...state.recentIds.filter((entry) => entry !== id)].slice(0, 24),
        })),
      isSectionHidden: (id) => library.hiddenSectionIds.includes(id),
      toggleSectionHidden: (id) =>
        setLibrary((state) => ({
          ...state,
          hiddenSectionIds: toggleIn(state.hiddenSectionIds, id),
        })),
      isSectionPinned: (id) => library.pinnedSectionIds.includes(id),
      toggleSectionPinned: (id) =>
        setLibrary((state) => ({
          ...state,
          pinnedSectionIds: toggleIn(state.pinnedSectionIds, id),
        })),
      homeSectionsOrder: library.homeSectionsOrder,
      saveHomeSections: (ids) =>
        setLibrary((state) => ({ ...state, homeSectionsOrder: ids })),
      userPlaylists: library.userPlaylists,
      playlistById: (id) => library.userPlaylists.find((playlist) => playlist.id === id),
      createPlaylist: (name, trackIds = []) => {
        const trimmed = name.trim();
        if (!trimmed) return null;
        const playlist: UserPlaylist = {
          id: `up-${Date.now().toString(36)}`,
          name: trimmed,
          description: "",
          trackIds,
          updatedAt: Date.now(),
        };
        setLibrary((state) => ({ ...state, userPlaylists: [playlist, ...state.userPlaylists] }));
        return playlist;
      },
      renamePlaylist: (id, name) => {
        const trimmed = name.trim();
        if (!trimmed) return;
        setLibrary((state) => ({
          ...state,
          userPlaylists: state.userPlaylists.map((playlist) =>
            playlist.id === id ? { ...playlist, name: trimmed, updatedAt: Date.now() } : playlist,
          ),
        }));
      },
      deletePlaylist: (id) =>
        setLibrary((state) => ({
          ...state,
          userPlaylists: state.userPlaylists.filter((playlist) => playlist.id !== id),
        })),
      addToPlaylist: (id, trackId) =>
        setLibrary((state) => ({
          ...state,
          userPlaylists: state.userPlaylists.map((playlist) =>
            playlist.id === id && !playlist.trackIds.includes(trackId)
              ? { ...playlist, trackIds: [...playlist.trackIds, trackId], updatedAt: Date.now() }
              : playlist,
          ),
        })),
      removeFromPlaylist: (id, index) =>
        setLibrary((state) => ({
          ...state,
          userPlaylists: state.userPlaylists.map((playlist) =>
            playlist.id === id
              ? {
                  ...playlist,
                  trackIds: playlist.trackIds.filter((_, position) => position !== index),
                  updatedAt: Date.now(),
                }
              : playlist,
          ),
        })),
      movePlaylistTrack: (id, from, to) =>
        setLibrary((state) => ({
          ...state,
          userPlaylists: state.userPlaylists.map((playlist) => {
            if (playlist.id !== id) return playlist;
            const trackIds = [...playlist.trackIds];
            const [moved] = trackIds.splice(from, 1);
            if (moved === undefined) return playlist;
            trackIds.splice(to, 0, moved);
            return { ...playlist, trackIds, updatedAt: Date.now() };
          }),
        })),
      likedCount: library.likedIds.length,
    };
  }, [library]);

  return <LibraryContext.Provider value={value}>{children}</LibraryContext.Provider>;
}

export function useLibrary(): LibraryContextValue {
  const value = useContext(LibraryContext);
  if (!value) throw new Error("useLibrary must be used inside <LibraryProvider>");
  return value;
}

/** Convenience for the common `toggleLike` + toast pattern used in cards. */
export function useLikeAction() {
  const { isLiked, toggleLike } = useLibrary();
  return useCallback(
    (id: string) => {
      toggleLike(id);
      return !isLiked(id);
    },
    [isLiked, toggleLike],
  );
}
