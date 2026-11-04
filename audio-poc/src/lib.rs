//! Reusable entry points for the existing WASAPI + Symphonia playback pipeline.
//!
//! The CLI remains the reference front end. These functions intentionally reuse its
//! decoder and render-loop modules instead of introducing a second audio implementation.
//! Playback remains blocking at the library boundary, but its render loops now accept
//! asynchronous stop, pause, and resume requests and emit real start/pause/resume events.

use std::{
    error::Error,
    io,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant},
};

use wasapi::{initialize_mta, AudioClient, CapabilityProbe, Device, DeviceEnumerator, Direction};

mod codec_registry;
mod device_notifications;
#[allow(dead_code)] // This module also contains CLI-only JSON error formatting helpers.
mod diagnostics;
mod flac;
#[allow(dead_code)] // Lifecycle/soak entry points remain available to the CLI front end.
mod flac_playback;
mod media_decoder;
mod media_playback;
mod playback_clock;
mod volume;

pub use volume::set_playback_volume_percent;

#[cfg(windows)]
mod console_ctrl {
    use std::sync::atomic::{AtomicBool, Ordering};

    static CANCELLED: AtomicBool = AtomicBool::new(false);

    pub(crate) fn check_cancelled() -> std::io::Result<()> {
        if CANCELLED.load(Ordering::Acquire) {
            Err(std::io::Error::other(
                "playback cancelled by desktop request",
            ))
        } else {
            Ok(())
        }
    }

    pub(crate) fn reset() {
        CANCELLED.store(false, Ordering::Release);
    }

    pub(crate) fn cancel() {
        CANCELLED.store(true, Ordering::Release);
    }
}

#[cfg(not(windows))]
mod console_ctrl {
    pub(crate) fn check_cancelled() -> std::io::Result<()> {
        Ok(())
    }

    pub(crate) fn reset() {}
    pub(crate) fn cancel() {}
}

static PLAYBACK_ACTIVE: AtomicBool = AtomicBool::new(false);
static PAUSE_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Lifecycle and audio-clock position events emitted by the WASAPI render loops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackEvent {
    Started { sample_rate_hz: u32, channels: u16 },
    Position { position_ms: u64 },
    Paused,
    Resumed,
}

pub type PlaybackObserver = Arc<dyn Fn(PlaybackEvent) + Send + Sync + 'static>;
static PLAYBACK_OBSERVER: OnceLock<Mutex<Option<PlaybackObserver>>> = OnceLock::new();

fn observer_slot() -> &'static Mutex<Option<PlaybackObserver>> {
    PLAYBACK_OBSERVER.get_or_init(|| Mutex::new(None))
}

fn is_loopback_media_url(input: &str) -> bool {
    ["http://127.0.0.1:", "http://localhost:"]
        .iter()
        .any(|prefix| {
            input
                .strip_prefix(prefix)
                .and_then(|authority| authority.split('/').next())
                .is_some_and(|port| {
                    !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit())
                })
        })
}

pub(crate) fn notify_playback_started(sample_rate_hz: u32, channels: usize) {
    let observer = observer_slot().lock().ok().and_then(|slot| slot.clone());
    if let Some(observer) = observer {
        observer(PlaybackEvent::Started {
            sample_rate_hz,
            channels: channels.min(u16::MAX as usize) as u16,
        });
    }
}

pub(crate) fn notify_playback_position(position_ms: u64) {
    let observer = observer_slot().lock().ok().and_then(|slot| slot.clone());
    if let Some(observer) = observer {
        observer(PlaybackEvent::Position { position_ms });
    }
}

pub(crate) fn notify_playback_paused() {
    let observer = observer_slot().lock().ok().and_then(|slot| slot.clone());
    if let Some(observer) = observer {
        observer(PlaybackEvent::Paused);
    }
}

pub(crate) fn notify_playback_resumed() {
    let observer = observer_slot().lock().ok().and_then(|slot| slot.clone());
    if let Some(observer) = observer {
        observer(PlaybackEvent::Resumed);
    }
}

