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