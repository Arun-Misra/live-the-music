import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { isDesktopRuntime, searchYouTubeMusic, cancelYouTubeSearch, type YouTubeSearchResult } from "../lib/desktop";
import { albums, artists, playlists, tracks } from "../data/catalogue";
import { recentSearches as seedRecentSearches } from "../data/feed";

export type OverlayState = {
  expandedPlayer: boolean;
  queue: boolean;
  lyrics: boolean;
  search: boolean;
  contextTrackId: string | null;
  contextSource: string;
  trackDetails: boolean;
  signalPath: boolean;
  sleepTimer: boolean;
  lyricsOffset: boolean;
  credits: boolean;
  equalizer: boolean;
  share: boolean;
  shortcutHelp: boolean;
};

export type AppSettings = {
  navMode: "classic" | "floating";
  podcastsEnabled: boolean;
  crossfadeMs: number;
  gapless: boolean;
  normalizeVolume: boolean;
  audioQuality: "auto" | "lossless" | "high" | "normal";
  downloadQuality: "lossless" | "high" | "normal";
  scrobbleLastFm: boolean;
  showExplicit: boolean;
  reduceMotion: boolean;
  preferredOutput: "exclusive" | "shared";
  canvasEnabled: boolean;
  lyricsProvider: "local" | "online";
};

export type Toast = {
  id: number;
  message: string;
  actionLabel?: string;
  onAction?: () => void;
};

type UiContextValue = {
  overlay: OverlayState;
  openOverlay: (key: keyof OverlayState) => void;
  closeOverlay: (key: keyof OverlayState) => void;
  toggleOverlay: (key: keyof OverlayState) => void;
  closeAllOverlays: () => void;
  openTrackMenu: (trackId: string, source?: string) => void;
  downloadNotice: { stage: string; error: boolean } | null;
  showDownloadNotice: (stage: string, error?: boolean) => void;
  clearDownloadNotice: () => void;
  toasts: Toast[];
  toast: (message: string, actionLabel?: string, onAction?: () => void) => void;
  dismissToast: (id: number) => void;
  settings: AppSettings;
  updateSettings: (patch: Partial<AppSettings>) => void;
  sleepTimerEndsAt: number | null;
  sleepTimerRemainingMs: number;
  startSleepTimer: (minutes: number) => void;
  cancelSleepTimer: () => void;
  search: {
    query: string;
    setQuery: (query: string) => void;
    results: YouTubeSearchResult[] | null;
    loading: boolean;
    error: string | null;
    native: boolean;
    recent: string[];
    run: (query: string) => Promise<void>;
    clear: () => void;
    remember: (query: string) => void;
    removeRecent: (query: string) => void;
    clearRecent: () => void;
  };
};

const OVERLAY_INITIAL: OverlayState = {
  expandedPlayer: false,
  queue: false,
  lyrics: false,
  search: false,
  contextTrackId: null,
  contextSource: "",
  trackDetails: false,
  signalPath: false,
  sleepTimer: false,
  lyricsOffset: false,
  credits: false,
  equalizer: false,
  share: false,
  shortcutHelp: false,
};

const SETTINGS_KEY = "lastwave.settings.v1";
const SEARCH_KEY = "lastwave.search.v1";

const initialSettings: AppSettings = {
  navMode: "classic",
  podcastsEnabled: true,
  crossfadeMs: 0,
  gapless: true,
  normalizeVolume: false,
  audioQuality: "auto",
  downloadQuality: "high",
  scrobbleLastFm: false,
  showExplicit: true,
  reduceMotion: false,
  preferredOutput: "exclusive",
  canvasEnabled: true,
  lyricsProvider: "online",
};

function readSettings(): AppSettings {
  try {
    const raw = localStorage.getItem(SETTINGS_KEY);
    if (!raw) return initialSettings;
    return { ...initialSettings, ...(JSON.parse(raw) as Partial<AppSettings>) };
  } catch {
    return initialSettings;
  }
}

function readRecentSearches(): string[] {
  try {
    const raw = localStorage.getItem(SEARCH_KEY);
    if (!raw) return seedRecentSearches;
    const parsed = JSON.parse(raw) as string[];
    return Array.isArray(parsed) && parsed.length > 0 ? parsed : seedRecentSearches;
  } catch {
    return seedRecentSearches;
  }
}

