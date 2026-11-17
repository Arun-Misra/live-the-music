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
import { coverPaletteForSeed, formatTime } from "../lib/artwork";
import {
  getPlayerSnapshot,
  pausePlayback,
  playYouTubeMusic,
  resumePlayback,
  seekPlayback,
  setPlaybackVolume,
  stopPlayback,
  type PlaybackSnapshot,
  type PlaybackState,
  type YouTubeSearchResult,
} from "../lib/desktop";
import { useTheme } from "../theme/ThemeProvider";
import type { Track } from "../data/types";

export type RepeatMode = "off" | "all" | "one";

export type PlayerState = {
  queue: Track[];
  index: number;
  sourceLabel: string;
  playing: boolean;
  loading: boolean;
  positionMs: number;
  durationMs: number;
  volume: number;
  muted: boolean;
  shuffle: boolean;
  repeat: RepeatMode;
  nativeSessionId: number | null;
  nativeState: PlaybackState | null;
  error: string | null;
};

const STORAGE_KEY = "lastwave.player.v1";

const PREVIEW_TRACK: Track = {
  id: "preview-bad-dream",
  title: "Bad Dream",
  artist: "Stellar",
  album: "Lucid",
  durationMs: 169_000,
  seed: "violet-11",
  qualityLabel: "LOSSLESS",
  qualityDetail: " - 16-bit / 44.1 kHz >",
};

const initialPlayer: PlayerState = {
  queue: [PREVIEW_TRACK],
  index: 0,
  sourceLabel: "Preview",
  playing: true,
  loading: false,
  positionMs: 46_000,
  durationMs: PREVIEW_TRACK.durationMs,
  volume: 82,
  muted: false,
  shuffle: false,
  repeat: "off",
  nativeSessionId: null,
  nativeState: null,
  error: null,
};

type PlayerContextValue = {
  player: PlayerState;
  currentTrack: Track | null;
  progress: number;
  positionLabel: string;
  durationLabel: string;
  playQueue: (queue: Track[], startIndex?: number, sourceLabel?: string) => void;
  playTrack: (track: Track, sourceLabel?: string) => void;
  playYouTubeResult: (result: YouTubeSearchResult, sourceLabel?: string) => Promise<void>;
  toggle: () => void;
  play: () => void;
  pause: () => void;
  next: () => void;
  previous: () => void;
  seek: (positionMs: number) => void;
  setVolume: (volume: number) => void;
  toggleMute: () => void;
  toggleShuffle: () => void;
  cycleRepeat: () => void;
  addToQueue: (track: Track) => void;
  playNext: (track: Track) => void;
  jumpTo: (index: number) => void;
  removeFromQueue: (index: number) => void;
  clearQueue: () => void;
  stop: () => void;
  isCurrent: (trackId: string) => boolean;
  isPlayingId: (trackId: string) => boolean;
};

const PlayerContext = createContext<PlayerContextValue | null>(null);

function readStoredVolume(): { volume: number; shuffle: boolean; repeat: RepeatMode } {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return { volume: initialPlayer.volume, shuffle: false, repeat: "off" };
    const parsed = JSON.parse(raw) as { volume?: number; shuffle?: boolean; repeat?: RepeatMode };
    return {
      volume: typeof parsed.volume === "number" ? parsed.volume : initialPlayer.volume,
      shuffle: Boolean(parsed.shuffle),
      repeat: parsed.repeat === "all" || parsed.repeat === "one" ? parsed.repeat : "off",
    };
  } catch {
    return { volume: initialPlayer.volume, shuffle: false, repeat: "off" };
  }
}

