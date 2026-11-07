import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";

/** User-library state that the Compose app keeps in the local stores. */

type LibraryState = {
  likedIds: string[];
  downloadedIds: string[];
  followedArtistIds: string[];
  pinnedPlaylistIds: string[];
  recentIds: string[];
  hiddenSectionIds: string[];
  pinnedSectionIds: string[];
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
