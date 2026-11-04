import { invoke, isTauri } from "@tauri-apps/api/core";

export type DesktopStatus = {
  productName: string;
  appVersion: string;
  integrationStage: string;
  audioEngine: string;
  playbackAvailable: boolean;
};

export type PlaybackState =
  | "idle"
  | "resolving"
  | "buffering"
  | "playing"
  | "paused"
  | "seeking"
  | "stopping"
  | "ended"
  | "recovering_device"
  | "failed";

export type PlaybackSnapshot = {
  sessionId: number;
  state: PlaybackState;
  track: null | {
    id: string;
    title: string;
    artist: string;
    album: string | null;
    durationMs: number | null;
  };
  positionMs: number;
  durationMs: number | null;
  error: null | {
    code: string;
    stage: string;
    message: string;
  };
};

const browserStatus: DesktopStatus = {
  productName: "LiveTheMusic",
  appVersion: "0.1.0",
  integrationStage: "browser_preview",
  audioEngine: "native_backend_unavailable_in_browser",
  playbackAvailable: false,
};

export type AudioEngineStatus = {
  contractVersion: number;
  backendConnected: boolean;
  playbackAvailable: boolean;
  inputKind: string;
  outputPolicies: string[];
  pauseResumeAvailable: boolean;
  positionReportingAvailable: boolean;
  seekAvailable: boolean;
  volumeControlAvailable: boolean;
};

export type AudioDetails = {
  codec: string; bitrateKbps: number | null; sampleRateHz: number | null; bitDepth: number | null;
  channels: number | null; durationMs: number | null; fileSizeBytes: number; outputDeviceName: string;
  outputDeviceId: string; outputDeviceFormat: string; sharedMixFormat: string;
  maxExclusiveSampleRateHz: number | null; maxExclusiveBitDepth: number | null; supportedExclusiveRates: number[];
};
export type LocalFileMetadata = {
  codec: string;
  sampleRateHz: number | null;
  channels: number | null;
  bitsPerSample: number | null;
  durationMs: number | null;
};

export type LocalLibraryTrack = {
  path: string;
  title: string;
  artist: string;
  album: string | null;
  codec: string;
  sampleRateHz: number | null;
  channels: number | null;
  bitsPerSample: number | null;
  durationMs: number | null;
};

export type LocalLibraryScan = {
  rootPath: string;
  tracks: LocalLibraryTrack[];
  scannedFiles: number;
  skippedFiles: number;
  truncated: boolean;
};

export type YouTubeSearchResult = {
  videoId: string;
  title: string;
  artist: string;
  album: string | null;
  durationMs: number | null;
  thumbnailUrl: string | null;
};


export type AddonQuality =
  | "dolby-atmos"
  | "24-192"
  | "24-96"
  | "24-48"
  | "24-44.1"
  | "16-44.1"
  | "mp3-320"
  | "data-saver"
  | "youtube-only";

export type AddonManifest = {
  id: string | null;
  name: string | null;
  version: string | null;
  resources: string[] | null;
  root: string | null;
};

export type AddonTrack = {
  id: string;
  title: string;
  artist: string;
  album: string | null;
  duration: number | null;
  format: string | null;
  audioQuality: string | null;
  atmos: boolean | null;
  audioModes: string[] | null;
  artworkURL: string | null;
};

export type AddonStream = {
  url: string | null;
  dataUrl: string | null;
  format: string | null;
  codec: string | null;
  quality: string | null;
  sampleRate: number | null;
  bitDepth: number | null;
  bitrate: number | null;
  manifest: string | null;
  manifestXml: string | null;
  audioMode: string | null;
  encrypted: boolean | null;
};

export type AddonResolvedStream = {
  stream: AddonStream;
  requestHeaders: { name: string; value: string }[];
};

export async function pickLocalFile(): Promise<string | null> {
  if (!isTauri()) throw new Error("The native file picker is available only in the desktop app.");
  return invoke<string | null>("pick_local_file");
}

export async function probeLocalFile(path: string): Promise<LocalFileMetadata> {
  if (!isTauri()) throw new Error("Local-file metadata probing is available only in the desktop app.");
  return invoke<LocalFileMetadata>("probe_local_file", { path });
}

export async function scanLocalLibrary(rootPath: string): Promise<LocalLibraryScan> {
  if (!isTauri()) throw new Error("Local-library scanning is available only in the desktop app.");
  return invoke<LocalLibraryScan>("scan_local_library", { rootPath });
}

export async function searchYouTubeMusic(query: string): Promise<YouTubeSearchResult[]> {
  if (!isTauri()) throw new Error("YouTube Music search is available only in the desktop app.");
  return invoke<YouTubeSearchResult[]>("search_youtube_music", { query });
}

/** Search in a separate cancellation domain so UI search edits cannot cancel playback fallback. */
export async function searchYouTubeMusicForPlayback(query: string): Promise<YouTubeSearchResult[]> {
  if (!isTauri()) throw new Error("YouTube Music search is available only in the desktop app.");
  return invoke<YouTubeSearchResult[]>("search_youtube_music_for_playback", { query });
}


export type AddonHealth = {
  connected: boolean;
  message: string;
  manifest: AddonManifest | null;
};

export async function checkLosslessAddon(baseUrl: string, signingKey: string | null): Promise<AddonHealth> {
  if (!isTauri()) throw new Error("The lossless add-on is available only in the desktop app.");
  return invoke<AddonHealth>("check_lossless_addon", { baseUrl, signingKey });
}

