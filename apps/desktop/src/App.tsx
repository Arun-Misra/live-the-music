import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { demoTracks, type Track } from "./lib/demo";
import { checkLosslessAddon, playLosslessAddon, getAudioEngineStatus, getAudioDetails, getDesktopStatus, getPlayerSnapshot, isDesktopRuntime, playLocalFile, probeLocalFile, pickLocalFile, scanLocalLibrary, searchYouTubeMusic, searchYouTubeMusicForPlayback, searchLosslessAddon, cancelYouTubeSearch, pausePlayback, resumePlayback, seekPlayback, setPlaybackVolume, stopPlayback, playYouTubeMusic, type AddonQuality, type AddonTrack, type AudioDetails, type AudioEngineStatus, type DesktopStatus, type LocalLibraryScan, type PlaybackSnapshot, type YouTubeSearchResult } from "./lib/desktop";

type IconName = "home" | "search" | "library" | "heart" | "radio" | "plus" | "more" | "play" | "pause" | "stop" | "next" | "previous" | "shuffle" | "repeat" | "volume" | "volumeMute" | "devices" | "clock" | "arrow" | "chevron" | "settings" | "spark" | "headphones" | "queue";

function Icon({ name, size = 18 }: { name: IconName; size?: number }) {
  const paths: Record<IconName, ReactNode> = {
    home: <><path d="m3 10 9-7 9 7"/><path d="M5 9v11h14V9M9 20v-6h6v6"/></>,
    search: <><circle cx="10.8" cy="10.8" r="6.8"/><path d="m16 16 4.5 4.5"/></>,
    library: <><path d="M4 4v16M8 4v16M12 5l4-1 4 15-4 1z"/></>,
    heart: <path d="M20.8 8.8c0 5.1-8.8 10.3-8.8 10.3S3.2 13.9 3.2 8.8a4.5 4.5 0 0 1 8.8-1.3 4.5 4.5 0 0 1 8.8 1.3Z"/>,
    radio: <><circle cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="3"/></>,
    plus: <><path d="M12 5v14M5 12h14"/></>,
    more: <><circle cx="5" cy="12" r="1" fill="currentColor"/><circle cx="12" cy="12" r="1" fill="currentColor"/><circle cx="19" cy="12" r="1" fill="currentColor"/></>,
    play: <path d="m8 5 11 7-11 7z" fill="currentColor" stroke="none"/>,
    pause: <><path d="M8 5h3v14H8z" fill="currentColor" stroke="none"/><path d="M15 5h3v14h-3z" fill="currentColor" stroke="none"/></>,
    stop: <rect x="6" y="6" width="12" height="12" rx="1.5" fill="currentColor" stroke="none"/>,
    next: <><path d="m5 5 10 7-10 7z" fill="currentColor" stroke="none"/><path d="M19 5v14"/></>,
    previous: <><path d="m19 5-10 7 10 7z" fill="currentColor" stroke="none"/><path d="M5 5v14"/></>,
    shuffle: <><path d="m3 7 2 0c5 0 9 10 14 10h2"/><path d="m17 14 4 3-4 3"/><path d="M3 17h2c4 0 6-10 14-10h2"/><path d="m17 4 4 3-4 3"/></>,
    repeat: <><path d="m17 2 4 4-4 4"/><path d="M3 11V9a3 3 0 0 1 3-3h15"/><path d="m7 22-4-4 4-4"/><path d="M21 13v2a3 3 0 0 1-3 3H3"/></>,
    volume: <><path d="M4 10v4h4l5 4V6l-5 4z"/><path d="M17 9a5 5 0 0 1 0 6"/></>,
    volumeMute: <><path d="M4 10v4h4l5 4V6l-5 4z"/><path d="m17 9 5 6m0-6-5 6"/></>,
    devices: <><rect x="3" y="4" width="18" height="13" rx="2"/><path d="M8 21h8M12 17v4"/></>,
    clock: <><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/></>,
    arrow: <><path d="M5 12h14"/><path d="m13 6 6 6-6 6"/></>,
    chevron: <path d="m9 18 6-6-6-6"/>,
    settings: <><circle cx="12" cy="12" r="3"/><path d="m19 13 2 1-2 4-2-1-2 1v2h-5v-2l-2-1-2 1-2-4 2-1v-2l-2-1 2-4 2 1 2-1V4h5v2l2 1 2-1 2 4-2 1z" transform="translate(1 0) scale(.92)"/></>,
    spark: <><path d="m12 3 1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z"/><path d="m19 15 .9 2.1L22 18l-2.1.9L19 21l-.9-2.1L16 18l2.1-.9z"/></>,
    headphones: <><path d="M4 13v-2a8 8 0 0 1 16 0v2"/><rect x="3" y="12" width="4" height="7" rx="2"/><rect x="17" y="12" width="4" height="7" rx="2"/></>,
    queue: <><path d="M4 6h16M4 12h16M4 18h10"/><path d="m17 16 3 2-3 2"/></>,
  };
  return <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.7} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{paths[name]}</svg>;
}

function formatPlaybackTime(positionMs: number): string {
  const totalSeconds = Math.floor(Math.max(0, positionMs) / 1000);
  return `${Math.floor(totalSeconds / 60)}:${String(totalSeconds % 60).padStart(2, "0")}`;
}

function formatMediaDuration(durationMs: number | null): string {
  if (durationMs == null) return "--:--";
  return formatPlaybackTime(durationMs);
}

function localTrackFormat(track: { codec: string; sampleRateHz: number | null; bitsPerSample: number | null }): string {
  const parts = [track.codec.replace(/^CODEC_ID_/, "").replaceAll("_", " ")];
  if (track.sampleRateHz != null) parts.push(`${Math.round(track.sampleRateHz / 100) / 10} kHz`);
  if (track.bitsPerSample != null) parts.push(`${track.bitsPerSample}-bit`);
  return parts.join(" · ");
}

function Artwork({ track }: { track: Track }) {
  return <div className={"artwork artwork--" + track.color} aria-label={"Illustrative sample artwork for " + track.album}>
    <span className="artwork__orb" /><span className="artwork__letter">{track.initials}</span><span className="artwork__grain" />
  </div>;
}