/// Applies pause/resume requests on the render thread, which owns the WASAPI client.
/// While paused, it polls cancellation and endpoint state without blocking on render events.
pub(crate) fn handle_pause_state(
    audio_client: &AudioClient,
    device: &Device,
    pipeline: &str,
    paused: &mut bool,
) -> Result<(), Box<dyn Error>> {
    if !*paused && PAUSE_REQUESTED.load(Ordering::Acquire) {
        audio_client.stop_stream().map_err(|error| {
            io::Error::other(format!("WASAPI pause failed for {pipeline}: {error:?}"))
        })?;
        *paused = true;
        notify_playback_paused();
    }

    let mut last_endpoint_check = Instant::now();
    while *paused {
        console_ctrl::check_cancelled()?;
        if !PAUSE_REQUESTED.load(Ordering::Acquire) {
            audio_client.start_stream().map_err(|error| {
                io::Error::other(format!("WASAPI resume failed for {pipeline}: {error:?}"))
            })?;
            *paused = false;
            notify_playback_resumed();
            break;
        }
        check_selected_endpoint_notification(device, pipeline)?;
        if last_endpoint_check.elapsed() >= Duration::from_secs(5) {
            check_selected_endpoint_active(device, pipeline)?;
            last_endpoint_check = Instant::now();
        }
        thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

/// Output policy for a local track. Shared mode is always explicit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackOutputMode {
    /// Preserve the POC's source-native exclusive path for FLAC. Generic media
    /// may use the POC's documented default-route shared fallback.
    PreferExclusive,
    /// Explicitly request the existing shared-mode conversion path.
    ExplicitShared,
}

pub use media_decoder::LocalMediaMetadata;

/// Inspect supported media metadata without opening an output device or decoding the full file.
pub fn probe_local_file(path: &Path) -> Result<LocalMediaMetadata, String> {
    media_decoder::probe_local_file(path)
}

#[derive(Debug, Clone)]
pub struct OutputCapabilities {
    pub device_name: String,
    pub device_id: String,
    pub device_format: String,
    pub shared_mix_format: String,
    pub max_exclusive_sample_rate_hz: Option<u32>,
    pub max_exclusive_bit_depth: Option<u16>,
    pub supported_exclusive_rates: Vec<u32>,
}

/// Query the default render endpoint's Windows formats and exclusive formats accepted by its driver.
pub fn probe_default_output_capabilities() -> Result<OutputCapabilities, String> {
    initialize_mta()
        .ok()
        .map_err(|error| format!("COM initialization failed: {error:?}"))?;
    let enumerator =
        DeviceEnumerator::new().map_err(|error| format!("WASAPI enumeration failed: {error:?}"))?;
    let device = enumerator
        .get_default_device(&Direction::Render)
        .map_err(|error| format!("default output device unavailable: {error:?}"))?;
    let client = device
        .get_iaudioclient()
        .map_err(|error| format!("WASAPI client unavailable: {error:?}"))?;
    let describe = |format: &wasapi::WaveFormat| {
        format!(
            "{} Hz Â· {}-bit container / {}-bit valid Â· {} channels Â· {:?}",
            format.get_samplespersec(),
            format.get_bitspersample(),
            format.get_validbitspersample(),
            format.get_nchannels(),
            format.get_subformat()
        )
    };
    let device_format = device
        .get_device_format()
        .map(|format| describe(&format))
        .unwrap_or_else(|error| format!("Unavailable: {error:?}"));
    let shared_mix_format = client
        .get_mixformat()
        .map(|format| describe(&format))
        .unwrap_or_else(|error| format!("Unavailable: {error:?}"));
    let mut probe = CapabilityProbe::new(&device)
        .map_err(|error| format!("exclusive capability probe unavailable: {error:?}"))?;
    let supported = probe.supported_formats_all_rates();
    let mut rates: Vec<u32> = supported
        .iter()
        .map(|format| format.get_samplespersec())
        .collect();
    rates.sort_unstable();
    rates.dedup();
    let max_exclusive_sample_rate_hz = rates.iter().copied().max();
    let max_exclusive_bit_depth = supported
        .iter()
        .map(|format| format.get_validbitspersample())
        .max();
    Ok(OutputCapabilities {
        device_name: device
            .get_friendlyname()
            .unwrap_or_else(|_| "Default audio output".to_owned()),
        device_id: device.get_id().unwrap_or_default(),
        device_format,
        shared_mix_format,
        max_exclusive_sample_rate_hz,
        max_exclusive_bit_depth,
        supported_exclusive_rates: rates,
    })
}

/// Play one local media file using the existing POC decoder and WASAPI render loops.
///
/// This blocking API reuses the existing render loops. Callers must run it off the UI thread;
/// the render thread consumes asynchronous pause/resume/stop requests. Position events are not
/// emitted yet, and the interactive app should use the audio-engine adapter.
pub fn play_local_file(
    path: &Path,
    endpoint_id: Option<&str>,
    output_mode: PlaybackOutputMode,
) -> Result<(), String> {
    reset_playback_cancel();
    play_local_file_inner(path, endpoint_id, output_mode, None, 0)
}

/// Play a local file and report when WASAPI has actually started the stream.
/// The caller must reset cancellation before launching this on a worker thread;
/// this keeps a stop request issued immediately after launch from being lost to a reset race.
pub fn play_local_file_with_observer(
    path: &Path,
    endpoint_id: Option<&str>,
    output_mode: PlaybackOutputMode,
    observer: PlaybackObserver,
) -> Result<(), String> {
    play_local_file_from_with_observer(path, endpoint_id, output_mode, 0, observer)
}

/// Play a local file beginning at a requested position. The decoder seeks before
/// producing PCM; the output clock is translated to the requested media position by
/// the session adapter.
pub fn play_local_file_from_with_observer(
    path: &Path,
    endpoint_id: Option<&str>,
    output_mode: PlaybackOutputMode,
    start_position_ms: u64,
    observer: PlaybackObserver,
) -> Result<(), String> {
    play_local_file_inner(
        path,
        endpoint_id,
        output_mode,
        Some(observer),
        start_position_ms,
    )
}

/// Reset cancellation before starting a new worker-owned playback session.
pub fn reset_playback_cancel() {
    console_ctrl::reset();
    PAUSE_REQUESTED.store(false, Ordering::Release);
}

/// Request a pause on the active render thread. The change is applied at the next WASAPI event.
pub fn request_playback_pause() {
    PAUSE_REQUESTED.store(true, Ordering::Release);
}

/// Request resume of a paused render thread.
pub fn request_playback_resume() {
    PAUSE_REQUESTED.store(false, Ordering::Release);
}

fn play_local_file_inner(
    path: &Path,
    endpoint_id: Option<&str>,
    output_mode: PlaybackOutputMode,
    observer: Option<PlaybackObserver>,
    start_position_ms: u64,
) -> Result<(), String> {
    if PLAYBACK_ACTIVE.swap(true, Ordering::AcqRel) {
        return Err("another audio POC playback session is already active".to_string());
    }

    struct ActiveGuard;
    impl Drop for ActiveGuard {
        fn drop(&mut self) {
            PLAYBACK_ACTIVE.store(false, Ordering::Release);
        }
    }
    let _active_guard = ActiveGuard;
    *observer_slot()
        .lock()
        .map_err(|_| "playback observer state is unavailable".to_string())? = observer;
    struct ObserverGuard;
    impl Drop for ObserverGuard {
        fn drop(&mut self) {
            if let Ok(mut slot) = observer_slot().lock() {
                *slot = None;
            }
        }
    }
    let _observer_guard = ObserverGuard;

    // Add-on progressive playback deliberately passes a loopback HTTP URL to
    // Symphonia's LoopbackHttpSource. It is not a filesystem path; only enforce
    // the regular-file guard for ordinary local media inputs.
    let input = path.to_string_lossy();
    let is_loopback_stream = is_loopback_media_url(&input);
    // Progressive loopback inputs are forward-only HTTP streams. The exclusive
    // path may consume decoder input before WASAPI rejects the exact format;
    // retrying that same URL in shared mode then starts against a partially
    // consumed producer. Route these streams directly through the shared path.
    let output_mode = if is_loopback_stream {
        PlaybackOutputMode::ExplicitShared
    } else {
        output_mode
    };
    if !is_loopback_stream && !path.is_file() {
        return Err(format!(
            "input path is not a readable regular file: {}",
            path.display()
        ));
    }

    initialize_mta()
        .ok()
        .map_err(|error| format!("COM MTA initialization failed: {error:?}"))?;
    // Keep endpoint notifications enabled exactly as in the CLI. A monitor startup
    // failure is non-fatal, because render loops also query endpoint state directly.
    let _notification_monitor = device_notifications::DeviceNotificationMonitor::start().ok();
    let enumerator = DeviceEnumerator::new()
        .map_err(|error| format!("could not create WASAPI device enumerator: {error:?}"))?;
    let device = choose_device(&enumerator, endpoint_id).map_err(|error| error.to_string())?;
    let selected_id = device
        .get_id()
        .map_err(|error| format!("could not read selected endpoint ID: {error:?}"))?;

    let is_flac = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("flac"));
    match (is_flac, output_mode) {
        (true, PlaybackOutputMode::PreferExclusive) => {
            match flac_playback::play_from(path, device, start_position_ms) {
                Ok(()) => Ok(()),
                Err(error) if should_fallback_to_shared(&error.to_string()) => {
                    // Re-open the same selected endpoint by ID; never follow a changed default.
                    let enumerator = DeviceEnumerator::new().map_err(|reopen_error| {
                        format!("exclusive FLAC playback failed ({error}); could not re-enumerate endpoint: {reopen_error:?}")
                    })?;
                    let same_device = choose_device(&enumerator, Some(&selected_id))
                        .map_err(|reopen_error| format!("exclusive FLAC playback failed ({error}); could not reopen the same endpoint: {reopen_error}"))?;
                    eprintln!(
                        "Exact-format native FLAC output was rejected ({error}); retrying the same endpoint through Symphonia's negotiated output path. It can resample to a supported exclusive rate and dither when narrowing to S24."
                    );
                    match media_playback::play_from(path, same_device, false, start_position_ms) {
                        Ok(()) => Ok(()),
                        Err(resampling_error)
                            if endpoint_id.is_none()
                                && should_fallback_to_shared(&resampling_error.to_string()) =>
                        {
                            let enumerator = DeviceEnumerator::new().map_err(|reopen_error| {
                                format!("native FLAC playback failed ({error}); Symphonia fallback failed ({resampling_error}); could not re-enumerate endpoint: {reopen_error:?}")
                            })?;
                            let shared_device = choose_device(&enumerator, Some(&selected_id))
                                .map_err(|reopen_error| format!("native FLAC playback failed ({error}); Symphonia fallback failed ({resampling_error}); could not reopen the same endpoint: {reopen_error}"))?;
                            eprintln!(
                                "Symphonia could not obtain an exclusive format ({resampling_error}); using the existing explicit shared-mode FLAC fallback."
                            );
                            flac_playback::play_shared_from(path, shared_device, start_position_ms)
                                .map_err(|shared_error| format!("native FLAC playback failed ({error}); Symphonia fallback failed ({resampling_error}); shared-mode fallback failed: {shared_error}"))
                        }
                        Err(resampling_error) => Err(format!(
                            "native FLAC playback failed ({error}); Symphonia negotiated/resampling fallback failed: {resampling_error}"
                        )),
                    }
                }
                Err(error) => Err(error.to_string()),
            }
        }
        (true, PlaybackOutputMode::ExplicitShared) => {
            flac_playback::play_shared_from(path, device, start_position_ms)
                .map_err(|error| error.to_string())
        }
        (false, PlaybackOutputMode::ExplicitShared) => {
            media_playback::play_shared_from(path, device, false, start_position_ms)
                .map_err(|error| error.to_string())
        }
        (false, PlaybackOutputMode::PreferExclusive) => {
            match media_playback::play_from(path, device, false, start_position_ms) {
                Ok(()) => Ok(()),
                Err(error)
                    if endpoint_id.is_none() && should_fallback_to_shared(&error.to_string()) =>
                {
                    // Re-open the same endpoint by ID. Never silently follow a changed default.
                    let enumerator = DeviceEnumerator::new().map_err(|reopen_error| {
                        format!("exclusive playback failed ({error}); could not re-enumerate endpoint: {reopen_error:?}")
                    })?;
                    let same_device = choose_device(&enumerator, Some(&selected_id))
                        .map_err(|reopen_error| format!("exclusive playback failed ({error}); could not reopen the same endpoint: {reopen_error}"))?;
                    media_playback::play_shared_from(path, same_device, false, start_position_ms)
                        .map_err(|fallback_error| format!("exclusive playback failed ({error}); shared-mode fallback failed: {fallback_error}"))
                }
                Err(error) => Err(error.to_string()),
            }
        }
    }
}

