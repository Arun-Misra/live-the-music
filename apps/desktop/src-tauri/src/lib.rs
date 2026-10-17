use livethemusic_audio_engine::{
    AudioBackend, EngineError, LocalTrackRequest, NativeAudioBackend, OutputMode,
};
use livethemusic_player_core::{
    PlaybackCoordinator, PlaybackError, PlaybackSnapshot, PlaybackState, TrackMetadata,
};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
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
    seek_available: bool,
    volume_control_available: bool,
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
        input_kind: "local_and_cached_remote_file",
        output_policies,
        pause_resume_available: true,
        position_reporting_available: true,
        seek_available: true,
        volume_control_available: true,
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LocalLibraryTrack {
    path: String,
    title: String,
    artist: String,
    album: Option<String>,
    codec: String,
    sample_rate_hz: Option<u32>,
    channels: Option<u16>,
    bits_per_sample: Option<u32>,
    duration_ms: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LocalLibraryScan {
    root_path: String,
    tracks: Vec<LocalLibraryTrack>,
    scanned_files: usize,
    skipped_files: usize,
    truncated: bool,
}

const MAX_LOCAL_LIBRARY_TRACKS: usize = 2_000;

fn is_supported_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "flac" | "m4a" | "mp3" | "mp4" | "ogg" | "opus" | "aac" | "wav"
            )
        })
        .unwrap_or(false)
}

fn scan_directory(
    directory: &Path,
    depth: usize,
    tracks: &mut Vec<LocalLibraryTrack>,
    scanned_files: &mut usize,
    skipped_files: &mut usize,
) -> Result<(), String> {
    if tracks.len() >= MAX_LOCAL_LIBRARY_TRACKS || depth > 32 {
        return Ok(());
    }

    let entries = fs::read_dir(directory).map_err(|error| {
        format!(
            "could not read library folder {}: {error}",
            directory.display()
        )
    })?;
    for entry in entries {
        if tracks.len() >= MAX_LOCAL_LIBRARY_TRACKS {
            break;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                *skipped_files += 1;
                continue;
            }
        };
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => {
                *skipped_files += 1;
                continue;
            }
        };
        let path = entry.path();
        if file_type.is_dir() {
            scan_directory(&path, depth + 1, tracks, scanned_files, skipped_files)?;
        } else if file_type.is_file() && is_supported_audio_file(&path) {
            *scanned_files += 1;
            match livethemusic_audio_engine::probe_local_file(&path) {
                Ok(metadata) => {
                    let title = path
                        .file_stem()
                        .and_then(|name| name.to_str())
                        .filter(|name| !name.trim().is_empty())
                        .unwrap_or("Local audio file")
                        .to_string();
                    tracks.push(LocalLibraryTrack {
                        path: path.to_string_lossy().into_owned(),
                        title,
                        artist: "Local file".to_string(),
                        album: None,
                        codec: metadata.codec,
                        sample_rate_hz: metadata.sample_rate_hz,
                        channels: metadata.channels,
                        bits_per_sample: metadata.bits_per_sample,
                        duration_ms: metadata.duration_ms,
                    });
                }
                Err(_) => *skipped_files += 1,
            }
        }
    }
    Ok(())
}

#[tauri::command]
fn scan_local_library(root_path: String) -> Result<LocalLibraryScan, String> {
    let root = PathBuf::from(&root_path);
    let metadata = fs::metadata(&root).map_err(|error| {
        format!(
            "could not inspect library folder {}: {error}",
            root.display()
        )
    })?;
    if !metadata.is_dir() {
        return Err("The library path must be a folder.".to_string());
    }

    let mut tracks = Vec::new();
    let mut scanned_files = 0;
    let mut skipped_files = 0;
    scan_directory(
        &root,
        0,
        &mut tracks,
        &mut scanned_files,
        &mut skipped_files,
    )?;
    Ok(LocalLibraryScan {
        root_path: root.to_string_lossy().into_owned(),
        truncated: tracks.len() >= MAX_LOCAL_LIBRARY_TRACKS,
        tracks,
        scanned_files,
        skipped_files,
    })
}

#[tauri::command]
fn pick_local_file() -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        pick_windows_local_file()
    }
    #[cfg(not(windows))]
    {
        Err("The native local-file picker is currently implemented for Windows only.".to_string())
    }
}