export async function searchLosslessAddon(
  baseUrl: string,
  signingKey: string | null,
  query: string,
  quality: AddonQuality = "24-192",
  atmos = false,
): Promise<AddonTrack[]> {
  if (!isTauri()) throw new Error("The lossless add-on is available only in the desktop app.");
  return invoke<AddonTrack[]>("search_lossless_addon", { baseUrl, signingKey, query, quality, atmos });
}

export async function resolveLosslessAddonStream(
  baseUrl: string,
  signingKey: string | null,
  trackId: string,
  quality: AddonQuality = "24-192",
  atmos = false,
): Promise<AddonResolvedStream> {
  if (!isTauri()) throw new Error("The lossless add-on is available only in the desktop app.");
  return invoke<AddonResolvedStream>("resolve_lossless_addon_stream", {
    baseUrl,
    signingKey,
    trackId,
    quality,
    atmos,
  });
}

export type PlayLosslessAddonRequest = {
  baseUrl: string;
  signingKey: string | null;
  trackId: string;
  title: string;
  artist: string;
  album?: string | null;
  durationMs?: number | null;
  quality?: AddonQuality;
  atmos?: boolean;
};

export async function playLosslessAddon(request: PlayLosslessAddonRequest): Promise<PlaybackSnapshot> {
  if (!isTauri()) throw new Error("Lossless add-on playback is available only in the desktop app.");
  return invoke<PlaybackSnapshot>("play_lossless_addon", request);
}

export type PlayYouTubeMusicRequest = {
  videoId: string;
  title: string;
  artist: string;
  album?: string | null;
  durationMs?: number | null;
};

export async function playYouTubeMusic(request: PlayYouTubeMusicRequest): Promise<PlaybackSnapshot> {
  if (!isTauri()) throw new Error("Native YouTube playback is available only in the desktop app.");
  return invoke<PlaybackSnapshot>("play_youtube_music", request);
}

export async function cancelYouTubeSearch(): Promise<void> {
  if (!isTauri()) return;
  await invoke<void>("cancel_youtube_search");
}

export type PlayLocalFileRequest = {
  path: string;
  title: string;
  artist: string;
  album?: string | null;
  durationMs?: number | null;
  endpointId?: string | null;
  outputMode?: "prefer_exclusive" | "explicit_shared";
};

const browserSnapshot: PlaybackSnapshot = {
  sessionId: 0,
  state: "idle",
  track: null,
  positionMs: 0,
  durationMs: null,
  error: null,
};

/** Returns truthful native status. Browser preview uses an explicit scaffold status. */
export async function getDesktopStatus(): Promise<DesktopStatus> {
  if (!isTauri()) return browserStatus;
  return invoke<DesktopStatus>("get_desktop_status");
}

/** Returns the authoritative native playback snapshot, not React-owned playback state. */
export async function getPlayerSnapshot(): Promise<PlaybackSnapshot> {
  if (!isTauri()) return browserSnapshot;
  return invoke<PlaybackSnapshot>("get_player_snapshot");
}

/** Returns source metadata and a driver-probed capability report for the active track. */
export async function getAudioDetails(): Promise<AudioDetails> {
  if (!isTauri()) throw new Error("Audio details require the native desktop runtime.");
  return invoke<AudioDetails>("get_audio_details");
}
/** Returns the native backend's actual capability flags. */
export async function getAudioEngineStatus(): Promise<AudioEngineStatus> {
  if (!isTauri()) {
    return {
      contractVersion: 1,
      backendConnected: false,
      playbackAvailable: false,
      inputKind: "local_file",
      outputPolicies: [],
      pauseResumeAvailable: false,
      positionReportingAvailable: false,
      seekAvailable: false,
      volumeControlAvailable: false,
    };
  }
  return invoke<AudioEngineStatus>("get_audio_engine_status");
}

/** Starts native playback of a local file. Demo catalogue entries are not real media. */
export async function playLocalFile(request: PlayLocalFileRequest): Promise<PlaybackSnapshot> {
  if (!isTauri()) throw new Error("Native local-file playback is available only in the desktop app.");
  return invoke<PlaybackSnapshot>("play_local_file", request);
}

export async function stopPlayback(sessionId: number): Promise<void> {
  if (!isTauri()) throw new Error("Native playback is unavailable in browser preview.");
  return invoke<void>("stop_playback", { sessionId });
}

export async function pausePlayback(sessionId: number): Promise<void> {
  if (!isTauri()) throw new Error("Native playback is unavailable in browser preview.");
  return invoke<void>("pause_playback", { sessionId });
}

export async function resumePlayback(sessionId: number): Promise<void> {
  if (!isTauri()) throw new Error("Native playback is unavailable in browser preview.");
  return invoke<void>("resume_playback", { sessionId });
}

export async function seekPlayback(sessionId: number, positionMs: number): Promise<void> {
  if (!isTauri()) throw new Error("Native playback is unavailable in browser preview.");
  return invoke<void>("seek_playback", { sessionId, positionMs: Math.max(0, Math.floor(positionMs)) });
}

export async function setPlaybackVolume(percent: number): Promise<void> {
  if (!isTauri()) return;
  const safePercent = Math.min(100, Math.max(0, Math.round(percent)));
  return invoke<void>("set_playback_volume", { percent: safePercent });
}

export function isDesktopRuntime(): boolean {
  return isTauri();
}