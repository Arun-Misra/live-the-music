use livethemusic_audio_engine::{
    AudioBackend, EngineError, LocalTrackRequest, NativeAudioBackend, OutputMode,
};
use livethemusic_player_core::{
    PlaybackCoordinator, PlaybackError, PlaybackSnapshot, PlaybackState, TrackMetadata,
};
use serde::Serialize;
use std::{
    path::Path,
    sync::{Arc, Mutex},
    thread,
};
use tauri::{Manager, State};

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
    pause_resume_available: bool,
    position_reporting_available: bool,
}

#[tauri::command]
fn get_desktop_status() -> DesktopStatus {
    DesktopStatus {
        product_name: "LiveTheMusic",
        app_version: env!("CARGO_PKG_VERSION"),
        integration_stage: "native_audio_backend",
        audio_engine: "wasapi_symphonia_local_file_backend",
        playback_available: true,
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
        backend_connected: true,
        playback_available: true,
        input_kind: "local_file",
        output_policies,
        pause_resume_available: true,
        position_reporting_available: true,
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LocalFileMetadata {
    codec: String,
    sample_rate_hz: Option<u32>,
    channels: Option<u16>,
    bits_per_sample: Option<u32>,
    duration_ms: Option<u64>,
}

#[tauri::command]
fn probe_local_file(path: String) -> Result<LocalFileMetadata, String> {
    let metadata = livethemusic_audio_engine::probe_local_file(Path::new(&path))?;
    Ok(LocalFileMetadata {
        codec: metadata.codec,
        sample_rate_hz: metadata.sample_rate_hz,
        channels: metadata.channels,
        bits_per_sample: metadata.bits_per_sample,
        duration_ms: metadata.duration_ms,
    })
}

#[tauri::command]
fn get_player_snapshot(
    coordinator: State<'_, Arc<Mutex<PlaybackCoordinator>>>,
) -> Result<PlaybackSnapshot, String> {
    coordinator
        .lock()
        .map(|core| core.snapshot())
        .map_err(|_| "Playback coordinator state is unavailable.".to_owned())
}

/// Starts playback from a local file path. Metadata is supplied by the caller until the
/// library scanner and native file picker are connected.
#[tauri::command]
fn play_local_file(
    path: String,
    title: String,
    artist: String,
    album: Option<String>,
    duration_ms: Option<u64>,
    endpoint_id: Option<String>,
    output_mode: Option<String>,
    coordinator: State<'_, Arc<Mutex<PlaybackCoordinator>>>,
    backend: State<'_, Mutex<NativeAudioBackend>>,
) -> Result<PlaybackSnapshot, String> {
    let mut backend = backend
        .lock()
        .map_err(|_| "Native audio backend is unavailable.".to_owned())?;
    if backend.is_busy() {
        return Err("A native playback session is already active or stopping.".to_owned());
    }

    let mut coordinator = coordinator
        .lock()
        .map_err(|_| "Playback coordinator state is unavailable.".to_owned())?;
    let session_id = coordinator.begin_resolution(TrackMetadata {
        id: path.clone(),
        title,
        artist,
        album,
        duration_ms,
    });
    let request = LocalTrackRequest {
        session_id,
        path: path.into(),
        endpoint_id,
        output_mode: match output_mode.as_deref() {
            Some("explicit_shared") => OutputMode::ExplicitShared,
            _ => OutputMode::PreferExclusive,
        },
    };

    if let Err(error) = backend.play(request) {
        let _ = coordinator.fail(
            session_id,
            PlaybackError {
                code: "play_request_rejected".into(),
                stage: "play_request".into(),
                message: error.to_string(),
            },
        );
        return Err(error.to_string());
    }
    Ok(coordinator.snapshot())
}

#[tauri::command]
fn stop_playback(
    session_id: u64,
    coordinator: State<'_, Arc<Mutex<PlaybackCoordinator>>>,
    backend: State<'_, Mutex<NativeAudioBackend>>,
) -> Result<(), String> {
    let mut backend = backend
        .lock()
        .map_err(|_| "Native audio backend is unavailable.".to_owned())?;
    let mut coordinator = coordinator
        .lock()
        .map_err(|_| "Playback coordinator state is unavailable.".to_owned())?;
    coordinator
        .transition(session_id, PlaybackState::Stopping)
        .map_err(|error| error.to_string())?;
    if let Err(error) = backend.stop(session_id) {
        let _ = coordinator.fail(
            session_id,
            PlaybackError {
                code: "stop_request_failed".into(),
                stage: "stop_request".into(),
                message: error.to_string(),
            },
        );
        return Err(error.to_string());
    }
    Ok(())
}

#[tauri::command]
fn pause_playback(
    session_id: u64,
    backend: State<'_, Mutex<NativeAudioBackend>>,
) -> Result<(), String> {
    backend
        .lock()
        .map_err(|_| "Native audio backend is unavailable.".to_owned())?
        .pause(session_id)
        .map_err(|error: EngineError| error.to_string())
}

#[tauri::command]
fn resume_playback(
    session_id: u64,
    backend: State<'_, Mutex<NativeAudioBackend>>,
) -> Result<(), String> {
    backend
        .lock()
        .map_err(|_| "Native audio backend is unavailable.".to_owned())?
        .resume(session_id)
        .map_err(|error: EngineError| error.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let coordinator = Arc::new(Mutex::new(PlaybackCoordinator::default()));
            let mut backend = NativeAudioBackend::new();
            let events = backend
                .take_event_receiver()
                .expect("native backend event receiver is available once");
            let event_coordinator = Arc::clone(&coordinator);
            thread::Builder::new()
                .name("playback-state-events".into())
                .spawn(move || {
                    while let Ok(event) = events.recv() {
                        if let Ok(mut coordinator) = event_coordinator.lock() {
                            let _ = coordinator.apply_engine_event(event);
                        }
                    }
                })?;

            app.manage(coordinator);
            app.manage(Mutex::new(backend));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_desktop_status,
            get_audio_engine_status,
            get_player_snapshot,
            probe_local_file,
            play_local_file,
            pause_playback,
            resume_playback,
            stop_playback
        ])
        .run(tauri::generate_context!())
        .expect("error while running LiveTheMusic desktop shell");
}