const UiContext = createContext<UiContextValue | null>(null);

let toastId = 0;

export function UiProvider({ children }: { children: ReactNode }) {
  const [overlay, setOverlay] = useState<OverlayState>(OVERLAY_INITIAL);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [downloadNotice, setDownloadNotice] = useState<{ stage: string; error: boolean } | null>(null);
  const [settings, setSettings] = useState<AppSettings>(readSettings);
  const [sleepTimerEndsAt, setSleepTimerEndsAt] = useState<number | null>(null);
  const [sleepTimerRemainingMs, setSleepTimerRemainingMs] = useState(0);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<YouTubeSearchResult[] | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [nativeSearch, setNativeSearch] = useState(isDesktopRuntime);
  const [recent, setRecent] = useState<string[]>(readRecentSearches);
  const searchToken = useRef(0);

  useEffect(() => {
    try {
      localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
    } catch {
      /* storage unavailable */
    }
  }, [settings]);

  useEffect(() => {
    try {
      localStorage.setItem(SEARCH_KEY, JSON.stringify(recent.slice(0, 12)));
    } catch {
      /* storage unavailable */
    }
  }, [recent]);

  useEffect(() => {
    if (sleepTimerEndsAt === null) {
      setSleepTimerRemainingMs(0);
      return;
    }
    const tick = () => {
      const remaining = Math.max(0, sleepTimerEndsAt - Date.now());
      setSleepTimerRemainingMs(remaining);
      if (remaining === 0) setSleepTimerEndsAt(null);
    };
    tick();
    const timer = window.setInterval(tick, 1000);
    return () => window.clearInterval(timer);
  }, [sleepTimerEndsAt]);

  const openOverlay = useCallback((key: keyof OverlayState) => {
    setOverlay((state) => ({ ...state, [key]: true }));
  }, []);

  const closeOverlay = useCallback((key: keyof OverlayState) => {
    setOverlay((state) => ({ ...state, [key]: key === "contextTrackId" ? null : false }));
  }, []);

  const toggleOverlay = useCallback((key: keyof OverlayState) => {
    setOverlay((state) => ({ ...state, [key]: !state[key] }));
  }, []);

  const closeAllOverlays = useCallback(() => setOverlay(OVERLAY_INITIAL), []);

  const openTrackMenu = useCallback((trackId: string, source = "") => {
    setOverlay((state) => ({ ...state, contextTrackId: trackId, contextSource: source }));
  }, []);

  const dismissToast = useCallback((id: number) => {
    setToasts((list) => list.filter((entry) => entry.id !== id));
  }, []);

  const showDownloadNotice = useCallback((stage: string, error = false) => {
    setDownloadNotice({ stage, error });
  }, []);

  const clearDownloadNotice = useCallback(() => setDownloadNotice(null), []);

  const toast = useCallback(
    (message: string, actionLabel?: string, onAction?: () => void) => {
      const id = ++toastId;
      setToasts((list) => [...list.slice(-2), { id, message, actionLabel, onAction }]);
      window.setTimeout(() => {
        setToasts((list) => list.filter((entry) => entry.id !== id));
      }, 4200);
    },
    [],
  );

  const updateSettings = useCallback((patch: Partial<AppSettings>) => {
    setSettings((state) => ({ ...state, ...patch }));
  }, []);

  const startSleepTimer = useCallback((minutes: number) => {
    if (minutes <= 0) {
      setSleepTimerEndsAt(null);
      return;
    }
    setSleepTimerEndsAt(Date.now() + minutes * 60_000);
  }, []);

  const cancelSleepTimer = useCallback(() => setSleepTimerEndsAt(null), []);

  const remember = useCallback((value: string) => {
    const trimmed = value.trim();
    if (!trimmed) return;
    setRecent((list) => [trimmed, ...list.filter((entry) => entry !== trimmed)].slice(0, 12));
  }, []);

  const removeRecent = useCallback((value: string) => {
    setRecent((list) => list.filter((entry) => entry !== value));
  }, []);

  const clearRecent = useCallback(() => setRecent([]), []);

  const run = useCallback(
    async (value: string) => {
      const trimmed = value.trim();
      if (!trimmed) {
        setResults(null);
        setLoading(false);
        return;
      }
      const token = ++searchToken.current;
      setLoading(true);
      setError(null);
      remember(trimmed);
      if (isDesktopRuntime()) {
        setNativeSearch(true);
        try {
          const found = await searchYouTubeMusic(trimmed);
          if (token !== searchToken.current) return;
          setResults(found);
        } catch (cause) {
          if (token !== searchToken.current) return;
          setError(cause instanceof Error ? cause.message : String(cause));
          setResults([]);
        } finally {
          if (token === searchToken.current) setLoading(false);
        }
        return;
      }
      // Browser preview: search the bundled catalogue so the screen is fully
      // interactive without pretending it is a live service.
      setNativeSearch(false);
      const term = trimmed.toLowerCase();
      const matches: YouTubeSearchResult[] = [
        ...tracks
          .filter(
            (track) =>
              track.title.toLowerCase().includes(term) ||
              track.artist.toLowerCase().includes(term) ||
              track.album.toLowerCase().includes(term),
          )
          .map((track) => ({
            videoId: track.id,
            title: track.title,
            artist: track.artist,
            album: track.album,
            durationMs: track.durationMs,
            thumbnailUrl: null,
          })),
        ...artists
          .filter((artist) => artist.name.toLowerCase().includes(term))
          .map((artist) => ({
            videoId: artist.id,
            title: artist.name,
            artist: "Artist",
            album: null,
            durationMs: null,
            thumbnailUrl: null,
          })),
        ...albums
          .filter((album) => album.title.toLowerCase().includes(term))
          .map((album) => ({
            videoId: album.id,
            title: album.title,
            artist: album.artist,
            album: album.title,
            durationMs: null,
            thumbnailUrl: null,
          })),
        ...playlists
          .filter((playlist) => playlist.title.toLowerCase().includes(term))
          .map((playlist) => ({
            videoId: playlist.id,
            title: playlist.title,
            artist: "Playlist",
            album: null,
            durationMs: null,
            thumbnailUrl: null,
          })),
      ];
      setResults(matches);
      setLoading(false);
    },
    [remember],
  );

  const clear = useCallback(() => {
    searchToken.current += 1;
    setQuery("");
    setResults(null);
    setError(null);
    setLoading(false);
    if (isDesktopRuntime()) void cancelYouTubeSearch().catch(() => undefined);
  }, []);

  const value = useMemo<UiContextValue>(
    () => ({
      overlay,
      openOverlay,
      closeOverlay,
      toggleOverlay,
      closeAllOverlays,
      openTrackMenu,
      toasts,
      toast,
      dismissToast,
      downloadNotice,
      showDownloadNotice,
      clearDownloadNotice,
      settings,
      updateSettings,
      sleepTimerEndsAt,
      sleepTimerRemainingMs,
      startSleepTimer,
      cancelSleepTimer,
      search: {
        query,
        setQuery,
        results,
        loading,
        error,
        native: nativeSearch,
        recent,
        run,
        clear,
        remember,
        removeRecent,
        clearRecent,
      },
    }),
    [
      overlay,
      openOverlay,
      closeOverlay,
      toggleOverlay,
      closeAllOverlays,
      openTrackMenu,
      toasts,
      toast,
      dismissToast,
      downloadNotice,
      showDownloadNotice,
      clearDownloadNotice,
      settings,
      updateSettings,
      sleepTimerEndsAt,
      sleepTimerRemainingMs,
      startSleepTimer,
      cancelSleepTimer,
      query,
      results,
      loading,
      error,
      nativeSearch,
      recent,
      run,
      clear,
      remember,
      removeRecent,
      clearRecent,
    ],
  );

  return <UiContext.Provider value={value}>{children}</UiContext.Provider>;
}

export function useUi(): UiContextValue {
  const value = useContext(UiContext);
  if (!value) throw new Error("useUi must be used inside <UiProvider>");
  return value;
}

/** Media query hook used by the shell for its window size classes. */
export function useMediaQuery(query: string): boolean {
  const [matches, setMatches] = useState(() =>
    typeof window !== "undefined" && window.matchMedia ? window.matchMedia(query).matches : false,
  );
  useEffect(() => {
    if (!window.matchMedia) return;
    const mq = window.matchMedia(query);
    const onChange = (event: MediaQueryListEvent) => setMatches(event.matches);
    setMatches(mq.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, [query]);
  return matches;
}