#[cfg(windows)]
fn pick_windows_local_file() -> Result<Option<String>, String> {
    use std::mem::size_of;
    use windows::{
        core::{PCWSTR, PWSTR},
        Win32::{
            Foundation::{HINSTANCE, HWND},
            UI::Controls::Dialogs::{
                CommDlgExtendedError, GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR,
                OFN_PATHMUSTEXIST, OPENFILENAMEW,
            },
        },
    };

    let filter: Vec<u16> =
        "Audio Files\0*.flac;*.m4a;*.mp3;*.mp4;*.ogg;*.opus;*.aac;*.wav\0All Files\0*.*\0\0"
            .encode_utf16()
            .collect();
    let title: Vec<u16> = "Choose a music file\0".encode_utf16().collect();
    let mut file_buffer = vec![0_u16; 32_768];

    let mut dialog = OPENFILENAMEW::default();
    dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = HWND::default();
    dialog.hInstance = HINSTANCE::default();
    dialog.lpstrFilter = PCWSTR(filter.as_ptr());
    dialog.nFilterIndex = 1;
    dialog.lpstrFile = PWSTR(file_buffer.as_mut_ptr());
    dialog.nMaxFile = file_buffer.len() as u32;
    dialog.lpstrTitle = PCWSTR(title.as_ptr());
    dialog.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    if !unsafe { GetOpenFileNameW(&mut dialog) }.as_bool() {
        let error = unsafe { CommDlgExtendedError() };
        if error.0 != 0 {
            return Err(format!(
                "Windows file picker failed (common dialog error 0x{:08X}).",
                error.0
            ));
        }
        return Ok(None);
    }

    let end = file_buffer
        .iter()
        .position(|character| *character == 0)
        .ok_or_else(|| "Windows file picker returned an unterminated path.".to_string())?;
    if end == 0 {
        return Ok(None);
    }
    Ok(Some(String::from_utf16_lossy(&file_buffer[..end])))
}

#[tauri::command]
fn search_youtube_music(
    query: String,
) -> Result<Vec<livethemusic_extractor::YouTubeSearchResult>, String> {
    livethemusic_extractor::search_youtube_music(&query).map_err(|error| error.to_string())
}

#[tauri::command]
fn cancel_youtube_search() {
    livethemusic_extractor::cancel_search();
}

#[tauri::command]
fn check_lossless_addon(
    base_url: String,
    signing_key: Option<String>,
) -> Result<livethemusic_extractor::addon::AddonHealth, String> {
    let client = livethemusic_extractor::addon_client::AddonClient::new(&base_url, signing_key)
        .map_err(|error| error.to_string())?;
    Ok(client.health())
}

fn parse_addon_quality(
    value: Option<String>,
) -> Result<livethemusic_extractor::addon::AddonQuality, String> {
    use livethemusic_extractor::addon::AddonQuality;
    match value.as_deref().unwrap_or("24-192") {
        "dolby-atmos" => Ok(AddonQuality::DolbyAtmos),
        "24-192" => Ok(AddonQuality::Pcm24_192),
        "24-96" => Ok(AddonQuality::Pcm24_96),
        "24-48" => Ok(AddonQuality::Pcm24_48),
        "24-44.1" => Ok(AddonQuality::Pcm24_44_1),
        "16-44.1" => Ok(AddonQuality::Pcm16_44_1),
        "mp3-320" => Ok(AddonQuality::Mp3_320),
        "data-saver" => Ok(AddonQuality::DataSaver),
        "youtube-only" => Ok(AddonQuality::YoutubeOnly),
        _ => Err("Unsupported add-on quality option.".to_owned()),
    }
}