export function PlayerProvider({ children }: { children: ReactNode }) {
  const { setCoverPalette } = useTheme();
  const stored = useRef(readStoredVolume()).current;
  const [player, setPlayer] = useState<PlayerState>({
    ...initialPlayer,
    volume: stored.volume,
    shuffle: stored.shuffle,
    repeat: stored.repeat,
  });

  const currentTrack = player.index >= 0 ? player.queue[player.index] ?? null : null;

  // Persist the small preferences that survive restarts.
  useEffect(() => {
    try {
      localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({ volume: player.volume, shuffle: player.shuffle, repeat: player.repeat }),
      );
    } catch {
      /* storage unavailable */
    }
  }, [player.volume, player.shuffle, player.repeat]);

  // Cover-driven dynamic accent: hand the current artwork palette to the theme.
  useEffect(() => {
    if (!currentTrack) {
      setCoverPalette(null);
      return;
    }
    setCoverPalette(coverPaletteForSeed(currentTrack.seed));
  }, [currentTrack?.id, currentTrack?.seed, setCoverPalette, currentTrack]);

  // Preview transport: no native session means the catalogue is being previewed,
  // so advance the clock locally and stop at the end of the queue.
  useEffect(() => {
    if (!player.playing || player.nativeSessionId !== null) return;
    const timer = window.setInterval(() => {
      setPlayer((state) => {
        if (!state.playing || state.nativeSessionId !== null) return state;
        const duration = state.durationMs > 0 ? state.durationMs : 0;
        const nextPosition = state.positionMs + 500;
        if (duration > 0 && nextPosition >= duration) {
          if (state.repeat === "one") {
            return { ...state, positionMs: 0 };
          }
          if (state.index < state.queue.length - 1 || state.repeat === "all") {
            const nextIndex = state.index >= state.queue.length - 1 ? 0 : state.index + 1;
            const track = state.queue[nextIndex];
            return {
              ...state,
              index: nextIndex,
              positionMs: 0,
              durationMs: track?.durationMs ?? 0,
              playing: Boolean(track),
            };
          }
          return { ...state, playing: false, positionMs: duration };
        }
        return { ...state, positionMs: nextPosition };
      });
    }, 500);
    return () => window.clearInterval(timer);
  }, [player.playing, player.nativeSessionId]);

  // Native transport mirror: the Rust coordinator owns the truth once a real
  // session exists, so poll its snapshot and reflect it here.
  useEffect(() => {
    if (player.nativeSessionId === null) return;
    let cancelled = false;
    const poll = async () => {
      try {
        const snapshot = await getPlayerSnapshot();
        if (cancelled) return;
        applySnapshot(snapshot);
      } catch {
        /* transient invocation failures are ignored; the next tick retries */
      }
    };
    poll();
    const timer = window.setInterval(poll, 400);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [player.nativeSessionId]);

  const applySnapshot = useCallback((snapshot: PlaybackSnapshot) => {
    setPlayer((state) => {
      const playing = snapshot.state === "playing" || snapshot.state === "buffering";
      return {
        ...state,
        nativeState: snapshot.state,
        playing,
        loading: snapshot.state === "resolving" || snapshot.state === "buffering",
        positionMs: snapshot.positionMs,
        durationMs: snapshot.durationMs ?? state.durationMs,
        error: snapshot.error?.message ?? null,
      };
    });
  }, []);

  const startTrack = useCallback((queue: Track[], index: number, sourceLabel: string) => {
    const track = queue[index];
    setPlayer((state) => ({
      ...state,
      queue,
      index,
      sourceLabel,
      playing: Boolean(track),
      loading: false,
      positionMs: 0,
      durationMs: track?.durationMs ?? 0,
      nativeSessionId: null,
      nativeState: null,
      error: null,
    }));
    setCoverPalette(track ? coverPaletteForSeed(track.seed) : null);
  }, [setCoverPalette]);

  const playQueue = useCallback(
    (queue: Track[], startIndex = 0, sourceLabel = "Queue") => {
      if (queue.length === 0) return;
      startTrack(queue, Math.max(0, Math.min(queue.length - 1, startIndex)), sourceLabel);
    },
    [startTrack],
  );

  const playTrack = useCallback(
    (track: Track, sourceLabel = "Single track") => {
      startTrack([track], 0, sourceLabel);
    },
    [startTrack],
  );

  const playYouTubeResult = useCallback(
    async (result: YouTubeSearchResult, sourceLabel = "YouTube Music") => {
      const track: Track = {
        id: result.videoId,
        title: result.title,
        artist: result.artist,
        album: result.album ?? "",
        durationMs: result.durationMs ?? 0,
        seed: `yt-${result.videoId}`,
      };
      setPlayer((state) => ({
        ...state,
        queue: [track],
        index: 0,
        sourceLabel,
        playing: false,
        loading: true,
        positionMs: 0,
        durationMs: track.durationMs,
        nativeSessionId: null,
        error: null,
      }));
      try {
        const snapshot = await playYouTubeMusic({
          videoId: result.videoId,
          title: result.title,
          artist: result.artist,
          album: result.album,
          durationMs: result.durationMs,
        });
        setPlayer((state) => ({
          ...state,
          nativeSessionId: snapshot.sessionId,
          nativeState: snapshot.state,
          playing: snapshot.state === "playing" || snapshot.state === "buffering",
          loading: snapshot.state === "resolving" || snapshot.state === "buffering",
          positionMs: snapshot.positionMs,
          durationMs: snapshot.durationMs ?? track.durationMs,
          error: snapshot.error?.message ?? null,
        }));
      } catch (error) {
        setPlayer((state) => ({
          ...state,
          loading: false,
          playing: false,
          error: error instanceof Error ? error.message : String(error),
        }));
      }
    },
    [],
  );

  const pause = useCallback(() => {
    setPlayer((state) => ({ ...state, playing: false }));
    if (player.nativeSessionId !== null) {
      void pausePlayback(player.nativeSessionId).catch(() => undefined);
    }
  }, [player.nativeSessionId]);

  const play = useCallback(() => {
    if (!currentTrack) {
      if (player.queue.length > 0) {
        setPlayer((state) => ({ ...state, index: 0, playing: true, positionMs: 0 }));
      }
      return;
    }
    setPlayer((state) => ({ ...state, playing: true }));
    if (player.nativeSessionId !== null) {
      void resumePlayback(player.nativeSessionId).catch(() => undefined);
    }
  }, [currentTrack, player.nativeSessionId, player.queue.length]);

  const toggle = useCallback(() => {
    if (player.playing) pause();
    else play();
  }, [player.playing, pause, play]);

  const advance = useCallback(
    (direction: 1 | -1) => {
      setPlayer((state) => {
        if (state.queue.length === 0) return state;
        let nextIndex;
        if (state.shuffle && state.queue.length > 1) {
          nextIndex = state.index;
          while (nextIndex === state.index) {
            nextIndex = Math.floor(Math.random() * state.queue.length);
          }
        } else {
          nextIndex = state.index + direction;
          if (nextIndex >= state.queue.length) {
            nextIndex = state.repeat === "all" ? 0 : state.queue.length - 1;
          }
          if (nextIndex < 0) nextIndex = 0;
        }
        const track = state.queue[nextIndex];
        return {
          ...state,
          index: nextIndex,
          positionMs: 0,
          durationMs: track?.durationMs ?? 0,
          playing: Boolean(track) && (state.playing || direction > 0),
        };
      });
    },
    [],
  );

  const next = useCallback(() => advance(1), [advance]);
  const previous = useCallback(() => {
    if (player.positionMs > 3000) {
      setPlayer((state) => ({ ...state, positionMs: 0 }));
      if (player.nativeSessionId !== null) void seekPlayback(player.nativeSessionId, 0).catch(() => undefined);
      return;
    }
    advance(-1);
  }, [advance, player.positionMs, player.nativeSessionId]);

  const seek = useCallback(
    (positionMs: number) => {
      const clamped = Math.max(0, Math.min(player.durationMs || positionMs, positionMs));
      setPlayer((state) => ({ ...state, positionMs: clamped }));
      if (player.nativeSessionId !== null) {
        void seekPlayback(player.nativeSessionId, clamped).catch(() => undefined);
      }
    },
    [player.durationMs, player.nativeSessionId],
  );

  const setVolume = useCallback((volume: number) => {
    const clamped = Math.max(0, Math.min(100, Math.round(volume)));
    setPlayer((state) => ({ ...state, volume: clamped, muted: clamped === 0 }));
    void setPlaybackVolume(clamped).catch(() => undefined);
  }, []);

  const toggleMute = useCallback(() => {
    setPlayer((state) => {
      const muted = !state.muted;
      void setPlaybackVolume(muted ? 0 : state.volume).catch(() => undefined);
      return { ...state, muted };
    });
  }, []);

  const toggleShuffle = useCallback(() => {
    setPlayer((state) => ({ ...state, shuffle: !state.shuffle }));
  }, []);

  const cycleRepeat = useCallback(() => {
    setPlayer((state) => ({
      ...state,
      repeat: state.repeat === "off" ? "all" : state.repeat === "all" ? "one" : "off",
    }));
  }, []);

  const addToQueue = useCallback((track: Track) => {
    setPlayer((state) => ({
      ...state,
      queue: [...state.queue, track],
      index: state.index < 0 ? 0 : state.index,
      durationMs: state.index < 0 ? track.durationMs : state.durationMs,
    }));
  }, []);

  const playNext = useCallback((track: Track) => {
    setPlayer((state) => {
      const queue = [...state.queue];
      const insertAt = Math.max(0, state.index + 1);
      queue.splice(insertAt, 0, track);
      return { ...state, queue };
    });
  }, []);

  const jumpTo = useCallback((index: number) => {
    setPlayer((state) => {
      const track = state.queue[index];
      if (!track) return state;
      return {
        ...state,
        index,
        positionMs: 0,
        durationMs: track.durationMs,
        playing: true,
      };
    });
  }, []);

  const removeFromQueue = useCallback((index: number) => {
    setPlayer((state) => {
      if (index < 0 || index >= state.queue.length) return state;
      const queue = state.queue.filter((_, position) => position !== index);
      let nextIndex = state.index;
      if (index < state.index) nextIndex -= 1;
      if (index === state.index) nextIndex = Math.min(nextIndex, queue.length - 1);
      const track = nextIndex >= 0 ? queue[nextIndex] : undefined;
      return {
        ...state,
        queue,
        index: queue.length === 0 ? -1 : nextIndex,
        positionMs: index === state.index ? 0 : state.positionMs,
        durationMs: track?.durationMs ?? 0,
        playing: index === state.index ? Boolean(track) && state.playing : state.playing,
      };
    });
  }, []);

  const clearQueue = useCallback(() => {
    setPlayer((state) => {
      if (state.nativeSessionId !== null) {
        void stopPlayback(state.nativeSessionId).catch(() => undefined);
      }
      return {
        ...state,
        queue: [],
        index: -1,
        playing: false,
        positionMs: 0,
        durationMs: 0,
        nativeSessionId: null,
        nativeState: null,
        sourceLabel: "",
      };
    });
  }, []);

  const stop = useCallback(() => {
    setPlayer((state) => {
      if (state.nativeSessionId !== null) {
        void stopPlayback(state.nativeSessionId).catch(() => undefined);
      }
      return { ...state, playing: false, positionMs: 0, nativeSessionId: null, nativeState: null };
    });
  }, []);

  const value = useMemo<PlayerContextValue>(() => {
    const progress =
      player.durationMs > 0 ? Math.min(1, Math.max(0, player.positionMs / player.durationMs)) : 0;
    return {
      player,
      currentTrack,
      progress,
      positionLabel: formatTime(player.positionMs),
      durationLabel: formatTime(player.durationMs || currentTrack?.durationMs || 0),
      playQueue,
      playTrack,
      playYouTubeResult,
      toggle,
      play,
      pause,
      next,
      previous,
      seek,
      setVolume,
      toggleMute,
      toggleShuffle,
      cycleRepeat,
      addToQueue,
      playNext,
      jumpTo,
      removeFromQueue,
      clearQueue,
      stop,
      isCurrent: (trackId) => currentTrack?.id === trackId,
      isPlayingId: (trackId) => currentTrack?.id === trackId && player.playing,
    };
  }, [
    player,
    currentTrack,
    playQueue,
    playTrack,
    playYouTubeResult,
    toggle,
    play,
    pause,
    next,
    previous,
    seek,
    setVolume,
    toggleMute,
    toggleShuffle,
    cycleRepeat,
    addToQueue,
    playNext,
    jumpTo,
    removeFromQueue,
    clearQueue,
    stop,
  ]);

  return <PlayerContext.Provider value={value}>{children}</PlayerContext.Provider>;
}

export function usePlayer(): PlayerContextValue {
  const value = useContext(PlayerContext);
  if (!value) throw new Error("usePlayer must be used inside <PlayerProvider>");
  return value;
}
