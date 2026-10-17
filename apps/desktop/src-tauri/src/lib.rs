use livethemusic_audio_engine::OutputMode;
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AudioEngineStatus {
    contract_version: u32,
    backend_connected: bool,
    playback_available: bool,
    input_kind: &'static str,
    output_policies: Vec<&'static str>,
}

#[tauri::command]
fn get_desktop_status() -> DesktopStatus {
    DesktopStatus {
        product_name: "LiveTheMusic",
        app_version: env!("CARGO_PKG_VERSION"),
        integration_stage: "audio_engine_contract",
        audio_engine: "contract_defined_backend_not_connected",
        playback_available: false,
    }
}

#[tauri::command]
fn get_audio_engine_status() -> AudioEngineStatus {
    let output_policies = [OutputMode::PreferExclusive, OutputMode::ExplicitShared]
        .iter()
        .map(|mode| match mode {
            OutputMode::PreferExclusive => "prefer_exclusive",
            OutputMode::ExplicitShared => "explicit_shared",
        })
        .collect();

    AudioEngineStatus {
        contract_version: 1,
        backend_connected: false,
        playback_available: false,
        input_kind: "local_file",
        output_policies,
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
            get_audio_engine_status,
            get_player_snapshot
        ])
        .run(tauri::generate_context!())
        .expect("error while running LiveTheMusic desktop shell");
}