#[tauri::command]
fn search_lossless_addon(
    base_url: String,
    signing_key: Option<String>,
    query: String,
    quality: Option<String>,
    atmos: Option<bool>,
) -> Result<Vec<livethemusic_extractor::addon::AddonTrack>, String> {
    let quality = parse_addon_quality(quality)?;
    let client = livethemusic_extractor::addon_client::AddonClient::new(&base_url, signing_key)
        .map_err(|error| error.to_string())?;
    client
        .search(&query, quality, atmos.unwrap_or(false))
        .map_err(|error| error.to_string())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AddonRequestHeader {
    name: String,
    value: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AddonResolvedStream {
    stream: livethemusic_extractor::addon::AddonStream,
    request_headers: Vec<AddonRequestHeader>,
}

#[tauri::command]
fn resolve_lossless_addon_stream(
    base_url: String,
    signing_key: Option<String>,
    track_id: String,
    quality: Option<String>,
    atmos: Option<bool>,
) -> Result<AddonResolvedStream, String> {
    let quality = parse_addon_quality(quality)?;
    let client = livethemusic_extractor::addon_client::AddonClient::new(&base_url, signing_key)
        .map_err(|error| error.to_string())?;
    let stream = client
        .stream(&track_id, quality, atmos.unwrap_or(false))
        .map_err(|error| error.to_string())?;
    let request_headers = match stream
        .url
        .as_deref()
        .filter(|url| url.starts_with("http://") || url.starts_with("https://"))
    {
        Some(url) => client
            .media_headers(url, livethemusic_extractor::addon::AddonIntent::Stream)
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(|(name, value)| AddonRequestHeader { name, value })
            .collect(),
        None => Vec::new(),
    };
    Ok(AddonResolvedStream {
        stream,
        request_headers,
    })
}

fn addon_codec_family(codec: &str) -> Option<&'static str> {
    let codec = codec.to_ascii_lowercase();
    if codec.contains("flac") {
        Some("FLAC")
    } else if codec.contains("mp3") || codec.contains("mpeg") {
        Some("MP3")
    } else if codec.contains("opus") {
        Some("Opus")
    } else if codec.contains("vorbis") {
        Some("Vorbis")
    } else if codec.contains("aac") {
        Some("AAC")
    } else if codec.contains("alac") {
        Some("ALAC")
    } else if codec.contains("pcm") {
        Some("PCM")
    } else {
        None
    }
}

fn addon_playback_extension(codec: &str) -> &'static str {
    match addon_codec_family(codec) {
        Some("FLAC") => "flac",
        Some("MP3") => "mp3",
        Some("Opus" | "Vorbis") => "ogg",
        Some("AAC" | "ALAC") => "m4a",
        Some("PCM") => "wav",
        _ => {
            // Never trust the remote URL suffix for unknown codecs. Symphonia can still probe
            // the media contents, and this extension keeps playback on the generic decoder path.
            "media"
        }
    }
}

