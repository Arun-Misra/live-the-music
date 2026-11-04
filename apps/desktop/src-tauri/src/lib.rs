use livethemusic_audio_engine::{
    AudioBackend, EngineError, LocalTrackRequest, NativeAudioBackend, OutputMode,
};
use livethemusic_player_core::{
    PlaybackCoordinator, PlaybackError, PlaybackSnapshot, PlaybackState, TrackMetadata,
};
use serde::Serialize;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    thread,
};
use tauri::{Manager, State};

static ACTIVE_MEDIA_PATH: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

fn remember_active_media_path(path: PathBuf) {
    if let Ok(mut active) = ACTIVE_MEDIA_PATH.get_or_init(|| Mutex::new(None)).lock() {
        *active = Some(path);
    }
}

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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AudioDetails {
    codec: String,
    bitrate_kbps: Option<u64>,
    sample_rate_hz: Option<u32>,
    bit_depth: Option<u32>,
    channels: Option<u16>,
    duration_ms: Option<u64>,
    file_size_bytes: u64,
    output_device_name: String,
    output_device_id: String,
    output_device_format: String,
    shared_mix_format: String,
    max_exclusive_sample_rate_hz: Option<u32>,
    max_exclusive_bit_depth: Option<u16>,
    supported_exclusive_rates: Vec<u32>,
}

#[tauri::command]
async fn get_audio_details() -> Result<AudioDetails, String> {
    let path = ACTIVE_MEDIA_PATH
        .get()
        .and_then(|slot| slot.lock().ok().and_then(|path| path.clone()))
        .ok_or_else(|| "No native audio track is currently selected.".to_owned())?;
    tauri::async_runtime::spawn_blocking(move || {
        let metadata = livethemusic_audio_engine::probe_local_file(&path)?;
        let file_size_bytes = fs::metadata(&path)
            .map_err(|error| format!("Could not read audio file size: {error}"))?
            .len();
        let bitrate_kbps = metadata
            .duration_ms
            .filter(|duration| *duration > 0)
            .map(|duration| file_size_bytes.saturating_mul(8) / duration);
        let output = livethemusic_audio_engine::probe_default_output_capabilities()?;
        Ok(AudioDetails {
            codec: metadata.codec,
            bitrate_kbps,
            sample_rate_hz: metadata.sample_rate_hz,
            bit_depth: metadata.bits_per_sample,
            channels: metadata.channels,
            duration_ms: metadata.duration_ms,
            file_size_bytes,
            output_device_name: output.device_name,
            output_device_id: output.device_id,
            output_device_format: output.device_format,
            shared_mix_format: output.shared_mix_format,
            max_exclusive_sample_rate_hz: output.max_exclusive_sample_rate_hz,
            max_exclusive_bit_depth: output.max_exclusive_bit_depth,
            supported_exclusive_rates: output.supported_exclusive_rates,
        })
    })
    .await
    .map_err(|error| format!("Audio details worker failed: {error}"))?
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
fn search_youtube_music_for_playback(
    query: String,
) -> Result<Vec<livethemusic_extractor::YouTubeSearchResult>, String> {
    livethemusic_extractor::search_youtube_music_for_playback(&query)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn cancel_youtube_search() {
    livethemusic_extractor::cancel_search();
}

/// Native YouTube fallback for tracks without a usable add-on master.
/// This path intentionally accepts only direct audio URLs; it never treats a ciphered
/// signatureCipher field as a playable URL.
#[tauri::command]
async fn play_youtube_music(
    video_id: String,
    title: String,
    artist: String,
    album: Option<String>,
    duration_ms: Option<u64>,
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
    livethemusic_extractor::addon_dash::stop_progressive_dash();
    let playback_video_id = video_id.clone();
    let (mut downloaded_path, stream, cache_key, cache_hit) = tauri::async_runtime::spawn_blocking(move || {
        use std::sync::atomic::AtomicU64;
        let cache_key = format!("youtube|{video_id}|direct-audio");
        if let Some(cached) = livethemusic_extractor::addon_cache::lookup(&cache_key) {
            return Ok((cached, None, cache_key, true));
        }
        let stream = livethemusic_extractor::resolve_youtube_audio_stream(&video_id)
            .map_err(|error| error.to_string())?;
        let extension = if stream.mime_type.to_ascii_lowercase().contains("webm") { "webm" }
            else if stream.mime_type.to_ascii_lowercase().contains("mp4") { "m4a" }
            else { "media" };
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "System clock is before UNIX epoch.".to_owned())?.as_nanos();
        let output = std::env::temp_dir().join("LiveTheMusic").join("youtube-cache")
            .join(format!("youtube-{nonce}.{extension}"));
        let headers = vec![
            ("User-Agent".to_owned(), "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/142.0.0.0 Safari/537.36".to_owned()),
            ("Accept".to_owned(), "*/*".to_owned()),
            ("Referer".to_owned(), "https://music.youtube.com/".to_owned()),
        ];
        let generation = AtomicU64::new(0);
        livethemusic_extractor::addon_download::download_to_file(
            &stream.url, &headers, &output, 0, &generation,
        ).map_err(|error| error.to_string())?;
        Ok::<_, String>((output, Some(stream), cache_key, false))
    }).await.map_err(|error| format!("YouTube download worker failed: {error}"))??;

    let probed = match livethemusic_audio_engine::probe_local_file(&downloaded_path) {
        Ok(metadata) => metadata,
        Err(error) => {
            let _ = fs::remove_file(&downloaded_path);
            return Err(format!(
                "YouTube returned audio that the native decoder could not read: {error}"
            ));
        }
    };
    if !cache_hit {
        let container_extension = downloaded_path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("media");
        downloaded_path = livethemusic_extractor::addon_cache::store_verified(
            &cache_key,
            &downloaded_path,
            container_extension,
        )
        .map_err(|error| format!("Verified YouTube media could not be cached: {error}"))?;
    }
    let mut backend = backend
        .lock()
        .map_err(|_| "Native audio backend is unavailable.".to_owned())?;
    if backend.is_busy() {
        return Err(
            "Another playback session started while YouTube audio was resolving. Try again."
                .to_owned(),
        );
    }
    let mut coordinator = coordinator
        .lock()
        .map_err(|_| "Playback coordinator state is unavailable.".to_owned())?;
    let session_id = coordinator.begin_resolution(TrackMetadata {
        id: format!("youtube:{}", playback_video_id),
        title,
        artist,
        album,
        duration_ms: probed.duration_ms.or(duration_ms),
    });
    append_playback_diagnostic(
        "addon-audio",
        &format!(
            "queueing session={} path={} output_mode=PreferExclusive",
            session_id,
            downloaded_path.display()
        ),
    );
    remember_active_media_path(downloaded_path.clone());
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
                code: "youtube_play_request_rejected".into(),
                stage: "play_request".into(),
                message: error.to_string(),
            },
        );
        return Err(error.to_string());
    }
    let _ = stream;
    Ok(coordinator.snapshot())
}