export default function App() {
  const desktop = isDesktopRuntime();
  const [status, setStatus] = useState<DesktopStatus | null>(null);
  const [engineStatus, setEngineStatus] = useState<AudioEngineStatus | null>(null);
  const [playerSnapshot, setPlayerSnapshot] = useState<PlaybackSnapshot | null>(null);
  const [localFilePath, setLocalFilePath] = useState("");
  const [localLibraryPath, setLocalLibraryPath] = useState("C:\\Music");
  const [localLibraryScan, setLocalLibraryScan] = useState<LocalLibraryScan | null>(null);
  const [youtubeResults, setYoutubeResults] = useState<YouTubeSearchResult[]>([]);
  const [addonBaseUrl, setAddonBaseUrl] = useState(() => {
    try { return window.localStorage.getItem("livethemusic.addonBaseUrl") ?? ""; } catch { return ""; }
  });
  const [addonSigningKey, setAddonSigningKey] = useState(() => {
    try { return window.localStorage.getItem("livethemusic.addonSigningKey") ?? ""; } catch { return ""; }
  });
  const [addonQuality, setAddonQuality] = useState<AddonQuality>(() => {
    try {
      const saved = window.localStorage.getItem("livethemusic.addonQuality");
      const supported: AddonQuality[] = ["dolby-atmos", "24-192", "24-96", "24-48", "24-44.1", "16-44.1", "mp3-320", "data-saver", "youtube-only"];
      return supported.includes(saved as AddonQuality) ? saved as AddonQuality : "24-192";
    } catch { return "24-192"; }
  });
  const [addonAtmos, setAddonAtmos] = useState(() => {
    try { return window.localStorage.getItem("livethemusic.addonAtmos") === "true"; } catch { return false; }
  });
  const [addonResults, setAddonResults] = useState<AddonTrack[]>([]);
  const [addonSearchBusy, setAddonSearchBusy] = useState(false);
  const [addonSearchError, setAddonSearchError] = useState("");
  const [addonHealth, setAddonHealth] = useState("");
  const [addonHealthBusy, setAddonHealthBusy] = useState(false);
  const [youtubeSearchBusy, setYoutubeSearchBusy] = useState(false);
  const [youtubeSearchError, setYoutubeSearchError] = useState("");
  const [libraryScanBusy, setLibraryScanBusy] = useState(false);
  const [libraryScanError, setLibraryScanError] = useState("");
  const [nativeActionBusy, setNativeActionBusy] = useState(false);
  const [statusError, setStatusError] = useState("");
  const [activeNav, setActiveNav] = useState("Home");
  const [query, setQuery] = useState("");
  const searchInputRef = useRef<HTMLInputElement>(null);
  const [current, setCurrent] = useState<Track>(demoTracks[0]);
  const [playing, setPlaying] = useState(false);
  const [shuffleEnabled, setShuffleEnabled] = useState(false);
  const [repeatMode, setRepeatMode] = useState<"off" | "all" | "one">("off");
  const [liked, setLiked] = useState<string[]>(["3"]);
  const [progress, setProgress] = useState(29);
  const [volume, setVolume] = useState(100);
  const volumeBeforeMute = useRef(100);
  const [scrubPositionMs, setScrubPositionMs] = useState<number | null>(null);
  const scrubPositionRef = useRef<number | null>(null);
  const lastAutoAdvanceSession = useRef<number>(0);
  const [toast, setToast] = useState("");
  const [queue, setQueue] = useState<Track[]>([]);
  const [queueOpen, setQueueOpen] = useState(false);
  const [audioDetailsOpen, setAudioDetailsOpen] = useState(false);
  const [audioDetails, setAudioDetails] = useState<AudioDetails | null>(null);
  const [audioDetailsBusy, setAudioDetailsBusy] = useState(false);
  const [audioDetailsError, setAudioDetailsError] = useState("");

  useEffect(() => {
    getDesktopStatus().then(setStatus).catch((error: unknown) => setStatusError(String(error)));
    getAudioEngineStatus().then(setEngineStatus).catch((error: unknown) => setStatusError(String(error)));
    getPlayerSnapshot().then(setPlayerSnapshot).catch((error: unknown) => setStatusError(String(error)));
    if (desktop) setPlaybackVolume(100).catch((error: unknown) => setStatusError(String(error)));
  }, []);
  useEffect(() => {
    if (!desktop) return;
    const refreshSnapshot = () => {
      getPlayerSnapshot().then(setPlayerSnapshot).catch((error: unknown) => setStatusError(String(error)));
    };
    const timer = window.setInterval(refreshSnapshot, 400);
    return () => window.clearInterval(timer);
  }, [desktop]);
  useEffect(() => {
    if (!playing || desktop) return;
    const timer = window.setInterval(() => setProgress((value) => value >= 100 ? 0 : value + 0.12), 1000);
    return () => window.clearInterval(timer);
  }, [playing, desktop]);
  useEffect(() => {
    function handleGlobalKeyDown(event: KeyboardEvent) {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        searchInputRef.current?.focus();
        searchInputRef.current?.select();
        return;
      }
      if (event.key === "Escape") {
        setQueueOpen(false);
        setQuery("");
        if (document.activeElement === searchInputRef.current) searchInputRef.current?.blur();
      }
    }
    window.addEventListener("keydown", handleGlobalKeyDown);
    return () => window.removeEventListener("keydown", handleGlobalKeyDown);
  }, []);

  useEffect(() => {
    if (!toast) return;
    const timer = window.setTimeout(() => setToast(""), 2800);
    return () => window.clearTimeout(timer);
  }, [toast]);

  useEffect(() => {
    const term = query.trim();
    if (!desktop || activeNav !== "Search" || term.length < 2) {
      setYoutubeResults([]);
      setYoutubeSearchBusy(false);
      setYoutubeSearchError("");
      void cancelYouTubeSearch();
      return;
    }
    let stale = false;
    const timer = window.setTimeout(() => {
      setYoutubeSearchBusy(true);
      setYoutubeSearchError("");
      searchYouTubeMusic(term)
        .then((results) => { if (!stale) setYoutubeResults(results); })
        .catch((error: unknown) => { if (!stale) { setYoutubeResults([]); setYoutubeSearchError(String(error)); } })
        .finally(() => { if (!stale) setYoutubeSearchBusy(false); });
    }, 350);
    return () => {
      stale = true;
      window.clearTimeout(timer);
      void cancelYouTubeSearch();
    };
  }, [activeNav, desktop, query]);


  useEffect(() => {
    try {
      window.localStorage.setItem("livethemusic.addonBaseUrl", addonBaseUrl.trim());
      window.localStorage.setItem("livethemusic.addonSigningKey", addonSigningKey.trim());
      window.localStorage.setItem("livethemusic.addonQuality", addonQuality);
      window.localStorage.setItem("livethemusic.addonAtmos", String(addonAtmos));
    } catch {
      // Match the legacy desktop settings store: persist the endpoint and optional signing key locally.
    }
  }, [addonBaseUrl, addonSigningKey, addonQuality, addonAtmos]);

  useEffect(() => {
    const term = query.trim();
    if (!desktop || activeNav !== "Search" || term.length < 2 || !addonBaseUrl.trim() || addonQuality === "youtube-only") {
      setAddonResults([]);
      setAddonSearchBusy(false);
      setAddonSearchError("");
      return;
    }
    let stale = false;
    const timer = window.setTimeout(() => {
      setAddonSearchBusy(true);
      setAddonSearchError("");
      searchLosslessAddon(addonBaseUrl.trim(), addonSigningKey.trim() || null, term, addonQuality, addonAtmos || addonQuality === "dolby-atmos")
        .then((results) => { if (!stale) setAddonResults(results); })
        .catch((error: unknown) => { if (!stale) { setAddonResults([]); setAddonSearchError(String(error)); } })
        .finally(() => { if (!stale) setAddonSearchBusy(false); });
    }, 350);
    return () => {
      stale = true;
      window.clearTimeout(timer);
    };
  }, [activeNav, addonAtmos, addonBaseUrl, addonQuality, addonSigningKey, desktop, query]);

  const libraryTracks = useMemo<Track[]>(() => (localLibraryScan?.tracks ?? []).map((track, index) => ({
    id: track.path,
    title: track.title,
    artist: track.artist,
    album: localTrackFormat(track),
    duration: formatMediaDuration(track.durationMs),
    color: (["violet", "amber", "blue", "rose", "peach", "slate"] as const)[index % 6],
    initials: track.title.trim().charAt(0).toUpperCase() || "♪",
  })), [localLibraryScan]);

  const youtubeTracks = useMemo<Track[]>(() => youtubeResults.map((result, index) => ({
    id: `youtube:${result.videoId}`,
    title: result.title,
    artist: result.artist,
    album: result.album ?? "YouTube Music",
    duration: formatMediaDuration(result.durationMs),
    color: (["violet", "amber", "blue", "rose", "peach", "slate"] as const)[index % 6],
    initials: result.title.trim().charAt(0).toUpperCase() || "♪",
  })), [youtubeResults]);

  const addonTracks = useMemo<Track[]>(() => addonResults.map((result, index) => ({
    id: `addon:${result.id}`,
    title: result.title,
    artist: result.artist || "Unknown artist",
    album: [result.album, result.audioQuality || result.format].filter(Boolean).join(" · ") || "Lossless add-on",
    duration: formatMediaDuration(result.duration == null ? null : result.duration * 1000),
    color: (["violet", "amber", "blue", "rose", "peach", "slate"] as const)[index % 6],
    initials: result.title.trim().charAt(0).toUpperCase() || "♪",
  })), [addonResults]);

  const tracks = useMemo(() => {
    const base = activeNav === "Your library"
      ? libraryTracks
      : activeNav === "Liked songs"
        ? [...demoTracks.filter((track) => liked.includes(track.id)), ...libraryTracks.filter((track) => liked.includes(track.id))]
        : activeNav === "Search" && query.trim().length >= 2 && desktop
          ? [...addonTracks, ...youtubeTracks, ...libraryTracks]
          : activeNav === "Search" && localLibraryScan
            ? [...libraryTracks, ...demoTracks]
            : demoTracks;
    const term = query.trim().toLowerCase();
    return term ? base.filter((track) => (track.title + " " + track.artist + " " + track.album).toLowerCase().includes(term)) : base;
  }, [activeNav, addonTracks, desktop, liked, libraryTracks, localLibraryScan, query, youtubeTracks]);

  useEffect(() => {
    const activeTrackId = playerSnapshot?.track?.id;
    if (!activeTrackId) return;
    const libraryTrack = libraryTracks.find((track) => track.id === activeTrackId);
    if (libraryTrack) setCurrent(libraryTrack);
  }, [playerSnapshot?.track?.id, libraryTracks]);

  async function scanLibrary() {
    const rootPath = localLibraryPath.trim();
    if (!rootPath) {
      setLibraryScanError("Enter a folder path to scan.");
      return;
    }
    setLibraryScanBusy(true);
    setLibraryScanError("");
    try {
      const result = await scanLocalLibrary(rootPath);
      setLocalLibraryScan(result);
      setActiveNav("Your library");
      setQuery("");
      setToast(`Found ${result.tracks.length} playable local file${result.tracks.length === 1 ? "" : "s"}.`);
    } catch (error) {
      setLibraryScanError(String(error));
    } finally {
      setLibraryScanBusy(false);
    }
  }

  function addToQueue(track: Track) {
    const localTrack = localLibraryScan?.tracks.find((item) => item.path === track.id);
    if (desktop && !localTrack) {
      setToast(track.id.startsWith("youtube:")
        ? "YouTube streaming playback is not connected yet, so this result cannot be queued for playback."
        : "Only real local-library files can be added to the desktop playback queue right now.");
      return;
    }
    setQueue((items) => [...items, track]);
    setToast(localTrack ? `Queued “${track.title}”.` : "Added to the preview queue.");
  }

  async function waitForPreviousSessionToStop() {
    const currentSnapshot = playerSnapshot ?? await getPlayerSnapshot();
    if (currentSnapshot.sessionId === 0 || !["playing", "paused", "buffering", "seeking", "recovering_device", "stopping"].includes(currentSnapshot.state)) {
      return;
    }
    if (currentSnapshot.state !== "stopping") {
      await stopPlayback(currentSnapshot.sessionId);
    }
    for (let attempt = 0; attempt < 50; attempt += 1) {
      await new Promise((resolve) => window.setTimeout(resolve, 100));
      const snapshot = await getPlayerSnapshot();
      setPlayerSnapshot(snapshot);
      if (snapshot.sessionId === 0 || ["ended", "failed", "idle"].includes(snapshot.state)) return;
    }
    throw new Error("The previous track is still stopping. Try again in a moment.");
  }

  async function playLocalLibraryTrack(track: Track) {
    const localTrack = localLibraryScan?.tracks.find((item) => item.path === track.id);
    if (!localTrack) {
      setToast("This track is not a playable local file.");
      return;
    }
    if (!desktop) {
      setToast("Open the desktop app to play files from your local library.");
      return;
    }
    setNativeActionBusy(true);
    try {
      await waitForPreviousSessionToStop();
      const snapshot = await playLocalFile({
        path: localTrack.path,
        title: localTrack.title,
        artist: localTrack.artist,
        album: localTrack.album,
        durationMs: localTrack.durationMs,
        outputMode: "prefer_exclusive",
      });
      setPlayerSnapshot(snapshot);
      setCurrent(track);
      setProgress(0);
      setScrubPositionMs(null);
      scrubPositionRef.current = null;
      setToast(`Playing “${localTrack.title}”.`);
    } catch (error) {
      setToast(String(error));
    } finally {
      setNativeActionBusy(false);
    }
  }

  async function chooseTrack(track: Track) {
    setCurrent(track);
    setProgress(0);
    const addonTrack = addonResults.find((item) => `addon:${item.id}` === track.id);
    if (addonTrack) {
      setNativeActionBusy(true);
      setToast(`Preparing “${addonTrack.title}” from the lossless add-on…`);
      try {
        await waitForPreviousSessionToStop();
        const snapshot = await playLosslessAddon({
          baseUrl: addonBaseUrl.trim(),
          signingKey: addonSigningKey.trim() || null,
          trackId: addonTrack.id,
          title: addonTrack.title,
          artist: addonTrack.artist || "Unknown artist",
          album: addonTrack.album,
          durationMs: addonTrack.duration == null ? null : Math.round(addonTrack.duration * 1000),
          quality: addonQuality,
          atmos: addonAtmos || addonQuality === "dolby-atmos",
        });
        setPlayerSnapshot(snapshot);
        setCurrent(track);
        setProgress(0);
        setScrubPositionMs(null);
        scrubPositionRef.current = null;
        setToast(`Playing “${addonTrack.title}” from the lossless add-on.`);
      } catch (error) {
        const normalizeMatch = (value: string) => value.toLowerCase().replace(/[^a-z0-9]/g, "");
        const titleKey = normalizeMatch(addonTrack.title);
        const artistKey = normalizeMatch(addonTrack.artist || "");
        let youtubeFallback = youtubeResults.find((item) =>
          normalizeMatch(item.title) === titleKey &&
          (artistKey.length > 0 && (
            normalizeMatch(item.artist) === artistKey ||
            normalizeMatch(item.artist).includes(artistKey) ||
            artistKey.includes(normalizeMatch(item.artist))
          ))
        );
        // The current search results may not contain a close YouTube identity for an
        // add-on result. Retry a targeted native search before declaring fallback failed.
        if (desktop && !youtubeFallback) {
          try {
            const freshResults = await searchYouTubeMusicForPlayback(
              `${addonTrack.title} ${addonTrack.artist || ""}`.trim()
            );
            youtubeFallback = freshResults.find((item) =>
              normalizeMatch(item.title) === titleKey &&
              (artistKey.length > 0 && (
                normalizeMatch(item.artist) === artistKey ||
                normalizeMatch(item.artist).includes(artistKey) ||
                artistKey.includes(normalizeMatch(item.artist))
              ))
            );
          } catch {
            // Preserve the original add-on error if YouTube search itself is unavailable.
          }
        }
        if (desktop && youtubeFallback) {
          try {
            const snapshot = await playYouTubeMusic({
              videoId: youtubeFallback.videoId,
              title: youtubeFallback.title,
              artist: youtubeFallback.artist || "Unknown artist",
              album: youtubeFallback.album,
              durationMs: youtubeFallback.durationMs,
            });
            setPlayerSnapshot(snapshot);
            setCurrent(track);
            setProgress(0);
            setScrubPositionMs(null);
            scrubPositionRef.current = null;
            setToast(`Add-on unavailable; playing “${youtubeFallback.title}” from YouTube.`);
          } catch (youtubeError) {
            setToast(`Add-on failed: ${String(error)}. YouTube fallback failed: ${String(youtubeError)}`);
          }
        } else {
          setToast(`Add-on playback failed: ${String(error)}`);
        }
      } finally {
        setNativeActionBusy(false);
      }
      return;
    }
    const youtubeTrack = youtubeResults.find((item) => `youtube:${item.videoId}` === track.id);
    if (youtubeTrack) {
      if (!desktop) {
        setToast("Open the desktop app to resolve and play YouTube audio.");
        return;
      }
      setNativeActionBusy(true);
      setToast(`Resolving “${youtubeTrack.title}”…`);
      try {
        await waitForPreviousSessionToStop();
        let addonError: unknown = null;
        if (addonBaseUrl.trim()) {
          try {
            const snapshot = await playLosslessAddon({
              baseUrl: addonBaseUrl.trim(),
              signingKey: addonSigningKey.trim() || null,
              trackId: "",
              title: youtubeTrack.title,
              artist: youtubeTrack.artist || "Unknown artist",
              album: youtubeTrack.album,
              durationMs: youtubeTrack.durationMs,
              quality: addonQuality,
              atmos: addonAtmos || addonQuality === "dolby-atmos",
            });
            setPlayerSnapshot(snapshot);
            setCurrent(track);
            setProgress(0);
            setScrubPositionMs(null);
            scrubPositionRef.current = null;
            setToast(`Playing “${youtubeTrack.title}” from the lossless add-on.`);
            return;
          } catch (error) {
            addonError = error;
          }
        }
        try {
          const snapshot = await playYouTubeMusic({
            videoId: youtubeTrack.videoId,
            title: youtubeTrack.title,
            artist: youtubeTrack.artist || "Unknown artist",
            album: youtubeTrack.album,
            durationMs: youtubeTrack.durationMs,
          });
          setPlayerSnapshot(snapshot);
          setCurrent(track);
          setProgress(0);
          setScrubPositionMs(null);
          scrubPositionRef.current = null;
          setToast(`Playing “${youtubeTrack.title}” from YouTube.`);
        } catch (youtubeError) {
          const prefix = addonError ? `Add-on fallback: ${String(addonError)}. ` : "";
          throw new Error(prefix + String(youtubeError));
        }
      } catch (error) {
        setToast(`Playback failed: ${String(error)}`);
      } finally {
        setNativeActionBusy(false);
      }
      return;
    }
    const localTrack = localLibraryScan?.tracks.find((item) => item.path === track.id);
    if (localTrack) {
      await playLocalLibraryTrack(track);
      return;
    }
    if (desktop && localFilePath.trim() && track.id === localFilePath.trim()) {
      await startLocalPlayback();
      return;
    }
    if (desktop) {
      setToast("Native playback needs a real local audio file; illustrative sample tracks do not contain audio.");
    } else {
      setPlaying(true);
      setToast("Preview state only — no audio is being output.");
    }
  }

  async function playQueueOffset(offset: -1 | 1) {
    const source = desktop
      ? (queue.length > 0 ? queue.filter((track) => localLibraryScan?.tracks.some((item) => item.path === track.id)) : libraryTracks)
      : (queue.length > 0 ? queue : demoTracks);
    if (source.length === 0) {
      setToast(desktop ? "Scan your music folder or add local tracks to the queue first." : "The queue is empty.");
      return;
    }
    const currentIndex = source.findIndex((track) => track.id === current.id || (desktop && track.id === playerSnapshot?.track?.id));
    if (shuffleEnabled && source.length > 1) {
      const choices = source.map((_, index) => index).filter((index) => index !== currentIndex);
      const chosen = choices[Math.floor(Math.random() * choices.length)];
      await chooseTrack(source[chosen]);
      return;
    }
    let nextIndex: number;
    if (currentIndex < 0) {
      nextIndex = offset > 0 ? 0 : source.length - 1;
    } else {
      nextIndex = currentIndex + offset;
      if (nextIndex < 0 || nextIndex >= source.length) {
        if (repeatMode !== "all") {
          setToast(offset > 0 ? "End of queue." : "Beginning of queue.");
          return;
        }
        nextIndex = (nextIndex + source.length) % source.length;
      }
    }
    await chooseTrack(source[nextIndex]);
  }

  useEffect(() => {
    if (!desktop || playerSnapshot?.state !== "ended" || playerSnapshot.sessionId === 0) return;
    if (lastAutoAdvanceSession.current === playerSnapshot.sessionId) return;
    lastAutoAdvanceSession.current = playerSnapshot.sessionId;
    if (repeatMode === "one") {
      void chooseTrack(current);
      return;
    }
    const source = queue.length > 0
      ? queue.filter((track) => localLibraryScan?.tracks.some((item) => item.path === track.id))
      : libraryTracks;
    const currentIndex = source.findIndex((track) => track.id === current.id);
    if (source.length === 0) return;
    if (!shuffleEnabled && repeatMode !== "all" && currentIndex >= 0 && currentIndex === source.length - 1) return;
    if (source.length === 1 && currentIndex >= 0 && repeatMode !== "all") return;
    void playQueueOffset(1);
  }, [desktop, playerSnapshot?.state, playerSnapshot?.sessionId, queue, libraryTracks, localLibraryScan, current.id, repeatMode, shuffleEnabled]);

  async function previewControl(action: string) {
    if (action === "shuffle") {
      const next = !shuffleEnabled;
      setShuffleEnabled(next);
      setToast(next ? "Shuffle enabled." : "Shuffle disabled.");
      return;
    }
    if (action === "repeat") {
      const next = repeatMode === "off" ? "all" : repeatMode === "all" ? "one" : "off";
      setRepeatMode(next);
      setToast(next === "off" ? "Repeat disabled." : next === "all" ? "Repeat queue enabled." : "Repeat current track enabled.");
      return;
    }
    if (desktop) {
      if (action === "next" || action === "previous") {
        await playQueueOffset(action === "next" ? 1 : -1);
      } else if (action === "toggle") {
        await toggleNativePauseResume();
      }
      return;
    }
    if (action === "toggle") setPlaying((value) => !value);
    if (action === "next" || action === "previous") {
      const index = demoTracks.findIndex((track) => track.id === current.id);
      const offset = action === "next" ? 1 : -1;
      const nextIndex = (index + offset + demoTracks.length) % demoTracks.length;
      await chooseTrack(demoTracks[nextIndex]);
    }
  }

  async function browseLocalFile() {
    try {
      const path = await pickLocalFile();
      if (path) {
        setLocalFilePath(path);
        setToast("Selected local audio file.");
      }
    } catch (error) {
      setToast(String(error));
    }
  }

  async function startLocalPlayback() {
    const path = localFilePath.trim();
    if (!path) {
      setToast("Enter the full path to a local audio file first.");
      return;
    }
    setNativeActionBusy(true);
    try {
      const filename = path.split(/[\\/]/).pop() || "Local audio file";
      const metadata = await probeLocalFile(path);
      const snapshot = await playLocalFile({
        path,
        title: filename.replace(/\.[^.]+$/, ""),
        artist: "Local file",
        durationMs: metadata.durationMs,
        outputMode: "prefer_exclusive",
      });
      setPlayerSnapshot(snapshot);
      const title = filename.replace(/\.[^.]+$/, "");
      setCurrent({
        id: path,
        title,
        artist: "Local file",
        album: "Local file",
        duration: formatMediaDuration(metadata.durationMs),
        color: "slate",
        initials: title.trim().charAt(0).toUpperCase() || "♪",
      });
      const durationLabel = metadata.durationMs == null ? "duration unavailable" : formatPlaybackTime(metadata.durationMs);
      setToast(`Native playback request accepted · ${durationLabel} · ${metadata.sampleRateHz ?? "?"} Hz`);
    } catch (error) {
      setToast(String(error));
    } finally {
      setNativeActionBusy(false);
    }
  }

  async function stopNativePlayback() {
    if (!playerSnapshot || playerSnapshot.sessionId === 0) return;
    setNativeActionBusy(true);
    try {
      await stopPlayback(playerSnapshot.sessionId);
      setToast("Stopping native playback…");
    } catch (error) {
      setToast(String(error));
    } finally {
      setNativeActionBusy(false);
    }
  }

  async function toggleNativePauseResume() {
    if (!playerSnapshot || playerSnapshot.sessionId === 0) {
      if (localFilePath.trim() && current.id === localFilePath.trim()) {
        await startLocalPlayback();
      } else if (current.id.startsWith("youtube:")) {
        setToast("YouTube streaming playback is not connected yet.");
      } else if (localLibraryScan?.tracks.some((track) => track.path === current.id)) {
        await chooseTrack(current);
      } else {
        setToast("Choose a local file or a track from Your library to start playback.");
      }
      return;
    }
    setNativeActionBusy(true);
    try {
      if (playerSnapshot.state === "playing") {
        await pausePlayback(playerSnapshot.sessionId);
      } else if (playerSnapshot.state === "paused") {
        await resumePlayback(playerSnapshot.sessionId);
      } else if (playerSnapshot.state === "ended" || playerSnapshot.state === "failed") {
        if (localLibraryScan?.tracks.some((track) => track.path === current.id)) {
          await chooseTrack(current);
        } else if (localFilePath.trim() && current.id === localFilePath.trim()) {
          await startLocalPlayback();
        } else {
          setToast("Choose a local file to start playback again.");
        }
      }
    } catch (error) {
      setToast(String(error));
    } finally {
      setNativeActionBusy(false);
    }
  }

  function handleVolumeChange(value: number) {
    const next = Math.min(100, Math.max(0, Math.round(value)));
    setVolume(next);
    if (next > 0) volumeBeforeMute.current = next;
    if (desktop) {
      void setPlaybackVolume(next).catch((error: unknown) => setToast(String(error)));
    }
  }

  function toggleMute() {
    const next = volume > 0 ? 0 : (volumeBeforeMute.current || 100);
    if (volume > 0) volumeBeforeMute.current = volume;
    handleVolumeChange(next);
  }

  async function commitSeek() {
    const target = scrubPositionRef.current;
    if (target == null || !playerSnapshot || playerSnapshot.sessionId === 0) return;
    setNativeActionBusy(true);
    try {
      await seekPlayback(playerSnapshot.sessionId, target);
      setToast(`Seeking to ${formatPlaybackTime(target)}.`);
    } catch (error) {
      setToast(String(error));
    } finally {
      scrubPositionRef.current = null;
      setScrubPositionMs(null);
      setNativeActionBusy(false);
    }
  }

  async function openAudioDetails() {
    setAudioDetailsOpen(true); setAudioDetailsBusy(true); setAudioDetailsError("");
    try { setAudioDetails(await getAudioDetails()); } catch (error) { setAudioDetailsError(String(error)); }
    finally { setAudioDetailsBusy(false); }
  }
  function formatBitrate(value: number | null) { return value == null ? "Unavailable" : `${Math.round(value)} kbps`; }
  function formatBytes(value: number) { return value >= 1_000_000_000 ? `${(value / 1_000_000_000).toFixed(2)} GB` : value >= 1_000_000 ? `${(value / 1_000_000).toFixed(2)} MB` : `${Math.round(value / 1_000)} KB`; }
  const nativeTrackActive = Boolean(desktop && playerSnapshot?.track && playerSnapshot.sessionId !== 0);
  const nativePositionMs = nativeTrackActive ? playerSnapshot?.positionMs ?? 0 : 0;
  const nativeDurationMs = nativeTrackActive ? playerSnapshot?.durationMs ?? null : null;
  const displayedPositionMs = scrubPositionMs ?? nativePositionMs;
  const transportIsPlaying = desktop ? playerSnapshot?.state === "playing" : playing;
  const canSkipTracks = desktop ? (queue.length > 0 || libraryTracks.length > 0) : true;
  const canStopNative = Boolean(desktop && playerSnapshot && ["buffering", "playing", "paused", "seeking", "recovering_device"].includes(playerSnapshot.state));

  const heading = activeNav === "Home" ? "Good afternoon" : activeNav;
  const subtitle = activeNav === "Home" ? "A little space for your next favourite." : activeNav === "Liked songs" ? "The tracks you've kept close." : activeNav === "Your library" ? "Your music, all in one place." : activeNav === "Radio" ? "A thread to follow wherever it leads." : "Find something that feels like you.";

  return <div className="app-shell">
    <aside className="sidebar">
      <div className="brand"><div className="brand-mark" aria-hidden="true"><span/><span/><span/><span/></div><span>live<span className="brand-light">the</span>music</span></div>
      <div className="sidebar-label">YOUR SPACE</div>
      <nav className="primary-nav" aria-label="Primary navigation">
        {([["Home","home"],["Search","search"],["Your library","library"]] as [string,IconName][]).map(([label,icon]) =>
          <button key={label} className={"nav-item " + (activeNav === label ? "is-active" : "")} onClick={() => {setActiveNav(label);setQuery("");}}>
            <Icon name={icon} size={19}/><span>{label}</span>{label === "Home" && <span className="nav-active-dot"/>}
          </button>)}
      </nav>
      <div className="sidebar-label sidebar-label--playlists">YOUR COLLECTION <button className="icon-button icon-button--small" aria-label="Create playlist" onClick={() => setToast("Playlist creation will arrive with library persistence.")}><Icon name="plus" size={16}/></button></div>
      <nav className="primary-nav" aria-label="Your collection">
        <button className={"nav-item " + (activeNav === "Liked songs" ? "is-active" : "")} onClick={() => {setActiveNav("Liked songs");setQuery("");}}><span className="liked-nav-icon"><Icon name="heart" size={17}/></span><span>Liked songs</span></button>
        <button className={"nav-item " + (activeNav === "Radio" ? "is-active" : "")} onClick={() => setActiveNav("Radio")}><span className="radio-nav-icon"><Icon name="radio" size={17}/></span><span>Radio</span></button>
        <button className={"nav-item " + (activeNav === "Your library" ? "is-active" : "")} onClick={() => {setActiveNav("Your library");setQuery("");}}><Icon name="plus" size={18}/><span>Add music</span></button>
      </nav>
      <div className="sidebar-spacer"/>
      <div className="sidebar-note"><div className="sidebar-note__icon"><Icon name="headphones" size={17}/></div><div><strong>Made for listening</strong><p>Less noise. More music.</p></div></div>
      <button className="profile-button" onClick={() => setToast("Account and sync settings are planned for a later milestone.")}><div className="profile-avatar">L</div><div className="profile-copy"><strong>Local listener</strong><span>Personal space</span></div><Icon name="more" size={18}/></button>
    </aside>

    <main className="main-panel">
      <header className="topbar">
        <div className="history-buttons"><button className="round-button" aria-label="Back" onClick={() => setToast("Navigation history is not available in this preview.")}>‹</button><button className="round-button" aria-label="Forward" onClick={() => setToast("Navigation history is not available in this preview.")}>›</button></div>
        <label className="search-box"><Icon name="search" size={18}/><input ref={searchInputRef} value={query} onChange={(event) => {setQuery(event.target.value);if(event.target.value)setActiveNav("Search");}} placeholder="What do you want to hear?" aria-label={desktop ? "Search YouTube Music and local library" : "Search sample tracks"}/><kbd>Ctrl K</kbd></label>
        <div className="topbar-actions"><span className={"runtime-pill " + (desktop ? "runtime-pill--desktop" : "")}><span/>{desktop ? "Desktop shell" : "UI preview"}</span><button className="icon-button settings-button" aria-label="Settings" onClick={() => setActiveNav("Settings")}><Icon name="settings" size={18}/></button></div>
      </header>

      <div className="content-scroll">
        <section className="welcome-row"><div><div className="eyebrow"><span className="eyebrow-line"/> YOUR PERSONAL SOUNDTRACK</div><h1>{query ? "Search results" : heading}<span className="title-period">.</span></h1><p className="welcome-subtitle">{query ? "Matching “" + query + "” in " + (activeNav === "Your library" ? "your local library" : activeNav === "Search" && localLibraryScan ? "your local library and sample catalogue" : "sample tracks") : subtitle}</p></div><div className="welcome-date"><span className="date-dot"/> YOUR SPACE, YOUR PACE</div></section>

        {activeNav === "Settings" ? <section className="settings-panel"><div className="section-heading"><div><span className="eyebrow">PREFERENCES</span><h2>Settings</h2></div></div>
          <div className="settings-card"><div className="settings-icon"><Icon name="devices" size={20}/></div><div className="settings-copy"><strong>Native playback engine</strong><p>{status?.playbackAvailable ? "WASAPI + Symphonia backend connected. State: " + (playerSnapshot?.state ?? "loading") + "." : "Native playback is available only in the desktop runtime."}</p><p>{engineStatus?.pauseResumeAvailable ? "Pause and resume available." : "Pause/resume integration is still in progress."} {engineStatus?.positionReportingAvailable ? "Position reporting available." : "Position reporting is not connected yet."}</p></div><span className={"status-tag " + (status?.playbackAvailable ? "status-tag--ready" : "")}>{status?.playbackAvailable ? "CONNECTED" : "PREVIEW"}</span></div>
          <div className="settings-card settings-card--local-playback"><div className="settings-icon"><Icon name="headphones" size={20}/></div><div className="settings-copy"><strong>Play a local audio file</strong><p>Temporary integration control while the library scanner and native file picker are being built. Enter a full Windows path to a supported local file.</p><input className="native-path-input" value={localFilePath} onChange={(event) => setLocalFilePath(event.target.value)} placeholder="C:\\Music\\track.flac" aria-label="Full path to local audio file" disabled={!desktop || nativeActionBusy}/><div className="native-playback-actions"><button className="text-button" onClick={browseLocalFile} disabled={!desktop || nativeActionBusy}>Browse…</button><button className="primary-button" onClick={startLocalPlayback} disabled={!desktop || nativeActionBusy || !localFilePath.trim() || Boolean(playerSnapshot && ["buffering","playing","paused","seeking","stopping","recovering_device"].includes(playerSnapshot.state))}><Icon name="play" size={15}/> Play local file</button><button className="text-button" onClick={toggleNativePauseResume} disabled={!desktop || nativeActionBusy || !playerSnapshot || !["playing","paused"].includes(playerSnapshot.state)}><Icon name={playerSnapshot?.state === "paused" ? "play" : "pause"} size={14}/>{playerSnapshot?.state === "paused" ? " Resume" : " Pause"}</button><button className="text-button" onClick={stopNativePlayback} disabled={!desktop || nativeActionBusy || !playerSnapshot || !["buffering","playing","paused","seeking","stopping","recovering_device"].includes(playerSnapshot.state)}>Stop playback</button></div>{playerSnapshot && playerSnapshot.sessionId !== 0 && <p className="native-playback-position">Native audio clock: {formatPlaybackTime(playerSnapshot.positionMs)}{playerSnapshot.durationMs != null ? ` / ${formatPlaybackTime(playerSnapshot.durationMs)}` : ""}</p>}{playerSnapshot?.error && <p className="inline-error" role="alert">Playback failed ({playerSnapshot.error.stage} · {playerSnapshot.error.code}): {playerSnapshot.error.message}</p>}</div></div>
          <div className="settings-card settings-card--local-playback"><div className="settings-icon"><Icon name="headphones" size={20}/></div><div className="settings-copy"><strong>Optional lossless add-on</strong><p>Connect the same manifest, search and stream endpoints used by the legacy desktop. Search results merge into Search and resolved media is fetched/materialized before native playback. Uses the legacy default signature or an optional private add-on signing secret.</p><input className="native-path-input" value={addonBaseUrl} onChange={(event) => setAddonBaseUrl(event.target.value)} placeholder="https://your-addon.example" aria-label="Lossless add-on base URL" disabled={!desktop || addonHealthBusy}/><input className="native-path-input" type="password" autoComplete="off" spellCheck={false} value={addonSigningKey} onChange={(event) => setAddonSigningKey(event.target.value)} placeholder="Optional add-on signing secret" aria-label="Optional add-on signing secret" disabled={!desktop || addonHealthBusy}/><div className="native-playback-actions"><button className="primary-button" onClick={async () => { setAddonHealthBusy(true); setAddonHealth(""); try { const health = await checkLosslessAddon(addonBaseUrl.trim(), addonSigningKey.trim() || null); setAddonHealth(`${health.connected ? "Connected" : "Connection failed"}: ${health.message}`); } catch (error) { setAddonHealth(`Connection failed: ${String(error)}`); } finally { setAddonHealthBusy(false); } }} disabled={!desktop || addonHealthBusy || !addonBaseUrl.trim()}>{addonHealthBusy ? " Checking…" : " Check connection"}</button><select className="native-path-input" value={addonQuality} onChange={(event) => setAddonQuality(event.target.value as AddonQuality)} aria-label="Add-on quality preference" disabled={!desktop}><option value="dolby-atmos">Dolby Atmos</option><option value="24-192">24-bit / 192 kHz</option><option value="24-96">24-bit / 96 kHz</option><option value="24-48">24-bit / 48 kHz</option><option value="24-44.1">24-bit / 44.1 kHz</option><option value="16-44.1">16-bit / 44.1 kHz</option><option value="mp3-320">MP3 320 kbps</option><option value="data-saver">Data saver</option><option value="youtube-only">YouTube only</option></select><label className="inline-addon-toggle"><input type="checkbox" checked={addonAtmos} onChange={(event) => setAddonAtmos(event.target.checked)} disabled={!desktop}/> Prefer Atmos when available</label></div>{addonHealth && <p className={addonHealth.startsWith("Connection failed:") ? "inline-error" : "sample-disclaimer"} role="status">{addonHealth}</p>}{addonSearchError && <p className="inline-error" role="status">{addonSearchError}</p>}</div></div>
          <div className="settings-card"><div className="settings-icon"><Icon name="spark" size={20}/></div><div className="settings-copy"><strong>Interface</strong><p>Dark appearance · Compact library · Keyboard-friendly controls</p></div><span className="status-tag status-tag--ready">ACTIVE</span></div>
          {statusError && <p className="inline-error">Couldn't read desktop status: {statusError}</p>}
        </section> : <>
          {!query && activeNav === "Home" && <section className="hero-card">
            <div className="hero-copy"><div className="hero-kicker"><Icon name="spark" size={14}/> THE DAILY ROTATION</div><h2>Find your<br/>own <em>frequency.</em></h2><p>A hand-picked corner of the demo library to ease you into the moment.</p><button className="primary-button" onClick={() => chooseTrack(demoTracks[0])}><Icon name="play" size={16}/> Explore the mix <Icon name="arrow" size={16}/></button><div className="hero-meta"><span className="hero-meta-dot"/> SAMPLE COLLECTION <span className="hero-meta-divider"/> 6 TRACKS</div></div>
            <div className="hero-art" aria-hidden="true"><div className="hero-art-halo"/><div className="hero-art-ring hero-art-ring--one"/><div className="hero-art-ring hero-art-ring--two"/><div className="hero-art-core"><div className="hero-art-core-inner"><span className="hero-art-glyph">l<span>t</span>m</span><span className="hero-art-caption">INTO THE<br/>ATMOSPHERE</span></div></div><div className="hero-art-orbit hero-art-orbit--one"/><div className="hero-art-orbit hero-art-orbit--two"/><div className="hero-art-star">✳</div></div>
            <div className="hero-index">01 <span>/</span> 04</div>
          </section>}
          {!query && activeNav === "Home" && <section className="quick-picks" aria-label="Quick picks">
            <button className="quick-pick" onClick={() => setActiveNav("Liked songs")}><span className="quick-pick-art quick-pick-art--liked"><Icon name="heart" size={22}/></span><span><strong>Liked songs</strong><small>{liked.length} saved in preview</small></span><Icon name="chevron" size={16}/></button>
            <button className="quick-pick" onClick={() => {setActiveNav("Your library");setQuery("");}}><span className="quick-pick-art quick-pick-art--library"><Icon name="library" size={22}/></span><span><strong>Your library</strong><small>Browse the collection</small></span><Icon name="chevron" size={16}/></button>
          </section>}
          {activeNav === "Your library" && <section className="settings-panel library-scan-panel">
            <div className="section-heading"><div><span className="eyebrow">LOCAL COLLECTION</span><h2>Scan your music folder</h2></div></div>
            <div className="settings-card settings-card--local-playback"><div className="settings-icon"><Icon name="library" size={20}/></div><div className="settings-copy">
              <strong>Build your local library</strong>
              <p>Scan a folder recursively. Supported audio files are probed locally; unreadable files are skipped, and the scanner stops after 2,000 playable tracks.</p>
              <input className="native-path-input" value={localLibraryPath} onChange={(event) => setLocalLibraryPath(event.target.value)} placeholder="C:\\Music" aria-label="Folder path to scan" disabled={!desktop || libraryScanBusy}/>
              <div className="native-playback-actions"><button className="primary-button" onClick={scanLibrary} disabled={!desktop || libraryScanBusy || !localLibraryPath.trim()}><Icon name="library" size={15}/>{libraryScanBusy ? " Scanning…" : " Scan folder"}</button><span className="status-tag">{localLibraryScan ? `${localLibraryScan.tracks.length} TRACKS` : "NOT SCANNED"}</span></div>
              {localLibraryScan && <p>Scanned {localLibraryScan.scannedFiles} supported file{localLibraryScan.scannedFiles === 1 ? "" : "s"}; skipped {localLibraryScan.skippedFiles}. Root: {localLibraryScan.rootPath}{localLibraryScan.truncated ? " · 2,000-track safety limit reached; more files may exist." : ""}</p>}
              {libraryScanError && <p className="inline-error" role="alert">{libraryScanError}</p>}
            </div></div>
          </section>}
          <section className="tracks-section"><div className="section-heading"><div><span className="eyebrow">{activeNav === "Your library" ? "SCANNED LOCAL FILES" : query ? "SEARCH RESULTS" : activeNav === "Liked songs" ? "YOUR FAVOURITES" : "A GOOD PLACE TO START"}</span><h2>{activeNav === "Liked songs" ? "Liked tracks" : activeNav === "Search" || query ? "Tracks for this moment" : activeNav === "Your library" ? "Your collection" : activeNav === "Radio" ? "Try a frequency" : "Made for this moment"}</h2></div><button className="text-button" onClick={() => {setActiveNav("Your library");setQuery("");}}>See collection <Icon name="arrow" size={15}/></button></div>
            {activeNav === "Search" && desktop && query.trim().length >= 2 && <p className={youtubeSearchError || addonSearchError ? "inline-error" : "sample-disclaimer"} role="status">{youtubeSearchError ? "YouTube Music search failed: " + youtubeSearchError : addonSearchError ? "Lossless add-on search failed: " + addonSearchError : youtubeSearchBusy || addonSearchBusy ? "Searching music providers…" : `${youtubeResults.length} YouTube Music · ${addonResults.length} add-on results`}</p>}
            <div className="track-table"><div className="track-table-head"><span className="track-number">#</span><span>TITLE</span><span>{activeNav === "Your library" ? "FORMAT" : "ALBUM"}</span><span className="track-duration"><Icon name="clock" size={15}/></span><span/></div>
              {tracks.map((track,index) => <div className={"track-row " + (current.id === track.id ? "track-row--current" : "")} key={track.id} onDoubleClick={() => chooseTrack(track)}>
                <button className="track-number track-play-cell" aria-label={"Play " + track.title} onClick={() => chooseTrack(track)}>{current.id === track.id && playing && !desktop ? <span className="playing-bars"><i/><i/><i/></span> : <><span className="track-index">{String(index+1).padStart(2,"0")}</span><span className="track-play-hover"><Icon name="play" size={15}/></span></>}</button>
                <button className="track-title-cell" onClick={() => chooseTrack(track)}><Artwork track={track}/><span className="track-title-copy"><strong>{track.title}</strong><small>{track.artist}</small></span></button>
                <span className="track-album">{track.album}</span><span className="track-duration">{track.duration}</span>
                <div className="track-actions"><button className="queue-add-button" aria-label={"Add " + track.title + " to queue"} title="Add to queue" onClick={() => addToQueue(track)}><Icon name="plus" size={15}/></button><button className={"like-button " + (liked.includes(track.id) ? "is-liked" : "")} aria-label={liked.includes(track.id) ? "Unlike track" : "Like track"} onClick={() => setLiked((items) => items.includes(track.id) ? items.filter((id) => id !== track.id) : [...items,track.id])}><Icon name="heart" size={16}/></button><button className="icon-button icon-button--small" aria-label={"More options for " + track.title} onClick={() => setToast("Track actions will be connected with the real library.")}><Icon name="more" size={17}/></button></div>
              </div>)}
              {tracks.length === 0 && <div className="empty-state"><div className="empty-state-icon"><Icon name={activeNav === "Your library" ? "library" : "search"} size={22}/></div><strong>{activeNav === "Your library" ? (localLibraryScan ? "No playable files found" : "Your library is waiting") : activeNav === "Search" && desktop && (youtubeSearchBusy || addonSearchBusy) ? "Searching music providers…" : activeNav === "Search" && desktop && (youtubeSearchError || addonSearchError) ? "Music search failed" : activeNav === "Search" && desktop && query.trim().length >= 2 ? "No music provider matches" : "Nothing in this corner yet"}</strong><p>{activeNav === "Your library" ? (localLibraryScan ? "Try scanning a different folder or check the supported file types." : "Enter a music folder above and scan it to find real local tracks.") : activeNav === "Search" && desktop && (youtubeSearchError || addonSearchError) ? (youtubeSearchError || addonSearchError) : "Try another title, artist, or album."}</p>{activeNav !== "Your library" && <button className="text-button" onClick={() => setQuery("")}>Clear search</button>}{activeNav === "Your library" && !localLibraryScan && <button className="text-button" onClick={() => void scanLibrary()}>Scan folder</button>}</div>}
            </div>
            <div className="sample-disclaimer"><Icon name="spark" size={14}/><span>{activeNav === "Your library" ? "Local file metadata is read from the selected folder. Track titles currently use filenames; embedded tag reading is not implemented yet." : activeNav === "Search" && desktop && query.trim().length >= 2 ? "YouTube and add-on results are real metadata. Add-on media is materialized and verified before native playback; live end-to-end add-on audio is not yet verified." : localLibraryScan && (activeNav === "Search" || activeNav === "Liked songs") ? "This list may include scanned local files and illustrative demo entries; only scanned local files can play." : "Sample tracks and artwork are illustrative. They are not bundled audio and cannot be played."}</span></div>
          </section>
        </>}
        <footer className="page-footer"><span>LIVE THE MOMENT<span className="footer-dot">.</span></span><span>CRAFTED FOR THE WAY YOU LISTEN</span></footer>
      </div>
    </main>

    <footer className="player-bar">
      <div className="now-playing"><Artwork track={current}/><div className="now-playing-copy"><strong>{desktop && playerSnapshot?.track ? playerSnapshot.track.title : current.title}</strong><span>{desktop && playerSnapshot?.track ? playerSnapshot.track.artist : current.artist}</span></div><button className={"like-button now-playing-like " + (liked.includes(current.id) ? "is-liked" : "")} aria-label="Like current track" onClick={() => setLiked((items) => items.includes(current.id) ? items.filter((id) => id !== current.id) : [...items,current.id])}><Icon name="heart" size={16}/></button></div>
      <div className="player-center"><div className="player-controls"><button className={"player-secondary " + (shuffleEnabled ? "is-active" : "")} aria-label={shuffleEnabled ? "Disable shuffle" : "Enable shuffle"} title={shuffleEnabled ? "Shuffle on" : "Shuffle off"} onClick={() => void previewControl("shuffle")}><Icon name="shuffle" size={17}/></button><button className="player-skip" aria-label="Previous track" onClick={() => void previewControl("previous")} disabled={nativeActionBusy || (desktop && !canSkipTracks)}><Icon name="previous" size={19}/></button><button className="player-main-button" aria-label={transportIsPlaying ? "Pause playback" : "Play playback"} onClick={() => void previewControl("toggle")} disabled={nativeActionBusy}><Icon name={transportIsPlaying ? "pause" : "play"} size={19}/></button><button className="player-skip" aria-label="Next track" onClick={() => void previewControl("next")} disabled={nativeActionBusy || (desktop && !canSkipTracks)}><Icon name="next" size={19}/></button><button className={"player-secondary " + (repeatMode !== "off" ? "is-active" : "")} aria-label={"Repeat " + repeatMode} title={"Repeat " + repeatMode} onClick={() => void previewControl("repeat")}><Icon name="repeat" size={17}/></button></div>
        <div className="progress-row"><span>{desktop ? (nativeTrackActive ? formatPlaybackTime(displayedPositionMs) : "—:—") : playing ? formatPlaybackTime(72_000) : "0:00"}</span><div className="progress-track"><div className="progress-fill" style={{width: desktop ? (nativeDurationMs ? Math.min(100, displayedPositionMs / nativeDurationMs * 100) : 0) + "%" : progress + "%"}}/><span className="progress-thumb" style={{left: desktop ? (nativeDurationMs ? Math.min(100, displayedPositionMs / nativeDurationMs * 100) : 0) + "%" : progress + "%"}}/>{desktop && <input className="progress-seek-input" type="range" min="0" max={nativeDurationMs ?? 0} step="250" value={Math.min(nativeDurationMs ?? 0, displayedPositionMs)} aria-label="Seek playback position" disabled={!nativeTrackActive || !playerSnapshot || !["playing", "paused"].includes(playerSnapshot.state) || nativeDurationMs == null || nativeDurationMs <= 0 || nativeActionBusy} onChange={(event) => { const value = Number(event.currentTarget.value); scrubPositionRef.current = value; setScrubPositionMs(value); }} onPointerUp={() => void commitSeek()} onPointerCancel={() => { scrubPositionRef.current = null; setScrubPositionMs(null); }} onKeyUp={() => void commitSeek()}/>}</div><span>{desktop ? (nativeDurationMs == null ? "—:—" : formatPlaybackTime(nativeDurationMs)) : current.duration}</span></div>
      </div>
      <div className="player-right"><span className={"audio-state " + (desktop && !status?.playbackAvailable ? "audio-state--pending" : "")}><span/>{desktop ? (playerSnapshot?.state === "playing" ? "Playing" : playerSnapshot?.state === "paused" ? "Paused" : playerSnapshot?.state === "seeking" ? "Seeking" : playerSnapshot?.state === "buffering" ? "Buffering" : playerSnapshot?.state === "stopping" ? "Stopping" : playerSnapshot?.state === "failed" ? "Playback failed" : playerSnapshot?.state === "ended" ? "Ended" : "Local playback") : "Preview only"}</span><button className="player-secondary" aria-label="Stop playback" title="Stop playback" onClick={() => void stopNativePlayback()} disabled={!canStopNative || nativeActionBusy}><Icon name="stop" size={16}/></button><button className={"player-secondary queue-toggle " + (queueOpen ? "is-active" : "")} aria-label={"Open playback queue, " + queue.length + " tracks"} aria-expanded={queueOpen} onClick={() => setQueueOpen((open) => !open)}><Icon name="queue" size={17}/>{queue.length > 0 && <span className="queue-count">{queue.length}</span>}</button><button className="player-secondary device-button" aria-label="Output devices" onClick={() => setToast("Device selection will use the native audio endpoint API.")}><Icon name="devices" size={17}/></button><button className="audio-details-button" onClick={() => void openAudioDetails()} disabled={!nativeTrackActive} title="View song bitrate and output capabilities">Audio Details</button><button className="player-secondary" aria-label={volume === 0 ? "Unmute playback" : "Mute playback"} title={volume === 0 ? "Unmute" : "Mute"} onClick={toggleMute}><Icon name={volume === 0 ? "volumeMute" : "volume"} size={17}/></button><input className="volume-slider" type="range" min="0" max="100" value={volume} onChange={(event) => handleVolumeChange(Number(event.target.value))} aria-label="Playback volume"/></div>
    </footer>
    {audioDetailsOpen && <div className="audio-details-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setAudioDetailsOpen(false); }}><section className="audio-details-panel" role="dialog" aria-modal="true" aria-labelledby="audio-details-title"><header className="audio-details-header"><div><span className="eyebrow">PLAYBACK TRANSPARENCY</span><h2 id="audio-details-title">Audio Details</h2><p>Actual song properties and output device capability.</p></div><button className="icon-button icon-button--small" aria-label="Close audio details" onClick={() => setAudioDetailsOpen(false)}>×</button></header>{audioDetailsBusy ? <div className="audio-details-loading">Inspecting song metadata and probing output formats…</div> : audioDetailsError ? <p className="inline-error">{audioDetailsError}</p> : audioDetails && <><div className="audio-details-section"><h3>Song · actual media file</h3><div className="audio-details-grid"><div><small>Codec</small><strong>{audioDetails.codec}</strong></div><div><small>Average bitrate</small><strong>{formatBitrate(audioDetails.bitrateKbps)}</strong></div><div><small>Sample rate</small><strong>{audioDetails.sampleRateHz ? `${(audioDetails.sampleRateHz / 1000).toFixed(audioDetails.sampleRateHz % 1000 ? 1 : 0)} kHz` : "Unavailable"}</strong></div><div><small>Bit depth</small><strong>{audioDetails.bitDepth ? `${audioDetails.bitDepth}-bit` : "Not reported"}</strong></div><div><small>Channels</small><strong>{audioDetails.channels ?? "Unavailable"}</strong></div><div><small>File size</small><strong>{formatBytes(audioDetails.fileSizeBytes)}</strong></div></div><p className="audio-details-footnote">Bitrate is calculated from the verified media file size and duration (average encoded bitrate).</p></div><div className="audio-details-section"><h3>Output path · Windows WASAPI</h3><div className="audio-details-grid"><div className="audio-details-wide"><small>Selected device</small><strong>{audioDetails.outputDeviceName}</strong></div><div className="audio-details-wide"><small>Windows device format</small><strong>{audioDetails.outputDeviceFormat}</strong></div><div className="audio-details-wide"><small>Windows shared mixer format</small><strong>{audioDetails.sharedMixFormat}</strong></div></div></div><div className="audio-details-section"><h3>Maximum output capability</h3><div className="audio-details-highlight"><div><small>Highest driver-accepted exclusive sample rate</small><strong>{audioDetails.maxExclusiveSampleRateHz ? `${(audioDetails.maxExclusiveSampleRateHz / 1000).toFixed(audioDetails.maxExclusiveSampleRateHz % 1000 ? 1 : 0)} kHz` : "Not established"}</strong></div><div><small>Highest accepted valid bit depth</small><strong>{audioDetails.maxExclusiveBitDepth ? `${audioDetails.maxExclusiveBitDepth}-bit` : "Not established"}</strong></div></div><small className="audio-details-rate-list">Accepted exclusive sample rates: {audioDetails.supportedExclusiveRates.length ? audioDetails.supportedExclusiveRates.map((rate) => `${(rate / 1000).toFixed(rate % 1000 ? 1 : 0)} kHz`).join(" · ") : "Not established"}</small><p className="audio-details-footnote">Capability scan queries formats accepted by this Windows endpoint driver. It does not prove the physical DAC's limits or the format currently reaching the DAC.</p></div></>}</section></div>}    {queueOpen && <aside className="queue-panel" aria-label="Playback queue"><div className="queue-panel-header"><div><span className="eyebrow">{desktop ? "LOCAL PLAYBACK" : "PREVIEW ONLY"}</span><h2>Up next <span>{queue.length}</span></h2></div><button className="icon-button icon-button--small" aria-label="Close queue" onClick={() => setQueueOpen(false)}>×</button></div><p className="queue-panel-note">{desktop ? "Queue controls play scanned local audio files. YouTube stream playback is not connected yet." : "Illustrative queue · preview only"}</p>{queue.length === 0 ? <div className="queue-empty"><Icon name="queue" size={22}/><strong>Your queue is clear</strong><span>Add playable tracks with the + button in the collection.</span></div> : <div className="queue-list">{queue.map((track, index) => <div className="queue-row" key={track.id + "-" + index}><Artwork track={track}/><button className="queue-row-copy" onClick={() => void chooseTrack(track)}><strong>{track.title}</strong><span>{track.artist}</span></button><button className="queue-remove-button" aria-label={"Remove " + track.title + " from queue"} onClick={() => setQueue((items) => items.filter((_, itemIndex) => itemIndex !== index))}>×</button></div>)}</div>}<div className="queue-panel-footer"><button className="text-button" onClick={() => setQueue([])} disabled={queue.length === 0}>Clear queue</button><span>{desktop ? "Local files" : "Sample data"}</span></div></aside>}
    {toast && <div className="toast" role="status"><span className="toast-dot"/>{toast}</div>}
  </div>;
}