/// Request cancellation of the currently blocking playback call.
///
/// This is intentionally process-wide in this extraction step; it is not a substitute for
/// the session-scoped cancellation and pause/resume API required by the desktop engine.
pub fn request_playback_cancel() {
    console_ctrl::cancel();
}

fn channel_mask_for_channels(channels: usize) -> Option<u32> {
    match channels {
        1 => Some(0x4),
        2 => Some(0x3),
        _ => None,
    }
}

fn check_selected_endpoint_notification(
    device: &Device,
    pipeline: &str,
) -> Result<(), Box<dyn Error>> {
    let name = device
        .get_friendlyname()
        .unwrap_or_else(|_| "<unavailable>".to_string());
    let id = device
        .get_id()
        .unwrap_or_else(|_| "<unavailable>".to_string());
    if let Some(state) = device_notifications::unavailable_state(&id) {
        diagnostics::emit_event(
            "render_endpoint_unavailable_notification",
            &[
                ("pipeline", pipeline.to_string()),
                ("endpoint_name", name.clone()),
                ("endpoint_id", id.clone()),
                ("state", state.clone()),
                (
                    "recovery_action",
                    "stop the invalid session and explicitly restart on an active endpoint"
                        .to_string(),
                ),
                ("automatic_rebind", "false".to_string()),
            ],
        );
        return Err(io::Error::other(format!(
            "selected render endpoint '{name}' ({id}) was reported unavailable by a native WASAPI device notification (state {state}); select an active endpoint and restart playback"
        )).into());
    }
    Ok(())
}

