use livethemusic_player_core::{PlaybackCoordinator, PlaybackSnapshot};
use serde::Serialize;
use std::sync::Mutex;
use tauri::State;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DesktopStatus {
    product_name: &'static str,
    app_version: &'static str,
    integration_stage: &'static str,
    audio_engine: &'static str,
    playback_available: bool,
}

#[tauri::command]
fn get_desktop_status() -> DesktopStatus {
    DesktopStatus {
        product_name: "LiveTheMusic",
        app_version: env!("CARGO_PKG_VERSION"),
        integration_stage: "player_core_scaffold",
        audio_engine: "standalone_poc",
        playback_available: false,
    }
}

#[tauri::command]
fn get_player_snapshot(
    coordinator: State<'_, Mutex<PlaybackCoordinator>>,
) -> Result<PlaybackSnapshot, String> {
    coordinator
        .lock()
        .map(|core| core.snapshot())
        .map_err(|_| "Playback coordinator state is unavailable.".to_owned())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Mutex::new(PlaybackCoordinator::default()))
        .invoke_handler(tauri::generate_handler![
            get_desktop_status,
            get_player_snapshot
        ])
        .run(tauri::generate_context!())
        .expect("error while running LiveTheMusic desktop shell");
}