#[tauri::command]
async fn check_lossless_addon(
    base_url: String,
    signing_key: Option<String>,
) -> Result<livethemusic_extractor::addon::AddonHealth, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let client = livethemusic_extractor::addon_client::AddonClient::new(&base_url, signing_key)
            .map_err(|error| error.to_string())?;
        Ok(client.health())
    })
    .await
    .map_err(|error| format!("Add-on health-check worker failed: {error}"))?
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
async fn search_lossless_addon(
    base_url: String,
    signing_key: Option<String>,
    query: String,
    quality: Option<String>,
    atmos: Option<bool>,
) -> Result<Vec<livethemusic_extractor::addon::AddonTrack>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let quality = parse_addon_quality(quality)?;
        let client = livethemusic_extractor::addon_client::AddonClient::new(&base_url, signing_key)
            .map_err(|error| error.to_string())?;
        client
            .search(&query, quality, atmos.unwrap_or(false))
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("Add-on search worker failed: {error}"))?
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
async fn resolve_lossless_addon_stream(
    base_url: String,
    signing_key: Option<String>,
    track_id: String,
    quality: Option<String>,
    atmos: Option<bool>,
) -> Result<AddonResolvedStream, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use livethemusic_extractor::addon::AddonQuality;

        let quality = parse_addon_quality(quality)?;
        if quality == AddonQuality::YoutubeOnly {
            return Err("YouTube-only quality skips the lossless add-on.".to_owned());
        }
        let client = livethemusic_extractor::addon_client::AddonClient::new(&base_url, signing_key)
            .map_err(|error| error.to_string())?;
        let prefer_atmos = atmos.unwrap_or(false) || quality == AddonQuality::DolbyAtmos;
        let initial_tier = addon_initial_stream_tier(quality);
        let mut last_unusable = None;

        // Match LosslessResolver.resolveFromAddon: keep asking the quality ladder only
        // when a response is unusable. A valid downgraded stream is accepted immediately.
        for tier in addon_stream_tier_ladder(initial_tier, prefer_atmos) {
            let tier_atmos = tier == AddonQuality::DolbyAtmos;
            let stream = match client.stream(&track_id, tier, tier_atmos) {
                Ok(stream) => stream,
                Err(error) => {
                    last_unusable = Some(format!(
                        "{} tier failed: {error}",
                        tier.as_stream_query_value()
                    ));
                    continue;
                }
            };

            if stream.encrypted.unwrap_or(false) {
                last_unusable = Some(
                    "The add-on returned an encrypted stream; native playback cannot decode it."
                        .to_owned(),
                );
                continue;
            }
            if addon_stream_is_decoy(&stream) {
                last_unusable = Some(
                    "The add-on returned a known decoy media URL; refusing to use it.".to_owned(),
                );
                continue;
            }
            if !addon_stream_matches_tier(&stream, tier_atmos) {
                last_unusable = Some(format!(
                    "The add-on returned Atmos audio for the stereo {} tier.",
                    tier.as_stream_query_value()
                ));
                continue;
            }
            if !addon_stream_has_locator(&stream) {
                last_unusable = Some(format!(
                    "The add-on returned no playable URL or DASH manifest at the {} tier.",
                    tier.as_stream_query_value()
                ));
                continue;
            }

            let media_url = stream
                .data_url
                .as_deref()
                .filter(|value| value.starts_with("http://") || value.starts_with("https://"))
                .or_else(|| {
                    stream.url.as_deref().filter(|value| {
                        value.starts_with("http://") || value.starts_with("https://")
                    })
                })
                .or_else(|| {
                    stream.manifest.as_deref().filter(|value| {
                        value.starts_with("http://") || value.starts_with("https://")
                    })
                });
            let request_headers = match media_url {
                Some(url) => client
                    .media_headers(url, livethemusic_extractor::addon::AddonIntent::Stream)
                    .map_err(|error| error.to_string())?
                    .into_iter()
                    .map(|(name, value)| AddonRequestHeader { name, value })
                    .collect(),
                None => Vec::new(),
            };
            return Ok(AddonResolvedStream {
                stream,
                request_headers,
            });
        }

        Err(last_unusable.unwrap_or_else(|| {
            "The add-on did not return a usable stream at any supported quality tier.".to_owned()
        }))
    })
    .await
    .map_err(|error| format!("Add-on stream-resolution worker failed: {error}"))?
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
    } else if codec.contains("eac3")
        || codec.contains("ec-3")
        || codec.contains("e-ac-3")
        || codec.contains("dolby atmos")
        || codec.contains("dolby digital plus")
    {
        Some("E-AC-3")
    } else if codec.contains("ac-3") || codec == "ac3" {
        Some("AC-3")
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

fn addon_declared_codec(stream: &livethemusic_extractor::addon::AddonStream) -> Option<&str> {
    [stream.codec.as_deref(), stream.format.as_deref()]
        .into_iter()
        .flatten()
        .find(|value| addon_codec_family(value).is_some())
}

fn addon_playback_extension(codec: &str) -> &'static str {
    match addon_codec_family(codec) {
        Some("FLAC") => "flac",
        Some("MP3") => "mp3",
        Some("Opus" | "Vorbis") => "ogg",
        Some("AAC" | "ALAC") => "m4a",
        Some("E-AC-3") => "eac3",
        Some("AC-3") => "ac3",
        Some("PCM") => "wav",
        _ => {
            // Never trust the remote URL suffix for unknown codecs. Symphonia can still probe
            // the media contents, and this extension keeps playback on the generic decoder path.
            "media"
        }
    }
}

