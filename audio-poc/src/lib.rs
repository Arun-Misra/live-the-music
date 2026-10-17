//! Reusable entry points for the existing WASAPI + Symphonia playback pipeline.
//!
//! The CLI remains the reference front end. These functions intentionally reuse its
//! decoder and render-loop modules instead of introducing a second audio implementation.
//! Playback is currently blocking; session-scoped pause/resume/stop is a separate integration
//! task and must be added before this API is used as a fully interactive desktop backend.

use std::{
    error::Error,
    io,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use wasapi::{Device, DeviceEnumerator, Direction, initialize_mta};

mod codec_registry;
mod device_notifications;
#[allow(dead_code)] // This module also contains CLI-only JSON error formatting helpers.
mod diagnostics;
mod flac;
#[allow(dead_code)] // Lifecycle/soak entry points remain available to the CLI front end.
mod flac_playback;
mod media_decoder;
mod media_playback;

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

/// Output policy for a local track. Shared mode is always explicit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackOutputMode {
    /// Preserve the POC's source-native exclusive path for FLAC. Generic media
    /// may use the POC's documented default-route shared fallback.
    PreferExclusive,
    /// Explicitly request the existing shared-mode conversion path.
    ExplicitShared,
}

/// Play one local media file using the existing POC decoder and WASAPI render loops.
///
/// This is a blocking, single-session bridge for the extraction milestone. It does not
/// yet expose in-session pause/resume or position events. Callers must run it off the UI
/// thread. A later engine adapter will replace this coarse API with a controllable session.
pub fn play_local_file(
    path: &Path,
    endpoint_id: Option<&str>,
    output_mode: PlaybackOutputMode,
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

    if !path.is_file() {
        return Err(format!(
            "input path is not a readable regular file: {}",
            path.display()
        ));
    }

    console_ctrl::reset();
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
            flac_playback::play(path, device).map_err(|error| error.to_string())
        }
        (true, PlaybackOutputMode::ExplicitShared) => {
            flac_playback::play_shared(path, device).map_err(|error| error.to_string())
        }
        (false, PlaybackOutputMode::ExplicitShared) => {
            media_playback::play_shared(path, device, false).map_err(|error| error.to_string())
        }
        (false, PlaybackOutputMode::PreferExclusive) => {
            match media_playback::play(path, device, false) {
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
                    media_playback::play_shared(path, same_device, false)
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
    use super::{PlaybackOutputMode, should_fallback_to_shared};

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