fn check_selected_endpoint_active(device: &Device, pipeline: &str) -> Result<(), Box<dyn Error>> {
    let name = device
        .get_friendlyname()
        .unwrap_or_else(|_| "<unavailable>".to_string());
    let id = device
        .get_id()
        .unwrap_or_else(|_| "<unavailable>".to_string());
    check_selected_endpoint_notification(device, pipeline)?;
    match device.get_state() {
        Ok(state) if format!("{state:?}") == "Active" => Ok(()),
        Ok(state) => {
            let state_text = format!("{state:?}");
            diagnostics::emit_event(
                "render_endpoint_inactive",
                &[
                    ("pipeline", pipeline.to_string()),
                    ("endpoint_name", name.clone()),
                    ("endpoint_id", id.clone()),
                    ("state", state_text.clone()),
                    (
                        "recovery",
                        "reselect an active endpoint and restart playback".to_string(),
                    ),
                ],
            );
            Err(io::Error::other(format!(
                "selected render endpoint '{name}' ({id}) is no longer active (state {state_text}); reselect an active endpoint and restart playback"
            )).into())
        }
        Err(error) => {
            let invalidated = diagnostics::is_endpoint_invalidated_error(&error);
            diagnostics::emit_event(
                if invalidated { "render_endpoint_invalidated" } else { "render_endpoint_state_check_failed" },
                &[
                    ("pipeline", pipeline.to_string()),
                    ("endpoint_name", name.clone()),
                    ("endpoint_id", id.clone()),
                    ("error", format!("{error:?}")),
                    ("recovery_action", "stop using this endpoint client; select an active endpoint and start a fresh playback session".to_string()),
                ],
            );
            Err(io::Error::other(format!(
                "{} selected render endpoint '{name}' ({id}) state: {error:?}; stop using this endpoint client and start a fresh playback session on an active endpoint",
                if invalidated { "selected render endpoint was invalidated while querying" } else { "failed to query" }
            )).into())
        }
    }
}