fn detected_media_container_extension(path: &Path, codec: &str) -> &'static str {
    let mut header = [0u8; 16];
    if let Ok(mut file) = fs::File::open(path) {
        if let Ok(read) = file.read(&mut header) {
            let bytes = &header[..read];
            if bytes.len() >= 8 && &bytes[4..8] == b"ftyp" {
                return "m4a";
            }
            if bytes.starts_with(b"fLaC") {
                return "flac";
            }
            if bytes.starts_with(b"OggS") {
                return "ogg";
            }
            if bytes.starts_with(b"RIFF") {
                return "wav";
            }
            if bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
                return "webm";
            }
            if bytes.starts_with(b"ID3")
                || (bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] & 0xE0 == 0xE0)
            {
                return "mp3";
            }
            if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] & 0xF6 == 0xF0 {
                return "aac";
            }
        }
    }
    addon_playback_extension(codec)
}

fn addon_stream_container_extension(format: Option<&str>, media_url: &str) -> &'static str {
    let url_extension = media_url
        .split('?')
        .next()
        .and_then(|value| value.rsplit('/').next())
        .and_then(|value| value.rsplit_once('.').map(|(_, extension)| extension));
    let map = |value: &str| match value.trim_start_matches('.').to_ascii_lowercase().as_str() {
        "flac" => Some("flac"),
        "mp3" | "mpeg" => Some("mp3"),
        "mp4" | "m4a" | "alac" => Some("m4a"),
        "webm" => Some("webm"),
        "ogg" | "opus" | "vorbis" => Some("ogg"),
        "aac" => Some("aac"),
        "wav" | "pcm" => Some("wav"),
        "eac3" | "ec-3" | "ac3" | "ac-3" => Some("eac3"),
        _ => None,
    };
    url_extension
        .and_then(map)
        .or_else(|| format.and_then(map))
        .unwrap_or("m4a")
}

fn addon_quality_violation(
    _quality: livethemusic_extractor::addon::AddonQuality,
    _codec: &str,
    _sample_rate_hz: Option<u32>,
    _bits_per_sample: Option<u32>,
) -> Option<String> {
    // Match the legacy resolver: quality tiers are upstream preferences, not a
    // reason to spend another metered /stream quota. If the requested tier is
    // unavailable, keep the first verified playable master as the downgrade.
    // A declared-vs-probed codec-family mismatch is still rejected separately.
    None
}

fn addon_stream_tier_ladder(
    initial_tier: livethemusic_extractor::addon::AddonQuality,
    prefer_atmos: bool,
) -> Vec<livethemusic_extractor::addon::AddonQuality> {
    use livethemusic_extractor::addon::AddonQuality;
    let ladder = [
        AddonQuality::DolbyAtmos,
        AddonQuality::Pcm24_192,
        AddonQuality::Pcm24_48,
        AddonQuality::Pcm16_44_1,
        AddonQuality::Mp3_320,
        AddonQuality::DataSaver,
    ];
    let first = if prefer_atmos {
        0
    } else {
        ladder
            .iter()
            .position(|tier| tier.as_stream_query_value() == initial_tier.as_stream_query_value())
            .unwrap_or(0)
    };
    ladder[first..].to_vec()
}

fn addon_track_is_atmos_or_spatial(track: &livethemusic_extractor::addon::AddonTrack) -> bool {
    let atmos = track.atmos.unwrap_or(false)
        || track.audio_modes.as_deref().is_some_and(|modes| {
            modes.iter().any(|mode| {
                let mode = mode.to_ascii_uppercase();
                mode.contains("DOLBY") || mode.contains("ATMOS")
            })
        });
    let spatial = track.audio_modes.as_deref().is_some_and(|modes| {
        modes.iter().any(|mode| {
            let mode = mode.to_ascii_uppercase();
            mode.contains("360") || mode.contains("SPATIAL")
        })
    });
    atmos || spatial
}

fn select_addon_candidate_for_tier<'a>(
    candidates: &'a [(String, String, bool)],
    tier_atmos: bool,
) -> Option<&'a (String, String, bool)> {
    candidates
        .iter()
        .find(|(_, _, is_atmos_or_spatial)| *is_atmos_or_spatial == tier_atmos)
        .or_else(|| candidates.first())
}

fn addon_stream_has_locator(stream: &livethemusic_extractor::addon::AddonStream) -> bool {
    let has_manifest_locator = stream.manifest.as_deref().is_some_and(|value| {
        let value = value.trim();
        value.starts_with("http://")
            || value.starts_with("https://")
            || value.starts_with("<MPD")
            || value
                .to_ascii_lowercase()
                .starts_with("data:application/dash+xml")
    });
    [
        stream.data_url.as_deref(),
        stream.manifest_xml.as_deref(),
        stream.url.as_deref(),
    ]
    .into_iter()
    .flatten()
    .any(|value| !value.trim().is_empty())
        || has_manifest_locator
}

fn addon_stream_is_atmos(stream: &livethemusic_extractor::addon::AddonStream) -> bool {
    let metadata_marks_atmos = [
        stream.audio_mode.as_deref(),
        stream.codec.as_deref(),
        stream.format.as_deref(),
        stream.quality.as_deref(),
    ]
    .into_iter()
    .flatten()
    .any(|value| {
        let value = value.to_ascii_lowercase();
        [
            "ec-3",
            "eac3",
            "ec3",
            "ac-3",
            "atmos",
            "joc",
            "dolby-atmos",
            "dolby_atmos",
        ]
        .iter()
        .any(|marker| value.contains(marker))
    });
    // Kotlin only inspects manifest contents when the value is inline XML or a
    // DASH data URL. Searching arbitrary remote URLs for "joc"/"atmos" creates
    // false positives when a CDN path or query happens to contain those words.
    metadata_marks_atmos
        || [
            stream.data_url.as_deref(),
            stream.manifest.as_deref(),
            stream.manifest_xml.as_deref(),
        ]
        .into_iter()
        .flatten()
        .any(livethemusic_extractor::addon_dash::manifest_is_atmos_stream)
}

fn addon_stream_matches_tier(
    stream: &livethemusic_extractor::addon::AddonStream,
    tier_atmos: bool,
) -> bool {
    // The legacy resolver evaluates Atmos against the current ladder tier, not
    // the user's overall preference. Its hi_res/max fallbacks are stereo tiers.
    tier_atmos || !addon_stream_is_atmos(stream)
}

