import { invoke, isTauri } from "@tauri-apps/api/core";

export type DesktopStatus = {
  productName: string;
  appVersion: string;
  integrationStage: "player_core_scaffold";
  audioEngine: "standalone_poc";
  playbackAvailable: false;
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
  integrationStage: "player_core_scaffold",
  audioEngine: "standalone_poc",
  playbackAvailable: false,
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

export function isDesktopRuntime(): boolean {
  return isTauri();
}