fn choose_device(
    enumerator: &DeviceEnumerator,
    filter: Option<&str>,
) -> Result<Device, Box<dyn Error>> {
    let Some(filter) = filter else {
        return Ok(enumerator.get_default_device(&Direction::Render)?);
    };

    let collection = enumerator.get_device_collection(&Direction::Render)?;
    for index in 0..collection.get_nbr_devices()? {
        let device = collection.get_device_at_index(index)?;
        let id = device.get_id()?;
        if id.eq_ignore_ascii_case(filter) {
            return Ok(device);
        }
    }

    Err(io::Error::other(format!("no active render endpoint ID matched '{filter}'")).into())
}

fn should_fallback_to_shared(error_message: &str) -> bool {
    let message = error_message.to_ascii_lowercase();
    message.contains("0x88890008")
        || message.contains("0x8889000e")
        || message.contains("exclusive mode is not allowed")
}

#[cfg(test)]
mod tests {
    use super::{is_loopback_media_url, should_fallback_to_shared, PlaybackOutputMode};

    #[test]
    fn progressive_stream_urls_are_not_treated_as_filesystem_paths() {
        assert!(is_loopback_media_url("http://127.0.0.1:58525/track.m4a"));
        assert!(is_loopback_media_url("http://localhost:58525/track.m4a"));
        assert!(!is_loopback_media_url(
            "http://127.0.0.1.evil:58525/track.m4a"
        ));
        assert!(!is_loopback_media_url("https://example.com/track.m4a"));
        assert!(!is_loopback_media_url("C:\\Music\\track.m4a"));
    }
    #[test]
    fn shared_fallback_is_restricted_to_expected_wasapi_errors() {
        assert!(should_fallback_to_shared("WASAPI HRESULT 0x88890008"));
        assert!(should_fallback_to_shared("exclusive mode is not allowed"));
        assert!(!should_fallback_to_shared("media decoder failed"));
    }

    #[test]
    fn output_modes_are_explicit_and_distinct() {
        assert_ne!(
            PlaybackOutputMode::PreferExclusive,
            PlaybackOutputMode::ExplicitShared
        );
    }
}
mod audio_processing;
mod output_negotiation;
mod resampling_worker;