/// Resolves one add-on track, downloads a progressive stream to a bounded temporary cache,
/// then starts the existing native WASAPI/Symphonia engine. The blocking network work runs
/// on Tauri's blocking pool, never on the audio render thread.
#[tauri::command]
async fn play_lossless_addon(
    base_url: String,
    signing_key: Option<String>,
    track_id: String,
    title: String,
    artist: String,
    album: Option<String>,
    duration_ms: Option<u64>,
    quality: Option<String>,
    atmos: Option<bool>,
    coordinator: State<'_, Arc<Mutex<PlaybackCoordinator>>>,
    backend: State<'_, Mutex<NativeAudioBackend>>,
) -> Result<PlaybackSnapshot, String> {
    {
        let backend = backend
            .lock()
            .map_err(|_| "Native audio backend is unavailable.".to_owned())?;
        if backend.is_busy() {
            return Err("Stop the current track before starting a new one.".to_owned());
        }
    }

    let playback_track_id = track_id.clone();
    let (mut downloaded_path, declared_stream) =
        tauri::async_runtime::spawn_blocking(move || {
        use livethemusic_extractor::addon::AddonIntent;
        let quality = parse_addon_quality(quality)?;
        let client = livethemusic_extractor::addon_client::AddonClient::new(&base_url, signing_key)
            .map_err(|error| error.to_string())?;
        let stream = client
            .stream(&track_id, quality, atmos.unwrap_or(false))
            .map_err(|error| error.to_string())?;
        if stream.encrypted.unwrap_or(false) {
            return Err("The add-on returned an encrypted stream; native playback cannot decode it.".to_owned());
        }
        let media_url = stream
            .data_url
            .as_deref()
            .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
            .or_else(|| stream.url.as_deref().filter(|url| url.starts_with("https://") || url.starts_with("http://")))
            .ok_or_else(|| {
                if stream.data_url.as_deref().is_some_and(|value| value.starts_with("data:application/dash+xml"))
                    || stream.manifest_xml.is_some()
                    || stream.manifest.is_some()
                {
                    "This track is available as a DASH manifest. DASH segment materialization is the next playback milestone; progressive streams are supported first.".to_owned()
                } else {
                    "The add-on did not return a playable HTTP(S) media URL.".to_owned()
                }
            })?;
        let format = stream.format.as_deref().or(stream.codec.as_deref());
        client
            .download_media(media_url, format, AddonIntent::Stream)
            .map(|path| (path, stream))
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("Add-on download worker failed: {error}"))??;

    let declared_codec = declared_stream
        .codec
        .as_deref()
        .or(declared_stream.format.as_deref())
        .unwrap_or("unknown codec");
    let probed = match livethemusic_audio_engine::probe_local_file(&downloaded_path) {
        Ok(metadata) => metadata,
        Err(error) => {
            let _ = fs::remove_file(&downloaded_path);
            return Err(format!(
                "The add-on declared {declared_codec}, but its downloaded media could not be decoded: {error}"
            ));
        }
    };

    if let (Some(declared), Some(actual)) = (
        addon_codec_family(declared_codec),
        addon_codec_family(&probed.codec),
    ) {
        if declared != actual {
            let _ = fs::remove_file(&downloaded_path);
            return Err(format!(
                "Add-on media mismatch: the server declared {declared}, but the downloaded file is {actual}. Refusing to play the wrong format as the selected quality."
            ));
        }
    }

    // The media URL extension is only a hint. After verifying the declared codec against
    // Symphonia's probe, use the detected codec to select the native decoder path.
    let playback_path = downloaded_path.with_extension(addon_playback_extension(&probed.codec));
    if playback_path != downloaded_path {
        if let Err(error) = fs::rename(&downloaded_path, &playback_path) {
            let _ = fs::remove_file(&downloaded_path);
            return Err(format!(
                "Could not prepare the downloaded {} stream for playback: {error}",
                probed.codec
            ));
        }
        downloaded_path = playback_path;
    }
    let path_string = downloaded_path.to_string_lossy().into_owned();

    let mut backend = backend
        .lock()
        .map_err(|_| "Native audio backend is unavailable.".to_owned())?;
    if backend.is_busy() {
        return Err(
            "Another playback session started while the add-on stream was downloading. Try again."
                .to_owned(),
        );
    }
    let mut coordinator = coordinator
        .lock()
        .map_err(|_| "Playback coordinator state is unavailable.".to_owned())?;
    let session_id = coordinator.begin_resolution(TrackMetadata {
        id: format!("addon:{playback_track_id}"),
        title,
        artist,
        album,
        duration_ms: probed.duration_ms.or(duration_ms),
    });
    let request = LocalTrackRequest {
        session_id,
        path: downloaded_path,
        endpoint_id: None,
        output_mode: OutputMode::PreferExclusive,
        start_position_ms: 0,
    };
    if let Err(error) = backend.play(request) {
        let _ = coordinator.fail(
            session_id,
            PlaybackError {
                code: "addon_play_request_rejected".into(),
                stage: "play_request".into(),
                message: error.to_string(),
            },
        );
        let _ = fs::remove_file(&path_string);
        return Err(error.to_string());
    }
    Ok(coordinator.snapshot())
}

#[tauri::command]
fn set_playback_volume(percent: u8) -> Result<(), String> {
    if percent > 100 {
        return Err("Playback volume must be between 0 and 100.".to_owned());
    }
    livethemusic_audio_engine::set_playback_volume_percent(percent);
    Ok(())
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
        start_position_ms: 0,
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
fn seek_playback(
    session_id: u64,
    position_ms: u64,
    coordinator: State<'_, Arc<Mutex<PlaybackCoordinator>>>,
    backend: State<'_, Mutex<NativeAudioBackend>>,
) -> Result<(), String> {
    // Match play/stop lock ordering: backend first, then coordinator.
    let mut backend = backend
        .lock()
        .map_err(|_| "Native audio backend is unavailable.".to_owned())?;
    let mut coordinator = coordinator
        .lock()
        .map_err(|_| "Playback coordinator state is unavailable.".to_owned())?;
    let current = coordinator.snapshot();
    if current.session_id != session_id {
        return Err(format!(
            "seek session {session_id} does not match current session {}",
            current.session_id
        ));
    }
    if !matches!(
        current.state,
        PlaybackState::Playing | PlaybackState::Paused
    ) {
        return Err(format!("cannot seek while playback is {:?}", current.state));
    }
    let original_position_ms = current.position_ms;
    let target_ms = current.duration_ms.map_or(position_ms, |duration| {
        if duration == 0 {
            0
        } else {
            position_ms.min(duration.saturating_sub(1))
        }
    });
    let was_paused = current.state == PlaybackState::Paused;
    coordinator
        .update_position(session_id, target_ms)
        .map_err(|error| error.to_string())?;
    coordinator
        .transition(session_id, PlaybackState::Seeking)
        .map_err(|error| error.to_string())?;

    if let Err(error) = backend.seek(session_id, target_ms) {
        let fallback = if was_paused {
            PlaybackState::Paused
        } else {
            PlaybackState::Playing
        };
        let _ = coordinator.transition(session_id, fallback);
        let _ = coordinator.update_position(session_id, original_position_ms);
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
            set_playback_volume,
            search_youtube_music,
            cancel_youtube_search,
            check_lossless_addon,
            search_lossless_addon,
            resolve_lossless_addon_stream,
            play_lossless_addon,
            probe_local_file,
            pick_local_file,
            scan_local_library,
            play_local_file,
            pause_playback,
            resume_playback,
            seek_playback,
            stop_playback
        ])
        .run(tauri::generate_context!())
        .expect("error while running LiveTheMusic desktop shell");
}

#[cfg(test)]
mod tests {
    use super::{addon_codec_family, addon_playback_extension, is_supported_audio_file};
    use std::path::Path;

    #[test]
    fn addon_playback_routes_using_the_probed_codec_not_the_remote_suffix() {
        assert_eq!(addon_playback_extension("FLAC"), "flac");
        assert_eq!(addon_playback_extension("Flac"), "flac");
        assert_eq!(addon_playback_extension("MP3"), "mp3");
        assert_eq!(addon_playback_extension("AAC"), "m4a");
        assert_eq!(addon_playback_extension("OPUS"), "ogg");
        assert_eq!(addon_playback_extension("VORBIS"), "ogg");
    }

    #[test]
    fn addon_codec_families_detect_mismatched_remote_metadata() {
        assert_eq!(addon_codec_family("flac"), Some("FLAC"));
        assert_eq!(addon_codec_family("audio/mpeg"), Some("MP3"));
        assert_eq!(addon_codec_family("MpegLayer3"), Some("MP3"));
        assert_eq!(addon_codec_family("Aac"), Some("AAC"));
        assert_eq!(addon_codec_family("unknown"), None);
        assert_ne!(addon_codec_family("flac"), addon_codec_family("MpegLayer3"));
    }

    #[test]
    fn supported_audio_extensions_are_case_insensitive() {
        for path in [
            "track.flac",
            "track.FLAC",
            "track.m4a",
            "track.mp3",
            "track.mp4",
            "track.ogg",
            "track.opus",
            "track.aac",
            "track.wav",
        ] {
            assert!(is_supported_audio_file(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn unsupported_extensions_are_ignored() {
        for path in [
            "cover.jpg",
            "playlist.m3u",
            "notes.txt",
            "track.exe",
            "no-extension",
        ] {
            assert!(!is_supported_audio_file(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn library_scan_returns_real_fixture_metadata() {
        let fixture_dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../audio-poc/test-assets");
        let result = super::scan_local_library(fixture_dir.to_string_lossy().into_owned())
            .expect("audio fixture directory should scan");
        let track = result
            .tracks
            .iter()
            .find(|track| track.path.ends_with("stereo-192k-s24.flac"))
            .expect("known stereo FLAC fixture should be discovered");
        assert_eq!(track.sample_rate_hz, Some(192_000));
        assert_eq!(track.channels, Some(2));
        assert_eq!(track.bits_per_sample, Some(24));
        assert_eq!(track.duration_ms, Some(2_000));
    }
}
