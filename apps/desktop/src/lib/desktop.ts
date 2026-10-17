import { invoke, isTauri } from "@tauri-apps/api/core";

export type DesktopStatus = {
  productName: string;
  appVersion: string;
  integrationStage: "ui_scaffold";
  audioEngine: "standalone_poc";
  playbackAvailable: false;
};

const browserStatus: DesktopStatus = {
  productName: "LiveTheMusic",
  appVersion: "0.1.0",
  integrationStage: "ui_scaffold",
  audioEngine: "standalone_poc",
  playbackAvailable: false,
};

/** Returns truthful native status. Browser preview uses an explicit scaffold status. */
export async function getDesktopStatus(): Promise<DesktopStatus> {
  if (!isTauri()) return browserStatus;
  return invoke<DesktopStatus>("get_desktop_status");
}

export function isDesktopRuntime(): boolean {
  return isTauri();
}