fn addon_stream_is_decoy(stream: &livethemusic_extractor::addon::AddonStream) -> bool {
    let is_decoy = |value: Option<&str>| {
        value.is_some_and(|value| {
            let lowered = value.to_ascii_lowercase();
            lowered.contains("pranks-cdn") || lowered.contains("definatelynagato")
        })
    };
    // Preserve the legacy selection order and its separate stream.url check.
    let raw_url = stream
        .data_url
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            stream
                .manifest_xml
                .as_deref()
                .filter(|value| !value.trim().is_empty())
        })
        .or_else(|| {
            stream
                .url
                .as_deref()
                .filter(|value| !value.trim().is_empty())
        });
    is_decoy(raw_url) || is_decoy(stream.url.as_deref())
}

fn addon_initial_stream_tier(
    quality: livethemusic_extractor::addon::AddonQuality,
) -> livethemusic_extractor::addon::AddonQuality {
    use livethemusic_extractor::addon::AddonQuality;
    match quality {
        // The legacy resolver makes one metered /stream request per song. These
        // selections map to the first tier of its quality ladder; it does not
        // walk lower tiers by repeatedly spending add-on quota.
        AddonQuality::DolbyAtmos => AddonQuality::DolbyAtmos,
        AddonQuality::Pcm24_192 | AddonQuality::Pcm24_96 => AddonQuality::Pcm24_192,
        AddonQuality::Pcm24_48 | AddonQuality::Pcm24_44_1 => AddonQuality::Pcm24_48,
        AddonQuality::Pcm16_44_1 => AddonQuality::Pcm16_44_1,
        AddonQuality::Mp3_320 => AddonQuality::Mp3_320,
        AddonQuality::DataSaver => AddonQuality::DataSaver,
        AddonQuality::YoutubeOnly => AddonQuality::YoutubeOnly,
    }
}

fn legacy_addon_cache_id(id: &str) -> String {
    if let Ok(numeric) = id.parse::<i64>() {
        return numeric.to_string();
    }
    // Kotlin String.hashCode() is used by the legacy resolver when add-on IDs
    // are not decimal integers. Match its UTF-16 code-unit behavior for cache parity.
    let hash = id.encode_utf16().fold(0i32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(i32::from(unit))
    });
    hash.to_string()
}

/// Resolves one add-on track, downloads a progressive stream to a bounded temporary cache,
/// then starts the existing native WASAPI/Symphonia engine. The blocking network work runs
/// on Tauri's blocking pool, never on the audio render thread.

/// Writes redacted native playback diagnostics for troubleshooting user-reported failures.
fn append_playback_diagnostic(stage: &str, detail: &str) {
    let directory = std::env::temp_dir()
        .join("LiveTheMusic")
        .join("diagnostics");
    if fs::create_dir_all(&directory).is_err() {
        return;
    }
    let path = directory.join("playback.log");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write as _;
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or_default();
        let _ = writeln!(file, "{timestamp} [{stage}] {detail}");
    }
}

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
    append_playback_diagnostic("addon-play", "requested");
    {
        let backend = backend
            .lock()
            .map_err(|_| "Native audio backend is unavailable.".to_owned())?;
        if backend.is_busy() {
            append_playback_diagnostic("addon-play", "rejected: backend already busy");
            return Err("Stop the current track before starting a new one.".to_owned());
        }
    }
    // If the previous track ended naturally, release its loopback server and
    // temporary partial before resolving another song.
    livethemusic_extractor::addon_dash::stop_progressive_dash();

    let resolver_title = title.clone();
    let resolver_artist = artist.clone();
    let resolver_album = album.clone();
    let requested_quality = quality.clone();
    let (
        mut downloaded_path,
        declared_stream,
        cache_key,
        cache_hit,
        playback_track_id,
        progressive,
    ) = tauri::async_runtime::spawn_blocking(move || {
        use livethemusic_extractor::addon::{AddonIntent, AddonQuality};
        use livethemusic_extractor::addon_cache;
        let quality = parse_addon_quality(quality)?;
        if quality == AddonQuality::YoutubeOnly {
            return Err("YouTube-only quality skips the lossless add-on.".to_owned());
        }
        let normalized_base = livethemusic_extractor::addon_client::normalize_base_url(&base_url)
            .map_err(|error| error.to_string())?;
        let client = Arc::new(
            livethemusic_extractor::addon_client::AddonClient::new(&normalized_base, signing_key)
                .map_err(|error| error.to_string())?,
        );
        let request_atmos = atmos.unwrap_or(false) || quality == AddonQuality::DolbyAtmos;
        append_playback_diagnostic("addon-resolve", "starting catalogue candidate resolution");
        let candidates = livethemusic_extractor::addon_resolver::resolve_candidates(
            &client,
            &resolver_title,
            &resolver_artist,
            duration_ms.map(|value| value / 1000),
            resolver_album.as_deref(),
            quality,
            request_atmos,
        )
        .map_err(|error| {
            append_playback_diagnostic("addon-resolve", &format!("candidate resolution failed: {error}"));
            error.to_string()
        })?;
        append_playback_diagnostic("addon-resolve", &format!("candidate count={}", candidates.len()));
        if candidates.is_empty() && track_id.trim().is_empty() {
            return Err("No matching add-on master was found for this track.".to_owned());
        }
        let mut candidate_ids: Vec<(String, String, bool)> = candidates
            .into_iter()
            .map(|track| {
                let is_atmos_or_spatial = addon_track_is_atmos_or_spatial(&track);
                (
                    track.id.clone(),
                    legacy_addon_cache_id(&track.id),
                    is_atmos_or_spatial,
                )
            })
            .collect();
        if candidate_ids.is_empty() {
            candidate_ids.push((
                track_id.clone(),
                legacy_addon_cache_id(&track_id),
                false,
            ));
        }
        let initial_tier = addon_initial_stream_tier(quality);
        if initial_tier == AddonQuality::YoutubeOnly {
            return Err("YouTube-only quality skips the lossless add-on.".to_owned());
        }

        // Mirror Kotlin's quality-first loop: each tier chooses its best matching
        // Atmos/spatial or stereo candidate, with one metered /stream request per tier.
        let tiers = addon_stream_tier_ladder(initial_tier, request_atmos);
        let mut last_unusable = None;
        let mut saw_decoy = false;
        let mut selected = None;
        'quality: for tier in &tiers {
            let tier_atmos = *tier == AddonQuality::DolbyAtmos;
            let candidate = select_addon_candidate_for_tier(&candidate_ids, tier_atmos);
            let Some((resolved_id, cache_id, _)) = candidate else {
                continue;
            };

            let cache_key = format!(
                "{}|{}|{}",
                normalized_base,
                cache_id,
                tier.as_stream_query_value()
            );
            if let Some(cached) = addon_cache::lookup(&cache_key) {
                return Ok((cached, None, cache_key, true, resolved_id.clone(), false));
            }

            append_playback_diagnostic("addon-stream", &format!("requesting tier={} atmos={tier_atmos}", tier.as_stream_query_value()));
            let stream = match client.stream(resolved_id, *tier, tier_atmos) {
                Ok(stream) => {
                    append_playback_diagnostic("addon-stream", "stream metadata received");
                    stream
                },
                Err(error) => {
                    append_playback_diagnostic("addon-stream", &format!("stream request failed: {error}"));
                    last_unusable = Some(format!(
                        "{} tier failed for candidate {}: {error}",
                        tier.as_stream_query_value(),
                        resolved_id
                    ));
                    continue 'quality;
                }
            };
            if stream.encrypted.unwrap_or(false) {
                last_unusable = Some(format!(
                    "Candidate {} returned an encrypted stream; native playback cannot decode it.",
                    resolved_id
                ));
                continue 'quality;
            }

            if addon_stream_is_decoy(&stream) {
                last_unusable = Some(format!(
                    "Candidate {} returned a known decoy media URL.",
                    resolved_id
                ));
                saw_decoy = true;
                continue 'quality;
            }
            if !addon_stream_matches_tier(&stream, tier_atmos) {
                last_unusable = Some(format!(
                    "Candidate {} returned Atmos audio for the stereo {} tier.",
                    resolved_id,
                    tier.as_stream_query_value()
                ));
                continue 'quality;
            }
            if !addon_stream_has_locator(&stream) {
                last_unusable = Some(format!(
                    "Candidate {} returned no playable URL or DASH manifest at the {} tier.",
                    resolved_id,
                    tier.as_stream_query_value()
                ));
                continue 'quality;
            }

            selected = Some((*tier, cache_key, stream, resolved_id.clone()));
            break 'quality;
        }
        let (_tier, cache_key, stream, resolved_id) = selected.ok_or_else(|| {
            let reason = if saw_decoy {
                "All verified add-on candidates returned known decoy media URLs; refusing to play decoy audio."
                    .to_owned()
            } else {
                last_unusable.unwrap_or_else(|| {
                    "The add-on did not return a usable stream for any verified candidate."
                        .to_owned()
                })
            };
            append_playback_diagnostic("addon-stream", &format!("no usable stream selected: {reason}"));
            reason
        })?;
        append_playback_diagnostic("addon-stream", "usable stream selected; preparing media");

        let is_http = |value: &str| value.starts_with("https://") || value.starts_with("http://");
        let is_mpd_url = |value: &str| {
            value
                .split('?')
                .next()
                .unwrap_or(value)
                .to_ascii_lowercase()
                .ends_with(".mpd")
        };
        let is_inline_mpd = stream
            .manifest_xml
            .as_deref()
            .is_some_and(|value| value.contains("<MPD"))
            || stream
                .manifest
                .as_deref()
                .is_some_and(|value| value.contains("<MPD"))
            || stream
                .data_url
                .as_deref()
                .is_some_and(|value| value.starts_with("data:application/dash+xml"))
            || stream
                .manifest
                .as_deref()
                .is_some_and(|value| value.starts_with("data:application/dash+xml"));
        // Kotlin's locator precedence uses dataUrl before stream.url. A
        // separate manifest URL must not override a direct media dataUrl.
        let has_direct_data_url = stream
            .data_url
            .as_deref()
            .is_some_and(|value| is_http(value) && !is_mpd_url(value));
        let has_manifest_url = !has_direct_data_url
            && (stream
                .manifest
                .as_deref()
                .is_some_and(|value| is_http(value))
                || stream
                    .data_url
                    .as_deref()
                    .is_some_and(|value| is_mpd_url(value))
                || stream.url.as_deref().is_some_and(|value| is_mpd_url(value)));
        let has_dash_manifest = is_inline_mpd || has_manifest_url;
        let declared_dash = stream
            .format
            .as_deref()
            .or(stream.codec.as_deref())
            .is_some_and(|value| value.to_ascii_lowercase().contains("dash"));

        if has_dash_manifest
            || (declared_dash
                && stream.data_url.is_none()
                && stream.url.as_deref().is_some_and(|value| is_http(value)))
        {
            append_playback_diagnostic("addon-download", "starting ordered progressive DASH segment download");
            let url = livethemusic_extractor::addon_dash::start_progressive_dash(
                Arc::clone(&client),
                &stream,
                AddonIntent::Stream,
                &cache_key,
            )
            .map_err(|error| format!("Could not start progressive add-on DASH stream: {error}"))?;
            return Ok((
                PathBuf::from(url),
                Some(stream),
                cache_key,
                false,
                resolved_id,
                true,
            ));
        }

        let media_url = stream
            .data_url
            .as_deref()
            .filter(|url| is_http(url))
            .or_else(|| stream.url.as_deref().filter(|url| is_http(url)))
            .ok_or_else(|| {
                "The add-on did not return a playable HTTP(S) media URL or supported DASH manifest."
                    .to_owned()
            })?;
        let format = stream.format.as_deref().or(stream.codec.as_deref());
        // Stream the signed response into a growing file and expose only its
        // contiguous byte prefix over loopback HTTP. Symphonia consumes that live
        // response while WinHTTP downloads the remaining bytes in the background.
        append_playback_diagnostic("addon-download", "starting progressive direct-media download");
        let url = livethemusic_extractor::addon_dash::start_progressive_media(
            Arc::clone(&client),
            media_url,
            AddonIntent::Stream,
            &cache_key,
            addon_stream_container_extension(format, media_url),
        )
        .map_err(|error| format!("Could not start progressive add-on media: {error}"))?;
        let path = PathBuf::from(url);
        Ok((
            path,
            Some(stream),
            cache_key,
            false,
            resolved_id,
            true,
        ))
    })
    .await
    .map_err(|error| format!("Add-on download worker failed: {error}"))
    .and_then(|result| result)
    .map_err(|error| {
        append_playback_diagnostic("addon-worker", &format!("worker failed: {error}"));
        error
    })?;

    if progressive {
        append_playback_diagnostic("addon-download", "progressive media source ready");
    } else {
        let bytes = fs::metadata(&downloaded_path)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        append_playback_diagnostic(
            "addon-download",
            &format!("completed media download ready; bytes={bytes}"),
        );
    }
    if progressive {
        let Some(completion) = livethemusic_extractor::addon_dash::active_progressive_completion()
        else {
            livethemusic_extractor::addon_dash::stop_progressive_dash();
            return Err("Progressive add-on session was not registered.".to_owned());
        };
        let partial_path = completion.partial_path();
        // Kotlin starts playback from the growing stream without waiting for a
        // complete probe. Probe opportunistically, but defer validation to the
        // completion monitor if the first media bytes are not yet self-describing.
        let (mut probed, mut last_probe_error) =
            match livethemusic_audio_engine::probe_local_file(&partial_path) {
                Ok(metadata) => (Some(metadata), String::new()),
                Err(error) => (None, error),
            };
        if probed.is_none() && completion.is_finished() {
            if let Ok(path) = completion.wait() {
                match livethemusic_audio_engine::probe_local_file(&path) {
                    Ok(metadata) => probed = Some(metadata),
                    Err(error) => last_probe_error = error,
                }
            }
        }
        if probed.is_none() && completion.is_finished() {
            completion.mark_verification_done();
            livethemusic_extractor::addon_dash::stop_progressive_dash();
            return Err(format!(
                "The completed add-on stream could not be verified: {last_probe_error}"
            ));
        }

        let requested_quality = match parse_addon_quality(requested_quality.clone()) {
            Ok(quality) => quality,
            Err(error) => {
                completion.mark_verification_done();
                livethemusic_extractor::addon_dash::stop_progressive_dash();
                return Err(error);
            }
        };
        let declared_codec = declared_stream
            .as_ref()
            .and_then(addon_declared_codec)
            .unwrap_or("unknown codec");
        if let Some(probed) = probed.as_ref() {
            if let Some(reason) = addon_quality_violation(
                requested_quality,
                &probed.codec,
                probed.sample_rate_hz,
                probed.bits_per_sample,
            ) {
                completion.mark_verification_done();
                livethemusic_extractor::addon_dash::stop_progressive_dash();
                return Err(format!(
                    "The progressive add-on media does not meet the selected quality: {reason}"
                ));
            }

            if let (Some(declared), Some(actual)) = (
                addon_codec_family(declared_codec),
                addon_codec_family(&probed.codec),
            ) {
                if declared != actual {
                    completion.mark_verification_done();
                    livethemusic_extractor::addon_dash::stop_progressive_dash();
                    return Err(format!(
                        "Add-on media mismatch: the server declared {declared}, but the first downloaded media bytes are {actual}. Refusing to play the wrong format as the selected quality."
                    ));
                }
            }
        }

        let monitor_completion = completion.clone();
        let monitor_cache_key = cache_key.clone();
        let monitor_declared_codec = declared_codec.to_owned();
        let monitor_quality = requested_quality.clone();
        thread::spawn(move || {
            match monitor_completion.wait() {
                Ok(path) => {
                    append_playback_diagnostic(
                        "addon-download",
                        &format!("progressive download completed: {}", path.display()),
                    );
                    if let Ok(probed) = livethemusic_audio_engine::probe_local_file(&path) {
                        let quality_ok = addon_quality_violation(
                            monitor_quality,
                            &probed.codec,
                            probed.sample_rate_hz,
                            probed.bits_per_sample,
                        )
                        .is_none();
                        let codec_ok = match (
                            addon_codec_family(&monitor_declared_codec),
                            addon_codec_family(&probed.codec),
                        ) {
                            (Some(declared), Some(actual)) => declared == actual,
                            _ => false,
                        };
                        if quality_ok && codec_ok {
                            let _ = livethemusic_extractor::addon_cache::store_verified_copy(
                                &monitor_cache_key,
                                &path,
                                detected_media_container_extension(&path, &probed.codec),
                            );
                        }
                    }
                }
                Err(error) => append_playback_diagnostic(
                    "addon-download",
                    &format!("progressive download FAILED: {error}"),
                ),
            }
            monitor_completion.mark_verification_done();
        });

        let mut backend = backend
            .lock()
            .map_err(|_| "Native audio backend is unavailable.".to_owned())?;
        if backend.is_busy() {
            livethemusic_extractor::addon_dash::stop_progressive_dash();
            return Err(
                "Another playback session started while the add-on stream was resolving. Try again."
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
            duration_ms: probed
                .as_ref()
                .and_then(|metadata| metadata.duration_ms)
                .or(duration_ms),
        });
        remember_active_media_path(partial_path.clone());
        let request = LocalTrackRequest {
            session_id,
            path: downloaded_path,
            endpoint_id: None,
            // A progressive loopback URL is a forward-only producer. Do not
            // let the backend try exclusive playback and consume it before
            // retrying in shared mode; match the legacy streaming path.
            output_mode: OutputMode::ExplicitShared,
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
            livethemusic_extractor::addon_dash::stop_progressive_dash();
            return Err(error.to_string());
        }
        return Ok(coordinator.snapshot());
    }

    let declared_codec = declared_stream
        .as_ref()
        .and_then(addon_declared_codec)
        .unwrap_or("unknown codec");
    let probed = match livethemusic_audio_engine::probe_local_file(&downloaded_path) {
        Ok(metadata) => metadata,
        Err(error) => {
            append_playback_diagnostic("addon-probe", &format!("media probe failed: {error}"));
            let _ = fs::remove_file(&downloaded_path);
            return Err(format!(
                "The add-on declared {declared_codec}, but its downloaded media could not be decoded: {error}"
            ));
        }
    };

    let requested_quality = parse_addon_quality(requested_quality)?;
    if let Some(reason) = addon_quality_violation(
        requested_quality,
        &probed.codec,
        probed.sample_rate_hz,
        probed.bits_per_sample,
    ) {
        let _ = fs::remove_file(&downloaded_path);
        return Err(format!(
            "The downloaded add-on media does not meet the selected quality: {reason}"
        ));
    }

    if !cache_hit {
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
    }

    // The media URL extension is only a hint. After verifying the declared codec against
    // Symphonia's probe, use the detected codec to select the native decoder path.
    let playback_path = downloaded_path.with_extension(detected_media_container_extension(
        &downloaded_path,
        &probed.codec,
    ));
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
    if !cache_hit {
        let container_extension = downloaded_path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("media");
        downloaded_path = livethemusic_extractor::addon_cache::store_verified(
            &cache_key,
            &downloaded_path,
            container_extension,
        )
        .map_err(|error| format!("Verified media could not be cached: {error}"))?;
    }

    append_playback_diagnostic(
        "addon-probe",
        &format!(
            "verified codec={} rate={:?} channels={:?} bits={:?}",
            probed.codec, probed.sample_rate_hz, probed.channels, probed.bits_per_sample
        ),
    );
    let mut backend = backend
        .lock()
        .map_err(|_| "Native audio backend is unavailable.".to_owned())?;
    if backend.is_busy() {
        append_playback_diagnostic("addon-audio", "backend became busy before play request");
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
    remember_active_media_path(downloaded_path.clone());
    let request = LocalTrackRequest {
        session_id,
        path: downloaded_path,
        endpoint_id: None,
        output_mode: OutputMode::PreferExclusive,
        start_position_ms: 0,
    };
    if let Err(error) = backend.play(request) {
        append_playback_diagnostic(
            "addon-audio",
            &format!("backend rejected play request: {error}"),
        );
        let _ = coordinator.fail(
            session_id,
            PlaybackError {
                code: "addon_play_request_rejected".into(),
                stage: "play_request".into(),
                message: error.to_string(),
            },
        );
        return Err(error.to_string());
    }
    append_playback_diagnostic("addon-audio", "native backend accepted play request");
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
    let snapshot = coordinator
        .lock()
        .map(|core| core.snapshot())
        .map_err(|_| "Playback coordinator state is unavailable.".to_owned())?;
    if matches!(snapshot.state, PlaybackState::Ended | PlaybackState::Failed) {
        livethemusic_extractor::addon_dash::stop_progressive_dash();
    }
    Ok(snapshot)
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

    livethemusic_extractor::addon_dash::stop_progressive_dash();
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
    remember_active_media_path(PathBuf::from(&path));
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
    livethemusic_extractor::addon_dash::stop_progressive_dash();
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
                        // Record the real worker lifecycle, not merely the successful queueing
                        // of a play request. This distinguishes decoder/WASAPI failures from UI state.
                        append_playback_diagnostic("engine-event", &format!("{event:?}"));
                        if let Ok(mut coordinator) = event_coordinator.lock() {
                            if let Err(error) = coordinator.apply_engine_event(event) {
                                append_playback_diagnostic(
                                    "engine-state",
                                    &format!("event application failed: {error:?}"),
                                );
                            }
                        } else {
                            append_playback_diagnostic(
                                "engine-state",
                                "could not lock playback coordinator",
                            );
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
            search_youtube_music_for_playback,
            cancel_youtube_search,
            play_youtube_music,
            check_lossless_addon,
            search_lossless_addon,
            resolve_lossless_addon_stream,
            play_lossless_addon,
            probe_local_file,
            get_audio_details,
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
    use super::{
        addon_codec_family, addon_initial_stream_tier, addon_playback_extension,
        addon_quality_violation, addon_stream_has_locator, addon_stream_is_atmos,
        addon_stream_is_decoy, addon_stream_matches_tier, addon_stream_tier_ladder,
        is_supported_audio_file, select_addon_candidate_for_tier,
    };
    use livethemusic_extractor::addon::AddonStream;
    use std::path::Path;

    fn empty_addon_stream() -> AddonStream {
        AddonStream {
            url: None,
            data_url: None,
            format: None,
            codec: None,
            quality: None,
            sample_rate: None,
            bit_depth: None,
            bitrate: None,
            manifest: None,
            manifest_xml: None,
            audio_mode: None,
            encrypted: None,
        }
    }

    #[test]
    fn decoy_stream_detection_checks_the_selected_url_and_stream_url() {
        use livethemusic_extractor::addon::AddonStream;
        let decoy = AddonStream {
            url: Some("https://definatelynagato.example/fake.mp3".into()),
            data_url: Some("https://real-cdn.example/audio.flac".into()),
            format: Some("flac".into()),
            codec: Some("flac".into()),
            quality: None,
            sample_rate: None,
            bit_depth: None,
            bitrate: None,
            manifest: None,
            manifest_xml: None,
            audio_mode: None,
            encrypted: None,
        };
        assert!(addon_stream_is_decoy(&decoy));

        let real = AddonStream {
            url: Some("https://cdn.example/audio.flac".into()),
            data_url: Some("https://cdn.example/audio.flac".into()),
            ..decoy
        };
        assert!(!addon_stream_is_decoy(&real));

        let ignored_manifest_decoy = AddonStream {
            data_url: Some("https://cdn.example/song.flac".into()),
            manifest: Some("https://pranks-cdn.example/unused.mpd".into()),
            ..empty_addon_stream()
        };
        assert!(!addon_stream_is_decoy(&ignored_manifest_decoy));
    }

    #[test]
    fn addon_stream_atmos_detection_uses_mode_and_codec_markers() {
        use livethemusic_extractor::addon::AddonStream;

        let stereo = AddonStream {
            url: Some("https://cdn.example/audio.flac".into()),
            data_url: None,
            format: Some("flac".into()),
            codec: Some("flac".into()),
            quality: None,
            sample_rate: None,
            bit_depth: None,
            bitrate: None,
            manifest: None,
            manifest_xml: None,
            audio_mode: Some("STEREO".into()),
            encrypted: None,
        };
        assert!(!addon_stream_is_atmos(&stereo));

        // Remote URLs are not manifest contents: Kotlin does not infer Atmos
        // from an arbitrary CDN path/query containing these marker strings.
        let marker_in_cdn_url = AddonStream {
            url: Some("https://cdn.example/audio-joc-atmos.flac?source=spatial".into()),
            ..stereo.clone()
        };
        assert!(!addon_stream_is_atmos(&marker_in_cdn_url));

        let ac3 = AddonStream {
            codec: Some("ac-3".into()),
            ..stereo.clone()
        };
        assert!(addon_stream_is_atmos(&ac3));

        let atmos = AddonStream {
            audio_mode: Some("DOLBY_ATMOS".into()),
            ..stereo.clone()
        };
        assert!(addon_stream_is_atmos(&atmos));
        assert!(!addon_stream_matches_tier(&atmos, false));
        assert!(addon_stream_matches_tier(&atmos, true));

        let spatial = AddonStream {
            audio_mode: Some("360RA SPATIAL".into()),
            ..stereo
        };
        assert!(!addon_stream_is_atmos(&spatial));
        assert!(addon_stream_matches_tier(&spatial, false));
    }

    #[test]
    fn default_manifest_kind_is_not_mistaken_for_a_playable_locator() {
        let manifest_kind_only = AddonStream {
            manifest: Some("dash".into()),
            ..empty_addon_stream()
        };
        assert!(!addon_stream_has_locator(&manifest_kind_only));

        let remote_manifest = AddonStream {
            manifest: Some("https://cdn.example/audio.mpd".into()),
            ..empty_addon_stream()
        };
        assert!(addon_stream_has_locator(&remote_manifest));
    }

    #[test]
    fn addon_stream_locator_validation_rejects_empty_responses() {
        use livethemusic_extractor::addon::AddonStream;

        let empty = AddonStream {
            url: None,
            data_url: None,
            format: None,
            codec: None,
            quality: None,
            sample_rate: None,
            bit_depth: None,
            bitrate: None,
            manifest: None,
            manifest_xml: None,
            audio_mode: None,
            encrypted: None,
        };
        assert!(!addon_stream_has_locator(&empty));

        let manifest = AddonStream {
            manifest_xml: Some("<MPD></MPD>".into()),
            ..empty
        };
        assert!(addon_stream_has_locator(&manifest));
    }

    #[test]
    fn unusable_decoy_retries_follow_the_legacy_quality_ladder() {
        use livethemusic_extractor::addon::AddonQuality;
        let tiers = addon_stream_tier_ladder(AddonQuality::Pcm24_192, false);
        assert_eq!(
            tiers
                .iter()
                .map(|tier| tier.as_stream_query_value())
                .collect::<Vec<_>>(),
            vec!["hi_res", "max", "lossless", "high", "low"]
        );
        let atmos = addon_stream_tier_ladder(AddonQuality::DolbyAtmos, true);
        assert_eq!(
            atmos
                .iter()
                .map(|tier| tier.as_stream_query_value())
                .collect::<Vec<_>>(),
            vec!["atmos", "hi_res", "max", "lossless", "high", "low"]
        );
    }

    #[test]
    fn quality_tiers_choose_atmos_and_stereo_candidates_like_kotlin() {
        let candidates = vec![
            ("atmos".to_owned(), "cache-atmos".to_owned(), true),
            ("stereo".to_owned(), "cache-stereo".to_owned(), false),
        ];
        assert_eq!(
            select_addon_candidate_for_tier(&candidates, true)
                .map(|candidate| candidate.0.as_str()),
            Some("atmos")
        );
        assert_eq!(
            select_addon_candidate_for_tier(&candidates, false)
                .map(|candidate| candidate.0.as_str()),
            Some("stereo")
        );
        let atmos_only = vec![("atmos".to_owned(), "cache-atmos".to_owned(), true)];
        assert_eq!(
            select_addon_candidate_for_tier(&atmos_only, false)
                .map(|candidate| candidate.0.as_str()),
            Some("atmos")
        );
    }

    #[test]
    fn addon_quality_selection_starts_at_the_legacy_tier() {
        use livethemusic_extractor::addon::AddonQuality;
        assert_eq!(
            addon_initial_stream_tier(AddonQuality::DolbyAtmos),
            AddonQuality::DolbyAtmos
        );
        assert_eq!(
            addon_initial_stream_tier(AddonQuality::Pcm24_192),
            AddonQuality::Pcm24_192
        );
        assert_eq!(
            addon_initial_stream_tier(AddonQuality::Pcm24_96),
            AddonQuality::Pcm24_192
        );
        assert_eq!(
            addon_initial_stream_tier(AddonQuality::Pcm24_48),
            AddonQuality::Pcm24_48
        );
        assert_eq!(
            addon_initial_stream_tier(AddonQuality::Pcm24_44_1),
            AddonQuality::Pcm24_48
        );
        assert_eq!(
            addon_initial_stream_tier(AddonQuality::Pcm16_44_1),
            AddonQuality::Pcm16_44_1
        );
        assert_eq!(
            addon_initial_stream_tier(AddonQuality::Mp3_320),
            AddonQuality::Mp3_320
        );
        assert_eq!(
            addon_initial_stream_tier(AddonQuality::DataSaver),
            AddonQuality::DataSaver
        );
    }

    #[test]
    fn selected_pcm_quality_accepts_a_verified_downgrade_without_a_second_quota() {
        use livethemusic_extractor::addon::AddonQuality;
        assert_eq!(
            addon_quality_violation(AddonQuality::Pcm24_192, "FLAC", Some(44_100), Some(16),),
            None
        );
        assert_eq!(
            addon_quality_violation(AddonQuality::Pcm24_96, "FLAC", Some(192_000), Some(24),),
            None
        );
    }

    #[test]
    fn addon_playback_routes_using_the_probed_codec_not_the_remote_suffix() {
        assert_eq!(addon_playback_extension("FLAC"), "flac");
        assert_eq!(addon_playback_extension("Flac"), "flac");
        assert_eq!(addon_playback_extension("MP3"), "mp3");
        assert_eq!(addon_playback_extension("AAC"), "m4a");
        assert_eq!(addon_playback_extension("OPUS"), "ogg");
        assert_eq!(addon_playback_extension("VORBIS"), "ogg");
        assert_eq!(addon_playback_extension("E-AC-3"), "eac3");
    }

    #[test]
    fn addon_codec_families_detect_mismatched_remote_metadata() {
        assert_eq!(addon_codec_family("flac"), Some("FLAC"));
        assert_eq!(addon_codec_family("audio/mpeg"), Some("MP3"));
        assert_eq!(addon_codec_family("MpegLayer3"), Some("MP3"));
        assert_eq!(addon_codec_family("Aac"), Some("AAC"));
        assert_eq!(addon_codec_family("eac3"), Some("E-AC-3"));
        assert_eq!(addon_codec_family("Dolby Atmos"), Some("E-AC-3"));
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