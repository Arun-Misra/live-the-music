use std::{
    env,
    error::Error,
    io, process, thread,
    time::{Duration, Instant},
};

mod codec_registry;
mod decoder_check;
mod device_inspection;
mod device_notifications;
mod diagnostics;
mod flac;
mod flac_playback;
mod media_decoder;
mod media_playback;
mod playback_clock;
mod signal;
mod volume;
#[cfg(test)]
mod wav;

#[cfg(test)]
mod output_fallback_tests {
    use super::should_fallback_to_shared;
    #[test]
    fn shared_fallback_is_limited_to_exclusive_mode_or_format_rejection() {
        assert!(should_fallback_to_shared("WASAPI HRESULT 0x88890008"));
        assert!(should_fallback_to_shared("exclusive mode is not allowed"));
        assert!(!should_fallback_to_shared("media decoder failed"));
    }
}

#[cfg(test)]
mod channel_mask_tests {
    use super::channel_mask_for_channels;

    #[test]
    fn mono_and_stereo_use_explicit_windows_speaker_masks() {
        assert_eq!(channel_mask_for_channels(1), Some(0x4));
        assert_eq!(channel_mask_for_channels(2), Some(0x3));
    }

    #[test]
    fn unknown_multichannel_layouts_do_not_get_an_invented_mask() {
        assert_eq!(channel_mask_for_channels(0), None);
        assert_eq!(channel_mask_for_channels(3), None);
        assert_eq!(channel_mask_for_channels(6), None);
    }
}

#[cfg(windows)]
mod console_ctrl {
    use std::{
        io,
        sync::atomic::{AtomicBool, Ordering},
    };

    static INTERRUPTED: AtomicBool = AtomicBool::new(false);

    type HandlerRoutine = Option<unsafe extern "system" fn(u32) -> i32>;

    #[link(name = "Kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: HandlerRoutine, add: i32) -> i32;
    }

    unsafe extern "system" fn handle_console_control(event: u32) -> i32 {
        match event {
            0 | 1 => {
                INTERRUPTED.store(true, Ordering::SeqCst);
                1
            }
            _ => 0,
        }
    }

    pub(crate) fn install() -> io::Result<()> {
        let installed = unsafe { SetConsoleCtrlHandler(Some(handle_console_control), 1) };
        if installed == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    pub(crate) fn check_cancelled() -> io::Result<()> {
        if INTERRUPTED.load(Ordering::SeqCst) {
            Err(io::Error::other("playback cancelled by Ctrl+C"))
        } else {
            Ok(())
        }
    }
}

#[cfg(not(windows))]
mod console_ctrl {
    use std::io;

    pub(crate) fn install() -> io::Result<()> {
        Ok(())
    }

    pub(crate) fn check_cancelled() -> io::Result<()> {
        Ok(())
    }
}

use signal::{CHANNELS, SAMPLE_RATE, SEGMENT_SECONDS, TOTAL_SECONDS, make_pcm};
use wasapi::{
    AudioClient, Device, DeviceEnumerator, Direction, SampleType, ShareMode, StreamMode,
    WaveFormat, initialize_mta,
};

// The CLI binary compiles the playback modules independently of the library facade.
// It has no UI observer, so lifecycle notifications are intentionally ignored here.
pub(crate) fn notify_playback_started(_sample_rate_hz: u32, _channels: usize) {}
#[allow(dead_code)]
pub(crate) fn notify_playback_position(_position_ms: u64) {}
#[allow(dead_code)]
pub(crate) fn notify_playback_paused() {}
#[allow(dead_code)]
pub(crate) fn notify_playback_resumed() {}
pub(crate) fn handle_pause_state(
    _audio_client: &wasapi::AudioClient,
    _device: &wasapi::Device,
    _pipeline: &str,
    _paused: &mut bool,
) -> Result<(), Box<dyn std::error::Error>> {
    Ok(())
}

pub(crate) fn channel_mask_for_channels(channels: usize) -> Option<u32> {
    match channels {
        1 => Some(0x4), // SPEAKER_FRONT_CENTER
        2 => Some(0x3), // SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT
        _ => None,
    }
}

fn main() {
    if let Err(error) = console_ctrl::install() {
        eprintln!("WARNING: could not install the Ctrl+C handler: {error}");
    }
    if let Err(error) = run() {
        if diagnostics::is_endpoint_invalidated_error(error.as_ref()) {
            report_endpoint_recovery_candidates();
        }
        let command = env::args().nth(1).unwrap_or_else(|| "list".to_string());
        diagnostics::emit_error(&command, error.as_ref());
        eprintln!("ERROR: {error}");
        process::exit(1);
    }
}

fn report_endpoint_recovery_candidates() {
    if let Err(error) = initialize_mta().ok() {
        diagnostics::emit_event(
            "endpoint_recovery_scan_failed",
            &[(
                "reason",
                format!("COM MTA initialization failed: {error:?}"),
            )],
        );
        return;
    }
    let enumerator = match DeviceEnumerator::new() {
        Ok(enumerator) => enumerator,
        Err(error) => {
            diagnostics::emit_event(
                "endpoint_recovery_scan_failed",
                &[(
                    "reason",
                    format!("could not create device enumerator: {error:?}"),
                )],
            );
            return;
        }
    };
    let default_id = enumerator
        .get_default_device(&Direction::Render)
        .ok()
        .and_then(|device| device.get_id().ok());
    let collection = match enumerator.get_device_collection(&Direction::Render) {
        Ok(collection) => collection,
        Err(error) => {
            diagnostics::emit_event(
                "endpoint_recovery_scan_failed",
                &[(
                    "reason",
                    format!("could not enumerate render endpoints: {error:?}"),
                )],
            );
            return;
        }
    };
    let count = match collection.get_nbr_devices() {
        Ok(count) => count,
        Err(error) => {
            diagnostics::emit_event(
                "endpoint_recovery_scan_failed",
                &[(
                    "reason",
                    format!("could not count render endpoints: {error:?}"),
                )],
            );
            return;
        }
    };

    let mut candidates = 0_usize;
    for index in 0..count {
        let device = match collection.get_device_at_index(index) {
            Ok(device) => device,
            Err(error) => {
                diagnostics::emit_event(
                    "endpoint_recovery_candidate_skipped",
                    &[
                        ("index", index.to_string()),
                        ("reason", format!("could not open endpoint: {error:?}")),
                    ],
                );
                continue;
            }
        };
        let state = match device.get_state() {
            Ok(state) if format!("{state:?}") == "Active" => format!("{state:?}"),
            Ok(_) => continue,
            Err(error) => {
                diagnostics::emit_event(
                    "endpoint_recovery_candidate_skipped",
                    &[
                        ("index", index.to_string()),
                        (
                            "reason",
                            format!("could not query endpoint state: {error:?}"),
                        ),
                    ],
                );
                continue;
            }
        };
        let name = device
            .get_friendlyname()
            .unwrap_or_else(|_| "<unavailable>".to_string());
        let id = device
            .get_id()
            .unwrap_or_else(|_| "<unavailable>".to_string());
        candidates += 1;
        diagnostics::emit_event(
            "endpoint_recovery_candidate",
            &[
                ("endpoint_name", name),
                ("endpoint_id", id.clone()),
                ("state", state),
                (
                    "is_default",
                    (default_id.as_deref() == Some(id.as_str())).to_string(),
                ),
                (
                    "selection_policy",
                    "candidate only; no automatic endpoint switch".to_string(),
                ),
            ],
        );
    }
    diagnostics::emit_event(
        "endpoint_recovery_scan_completed",
        &[
            ("active_candidate_count", candidates.to_string()),
            ("automatic_rebind", "false".to_string()),
        ],
    );
}

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("list");

    if command == "decode-check" {
        let path = args.get(1).ok_or_else(|| {
            io::Error::other("missing media path; usage: cargo run -- decode-check <path>")
        })?;
        return decoder_check::run(std::path::Path::new(path));
    }

    initialize_mta()
        .ok()
        .map_err(|e| io::Error::other(format!("COM MTA initialization failed: {e:?}")))?;

    let _device_notification_monitor =
        match device_notifications::DeviceNotificationMonitor::start() {
            Ok(monitor) => Some(monitor),
            Err(error) => {
                diagnostics::emit_event(
                    "audio_device_notifications_unavailable",
                    &[("reason", error.to_string())],
                );
                eprintln!("WARNING: native audio device notifications are unavailable: {error}");
                None
            }
        };
    let enumerator = DeviceEnumerator::new()?;

    match command {
        "list" => list_devices(&enumerator),
        "device-format" => {
            let filter = args.get(1).map(String::as_str);
            let device = choose_device(&enumerator, filter)?;
            device_inspection::print_endpoint_formats(&device)
        }
        "waveout-probe" => {
            let filter = args.get(1).map(String::as_str);
            device_inspection::probe_waveout_formats(filter)
        }
        "probe" => {
            let filter = args.get(1).map(String::as_str);
            let device = choose_device(&enumerator, filter)?;
            probe_exclusive_pcm_formats(&device)
        }
        "play" => {
            let filter = args.get(1).map(String::as_str);
            let device = choose_device(&enumerator, filter)?;
            play_diagnostic(device)
        }
        "lifecycle" => {
            let filter = args.get(1).map(String::as_str);
            let device = choose_device(&enumerator, filter)?;
            run_lifecycle_test(device)
        }
        "lifecycle-stress" => {
            let filter = args.get(1).map(String::as_str);
            let iterations = args
                .get(2)
                .map(|value| value.parse::<usize>())
                .transpose()
                .map_err(|error| io::Error::other(format!("invalid iteration count: {error}")))?
                .unwrap_or(10);
            if !(1..=20).contains(&iterations) {
                return Err(io::Error::other(
                    "lifecycle stress iterations must be between 1 and 20",
                )
                .into());
            }
            for iteration in 1..=iterations {
                console_ctrl::check_cancelled()?;
                println!("\nShared-mode lifecycle stress iteration {iteration}/{iterations}");
                let device = choose_device(&enumerator, filter)?;
                run_lifecycle_test(device)?;
            }
            println!(
                "Lifecycle stress passed: {iterations} complete pause/resume and stop/reset/restart cycles."
            );
            Ok(())
        }
        "flac" => {
            let path = args.get(1).ok_or_else(|| {
                io::Error::other("missing FLAC path; usage: cargo run -- flac <path.flac> [device]")
            })?;
            let filter = args.get(2).map(String::as_str);
            let device = choose_device(&enumerator, filter)?;
            let endpoint_id = device.get_id()?;
            match flac_playback::play(std::path::Path::new(path), device) {
                Ok(()) => Ok(()),
                Err(error) if filter.is_none() && should_fallback_to_shared(&error.to_string()) => {
                    diagnostics::emit_event(
                        "default_output_shared_fallback",
                        &[
                            ("pipeline", "flac".to_string()),
                            ("endpoint_id", endpoint_id.clone()),
                            ("exclusive_error", error.to_string()),
                            (
                                "reason",
                                "Windows default endpoint rejected the exact exclusive PCM format; retrying through explicit shared-mode float32 conversion"
                                    .to_string(),
                            ),
                        ],
                    );
                    let retry_device = choose_device(&enumerator, Some(&endpoint_id))?;
                    flac_playback::play_shared(std::path::Path::new(path), retry_device)
                }
                Err(error) => Err(error),
            }
        }
        "flac-shared" => {
            let path = args.get(1).ok_or_else(|| {
                io::Error::other(
                    "missing FLAC path; usage: cargo run -- flac-shared <path.flac> [device]",
                )
            })?;
            let filter = args.get(2).map(String::as_str);
            let device = choose_device(&enumerator, filter)?;
            flac_playback::play_shared(std::path::Path::new(path), device)
        }
        "flac-lifecycle" => {
            let path = args.get(1).ok_or_else(|| {
                io::Error::other(
                    "missing FLAC path; usage: cargo run -- flac-lifecycle <path.flac> [device]",
                )
            })?;
            let filter = args.get(2).map(String::as_str);
            let device = choose_device(&enumerator, filter)?;
            flac_playback::play_lifecycle(std::path::Path::new(path), device)
        }
        "flac-stress" => {
            let path = args.get(1).ok_or_else(|| {
                io::Error::other(
                    "missing FLAC path; usage: cargo run -- flac-stress <path.flac> [device] [iterations]",
                )
            })?;
            let filter = args.get(2).map(String::as_str);
            let iterations = args
                .get(3)
                .map(|value| value.parse::<usize>())
                .transpose()
                .map_err(|error| io::Error::other(format!("invalid iteration count: {error}")))?
                .unwrap_or(3);
            if !(1..=10).contains(&iterations) {
                return Err(io::Error::other("stress iterations must be between 1 and 10").into());
            }
            for iteration in 1..=iterations {
                println!("\nFLAC stress iteration {iteration}/{iterations}");
                let device = choose_device(&enumerator, filter)?;
                flac_playback::play_lifecycle(std::path::Path::new(path), device)?;
            }
            println!(
                "FLAC stress test passed: {iterations} consecutive playback and pause/resume sessions completed."
            );
            Ok(())
        }
        "flac-soak" => {
            let path = args.get(1).ok_or_else(|| {
                io::Error::other(
                    "missing FLAC path; usage: cargo run -- flac-soak <path.flac> [device] [minutes]",
                )
            })?;
            let filter = args.get(2).map(String::as_str);
            let minutes = args
                .get(3)
                .map(|value| value.parse::<u64>())
                .transpose()
                .map_err(|error| io::Error::other(format!("invalid soak duration: {error}")))?
                .unwrap_or(30);
            if !(1..=30).contains(&minutes) {
                return Err(
                    io::Error::other("soak duration must be between 1 and 30 minutes").into(),
                );
            }

            let started = Instant::now();
            let target_duration = Duration::from_secs(minutes * 60);
            let mut sessions = 0_u32;
            while started.elapsed() < target_duration {
                console_ctrl::check_cancelled()?;
                sessions += 1;
                println!(
                    "\\nFLAC soak session {sessions} (elapsed {:.1}s; target {minutes} min)",
                    started.elapsed().as_secs_f64()
                );
                let device = choose_device(&enumerator, filter)?;
                flac_playback::play(std::path::Path::new(path), device)?;
            }
            println!(
                "FLAC session soak completed: {sessions} full playback sessions in {:.1}s (target {minutes} min).",
                started.elapsed().as_secs_f64()
            );
            Ok(())
        }
        "flac-continuous-soak" => {
            let path = args.get(1).ok_or_else(|| {
                io::Error::other(
                    "missing FLAC path; usage: cargo run -- flac-continuous-soak <path.flac> [device] [minutes]",
                )
            })?;
            let filter = args.get(2).map(String::as_str);
            let minutes = args
                .get(3)
                .map(|value| value.parse::<u64>())
                .transpose()
                .map_err(|error| io::Error::other(format!("invalid soak duration: {error}")))?
                .unwrap_or(1);
            if !(1..=30).contains(&minutes) {
                return Err(io::Error::other(
                    "continuous soak duration must be between 1 and 30 minutes",
                )
                .into());
            }
            let device = choose_device(&enumerator, filter)?;
            flac_playback::soak_continuous(
                std::path::Path::new(path),
                device,
                Duration::from_secs(minutes * 60),
            )
        }
        "media" => {
            let path = args.get(1).ok_or_else(|| {
                io::Error::other("missing media path; usage: cargo run -- media <path> [device]")
            })?;
            let filter = args.get(2).map(String::as_str);
            let device = choose_device(&enumerator, filter)?;
            let endpoint_id = device.get_id()?;
            match media_playback::play(std::path::Path::new(path), device, false) {
                Ok(()) => Ok(()),
                Err(error) if filter.is_none() && should_fallback_to_shared(&error.to_string()) => {
                    diagnostics::emit_event(
                        "default_output_shared_fallback",
                        &[
                            ("pipeline", "decoded_media".to_string()),
                            ("endpoint_id", endpoint_id.clone()),
                            ("exclusive_error", error.to_string()),
                            (
                                "reason",
                                "Windows default endpoint rejected exclusive PCM output; retrying through shared-mode float32 output with Windows mixer conversion"
                                    .to_string(),
                            ),
                        ],
                    );
                    let retry_device = choose_device(&enumerator, Some(&endpoint_id))?;
                    media_playback::play_shared(std::path::Path::new(path), retry_device, false)
                }
                Err(error) => Err(error),
            }
        }
        "media-shared" | "media-shared-lifecycle" => {
            let path = args.get(1).ok_or_else(|| {
                io::Error::other(
                    "missing media path; usage: cargo run -- media-shared <path> [device]",
                )
            })?;
            let filter = args.get(2).map(String::as_str);
            let device = choose_device(&enumerator, filter)?;
            media_playback::play_shared(
                std::path::Path::new(path),
                device,
                command == "media-shared-lifecycle",
            )
        }
        "media-shared-stress" => {
            let path = args.get(1).ok_or_else(|| {
                io::Error::other(
                    "missing media path; usage: cargo run -- media-shared-stress <path> [device] [iterations]",
                )
            })?;
            let filter = args.get(2).map(String::as_str);
            let iterations = args
                .get(3)
                .map(|value| value.parse::<usize>())
                .transpose()
                .map_err(|error| io::Error::other(format!("invalid iteration count: {error}")))?
                .unwrap_or(3);
            if !(1..=10).contains(&iterations) {
                return Err(io::Error::other(
                    "shared media stress iterations must be between 1 and 10",
                )
                .into());
            }
            for iteration in 1..=iterations {
                console_ctrl::check_cancelled()?;
                println!("\nShared media stress iteration {iteration}/{iterations}");
                let device = choose_device(&enumerator, filter)?;
                media_playback::play_shared(std::path::Path::new(path), device, false)?;
            }
            println!("Shared media stress passed: {iterations} complete playback sessions.");
            Ok(())
        }
        "media-lifecycle" => {
            let path = args.get(1).ok_or_else(|| {
                io::Error::other(
                    "missing media path; usage: cargo run -- media-lifecycle <path> [device]",
                )
            })?;
            let filter = args.get(2).map(String::as_str);
            let device = choose_device(&enumerator, filter)?;
            media_playback::play(std::path::Path::new(path), device, true)
        }
        "media-stress" => {
            let path = args.get(1).ok_or_else(|| {
                io::Error::other(
                    "missing media path; usage: cargo run -- media-stress <path> [device] [iterations]",
                )
            })?;
            let filter = args.get(2).map(String::as_str);
            let iterations = args
                .get(3)
                .map(|value| value.parse::<usize>())
                .transpose()
                .map_err(|error| io::Error::other(format!("invalid iteration count: {error}")))?
                .unwrap_or(3);
            if !(1..=10).contains(&iterations) {
                return Err(io::Error::other("stress iterations must be between 1 and 10").into());
            }
            for iteration in 1..=iterations {
                println!("\nMedia stress iteration {iteration}/{iterations}");
                let device = choose_device(&enumerator, filter)?;
                media_playback::play(std::path::Path::new(path), device, false)?;
            }
            println!(
                "Media stress test passed: {iterations} consecutive playback sessions completed."
            );
            Ok(())
        }
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        other => {
            print_help();
            Err(io::Error::other(format!("unknown command: {other}")).into())
        }
    }
}

fn print_help() {
    println!("LiveTheMusic standalone WASAPI audio POC");
    println!("  cargo run -- list");
    println!("  cargo run -- device-format [device name substring]");
    println!("  cargo run -- waveout-probe [legacy waveOut device name substring]");
    println!("  cargo run -- probe [\"device name substring\"]");
    println!("  cargo run -- play");
    println!("  cargo run -- play \"device name substring\"");
    println!("  cargo run -- lifecycle [\"device name substring\"]");
    println!("  cargo run -- lifecycle-stress [\"device name substring\"] [iterations]");
    println!("  cargo run -- flac \"path to file.flac\" [\"device name substring\"]");
    println!("  cargo run -- flac-shared \"path to file.flac\" [\"device name substring\"]");
    println!("  cargo run -- flac-lifecycle \"path to file.flac\" [\"device name substring\"]");
    println!(
        "  cargo run -- flac-stress \"path to file.flac\" [\"device name substring\"] [iterations]"
    );
    println!(
        "  cargo run -- flac-soak \"path to file.flac\" [\"device name substring\"] [minutes]"
    );
    println!("  cargo run -- flac-continuous-soak <path.flac> [device] [minutes]");
    println!("  cargo run -- decode-check \"path to audio file\"");
    println!(
        "  cargo run -- media-shared \"path to AAC or Opus file\" [\"device name substring\"]"
    );
    println!(
        "  cargo run -- media-shared-lifecycle \"path to AAC or Opus file\" [\"device name substring\"]"
    );
    println!(
        "  cargo run -- media-shared-stress \"path to AAC or Opus file\" [\"device name substring\"] [iterations]"
    );
    println!("  cargo run -- media \"path to AAC or Opus file\" [\"device name substring\"]");
    println!(
        "  cargo run -- media-lifecycle \"path to AAC or Opus file\" [\"device name substring\"]"
    );
    println!(
        "  cargo run -- media-stress \"path to AAC or Opus file\" [\"device name substring\"] [iterations]"
    );
    println!();
    println!(
        "The device-format command reports the WASAPI shared mix format and PKEY_AudioEngine_DeviceFormat; neither is an exclusive-mode capability list."
    );
    println!(
        "The waveout-probe command compares legacy WinMM WAVE_FORMAT_QUERY and WAVE_FORMAT_DIRECT_QUERY results; its device IDs are not WASAPI endpoint IDs."
    );
    println!(
        "The probe command checks exact exclusive S16/S24 stereo format candidates; a positive probe is not an initialized stream."
    );
    println!("The play diagnostic uses shared-mode WASAPI and a 48 kHz stereo float stream.");
    println!(
        "It plays 2-second sections: left 440 Hz, right 880 Hz, both, silence, low-level impulse."
    );
    println!("The lifecycle test exercises pause/resume without reset, then stop-reset-restart.");
    println!(
        "The lifecycle-stress command repeats shared-mode pause/resume and stop/reset/restart cycles (1 to 20 times; default 10)."
    );
    println!(
        "The flac command decodes FLAC natively and requests exact-format WASAPI exclusive playback."
    );
    println!(
        "The flac-shared command explicitly converts stereo S16/S24 FLAC to float32 and uses shared-mode Windows mixer conversion; it is not source-native or bit-perfect."
    );
    println!(
        "The flac-lifecycle command additionally pauses and resumes the exclusive stream once."
    );
    println!(
        "The flac-stress command repeats FLAC playback sessions with a pause/resume cycle (1 to 10 times; default 3)."
    );
    println!(
        "The flac-soak command repeats full FLAC sessions for at least the target duration (1 to 30 minutes; default 30), reopening the stream between sessions."
    );
    println!(
        "The flac-continuous-soak command checksum-verifies a bounded FLAC fixture, then repeats its decoded PCM through one continuously open exclusive stream (1 to 30 minutes; default 1)."
    );
    println!(
        "The decode-check command probes and decodes supported audio without opening an output device."
    );
    println!(
        "The media command plays decoded stereo PCM through exact-format WASAPI exclusive output, preferring float32 and explicitly converting to packed S24 if required."
    );
    println!("The media-lifecycle command additionally pauses and resumes once.");
    println!(
        "The media-shared command explicitly uses shared-mode float32 output with Windows mixer autoconversion; it is never selected automatically."
    );
    println!("The media-shared-lifecycle command additionally pauses and resumes once.");
    println!(
        "The media-shared-stress command repeats shared-mode playback sessions (1 to 10 times; default 3)."
    );
    println!(
        "The media-stress command repeats complete output sessions (1 to 10 times; default 3)."
    );
}

fn list_devices(enumerator: &DeviceEnumerator) -> Result<(), Box<dyn Error>> {
    let collection = enumerator.get_device_collection(&Direction::Render)?;
    let count = collection.get_nbr_devices()?;

    println!("Active render endpoints: {count}");
    for index in 0..count {
        let device = collection.get_device_at_index(index)?;
        let name = device.get_friendlyname()?;
        let id = device.get_id()?;
        let state = device.get_state()?;
        println!("[{index}] {name}");
        println!("    ID: {id}");
        println!("    State: {state:?}");
    }

    let default = enumerator.get_default_device(&Direction::Render)?;
    println!();
    println!("Default console render endpoint:");
    println!("    Name: {}", default.get_friendlyname()?);
    println!("    ID: {}", default.get_id()?);
    Ok(())
}

fn probe_exclusive_pcm_formats(device: &Device) -> Result<(), Box<dyn Error>> {
    let endpoint_name = device.get_friendlyname()?;
    let endpoint_id = device.get_id()?;
    let client: AudioClient = device.get_iaudioclient()?;
    let mix_format = client.get_mixformat()?;

    println!("Exclusive PCM format probe (capability check only; no stream is initialized)");
    println!("Endpoint: {endpoint_name}");
    println!("Endpoint ID: {endpoint_id}");
    println!("Windows shared-mode mix format: {mix_format:?}");
    println!("Probe mode: WASAPI exclusive, stereo integer PCM");
    println!(
        "An exact-match result is not proof that a later stream initialization or playback succeeds."
    );
    println!();
    println!("Sample rate | Bit depth | Probe result");
    println!("------------|-----------|-------------");

    'rates: for sample_rate in [44_100_u32, 48_000, 88_200, 96_000, 176_400, 192_000] {
        for bits in [16_u16, 24_u16] {
            let format = WaveFormat::new(
                usize::from(bits),
                usize::from(bits),
                &SampleType::Int,
                sample_rate as usize,
                2,
                channel_mask_for_channels(2),
            );
            let result = match client.is_supported(&format, &ShareMode::Exclusive) {
                Ok(None) => "exact format probe accepted".to_string(),
                Ok(Some(alternative)) => {
                    format!("not exact; suggested alternative: {alternative:?}")
                }
                Err(error) if format!("{error:?}").contains("0x8889000E") => {
                    "exclusive mode not allowed (HRESULT 0x8889000E); format candidates were not tested".to_string()
                }
                Err(error) => format!("rejected / probe error: {error:?}"),
            };
            let exclusive_mode_unavailable = result.contains("0x8889000E");
            println!("{sample_rate:>11} | {bits:>9} | {result}");
            let outcome = if result == "exact format probe accepted" {
                "exact_match_accepted"
            } else if result.starts_with("not exact;") {
                "alternative_suggested"
            } else if exclusive_mode_unavailable {
                "exclusive_mode_unavailable"
            } else {
                "rejected_or_probe_error"
            };
            diagnostics::emit_event(
                "exclusive_format_probe",
                &[
                    ("endpoint_name", endpoint_name.clone()),
                    ("endpoint_id", endpoint_id.clone()),
                    ("share_mode", "exclusive".to_string()),
                    ("timing_mode", "not_initialized".to_string()),
                    ("sample_rate_hz", sample_rate.to_string()),
                    ("channels", "2".to_string()),
                    ("sample_format", format!("signed_integer_{bits}")),
                    ("result", outcome.to_string()),
                    ("detail", result),
                ],
            );
            if exclusive_mode_unavailable {
                println!(
                    "Exclusive mode is unavailable for this endpoint/configuration; remaining format candidates were not tested."
                );
                break 'rates;
            }
        }
    }

    Ok(())
}

pub(crate) fn check_selected_endpoint_notification(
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
            ))
            .into())
        }
        Err(error) => {
            let invalidated = diagnostics::is_endpoint_invalidated_error(&error);
            diagnostics::emit_event(
                if invalidated {
                    "render_endpoint_invalidated"
                } else {
                    "render_endpoint_state_check_failed"
                },
                &[
                    ("pipeline", pipeline.to_string()),
                    ("endpoint_name", name.clone()),
                    ("endpoint_id", id.clone()),
                    ("error", format!("{error:?}")),
                    (
                        "recovery_action",
                        "stop using this endpoint client; select an active endpoint and start a fresh playback session".to_string(),
                    ),
                ],
            );
            Err(io::Error::other(format!(
                "{} selected render endpoint '{name}' ({id}) state: {error:?}; stop using this endpoint client and start a fresh playback session on an active endpoint",
                if invalidated {
                    "selected render endpoint was invalidated while querying"
                } else {
                    "failed to query"
                }
            ))
            .into())
        }
    }
}

fn should_fallback_to_shared(error_message: &str) -> bool {
    let message = error_message.to_ascii_lowercase();
    message.contains("0x88890008")
        || message.contains("0x8889000e")
        || message.contains("exclusive mode is not allowed")
}

fn choose_device(
    enumerator: &DeviceEnumerator,
    filter: Option<&str>,
) -> Result<Device, Box<dyn Error>> {
    let Some(filter) = filter else {
        let device = enumerator.get_default_device(&Direction::Render)?;
        println!(
            "Using default console endpoint: {}",
            device.get_friendlyname()?
        );
        println!("Endpoint ID: {}", device.get_id()?);
        return Ok(device);
    };

    let collection = enumerator.get_device_collection(&Direction::Render)?;
    for index in 0..collection.get_nbr_devices()? {
        let device = collection.get_device_at_index(index)?;
        let name = device.get_friendlyname()?;
        let id = device.get_id()?;
        if name.to_lowercase().contains(&filter.to_lowercase()) || id.eq_ignore_ascii_case(filter) {
            println!("Using selected endpoint: {name}");
            println!("Endpoint ID: {id}");
            return Ok(device);
        }
    }

    Err(io::Error::other(format!(
        "no render endpoint name or ID matched '{filter}'; run cargo run -- list and choose explicitly"
    ))
    .into())
}

pub(crate) fn open_shared_float_stream(
    device: &Device,
) -> Result<(AudioClient, wasapi::AudioRenderClient, wasapi::Handle), Box<dyn Error>> {
    let mut audio_client: AudioClient = device.get_iaudioclient()?;
    let mix_format = audio_client.get_mixformat()?;
    let desired_format = WaveFormat::new(
        32,
        32,
        &SampleType::Float,
        SAMPLE_RATE as usize,
        CHANNELS,
        channel_mask_for_channels(CHANNELS),
    );
    let (default_period, minimum_period) = audio_client.get_device_period()?;

    println!("Device shared-mode mix format: {mix_format:?}");
    println!("Requested application stream format: {desired_format:?}");
    println!("Requested sample rate: {SAMPLE_RATE} Hz; channels: {CHANNELS}; format: float32");
    println!("Device period: default={default_period} x 100ns, minimum={minimum_period} x 100ns");

    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: default_period,
    };
    audio_client.initialize_client(&desired_format, &Direction::Render, &mode)?;

    let event = audio_client.set_get_eventhandle()?;
    let render_client = audio_client.get_audiorenderclient()?;
    Ok((audio_client, render_client, event))
}

fn play_diagnostic(device: Device) -> Result<(), Box<dyn Error>> {
    let (audio_client, render_client, event) = open_shared_float_stream(&device)?;
    let endpoint_name = device.get_friendlyname()?;
    let endpoint_id = device.get_id()?;
    println!("Requested block alignment: 8 bytes per stereo float32 frame");
    println!("Opening shared-mode event-driven stream; automatic conversion enabled.");

    let initial_frames = audio_client.get_available_space_in_frames()? as usize;
    let mut frame_cursor = 0_u64;

    if initial_frames > 0 {
        let pcm = make_pcm(initial_frames, frame_cursor);
        render_client.write_to_device(initial_frames, &pcm, None)?;
        frame_cursor += initial_frames as u64;
    }

    audio_client.start_stream()?;
    println!("Diagnostic started. Keep volume low; the impulse section includes a brief click.");
    diagnostics::emit_event(
        "diagnostic_playback_started",
        &[
            ("endpoint_name", endpoint_name.clone()),
            ("endpoint_id", endpoint_id.clone()),
            ("share_mode", "shared".to_string()),
            ("timing_mode", "event_driven".to_string()),
            ("sample_rate_hz", SAMPLE_RATE.to_string()),
            ("channels", CHANNELS.to_string()),
            ("sample_format", "float32".to_string()),
        ],
    );

    let started = Instant::now();
    let total_frames = SAMPLE_RATE as u64 * TOTAL_SECONDS;
    let mut last_section = u64::MAX;
    let mut last_endpoint_check = Instant::now();

    let playback_result = (|| -> Result<(), Box<dyn Error>> {
        while frame_cursor < total_frames {
            console_ctrl::check_cancelled()?;
            if last_endpoint_check.elapsed() >= Duration::from_secs(5) {
                check_selected_endpoint_active(&device, "signal_diagnostic")?;
                last_endpoint_check = Instant::now();
            }

            if let Err(error) = event.wait_for_event(1000) {
                return Err(
                    io::Error::other(format!("WASAPI event wait failed: {error:?}")).into(),
                );
            }
            check_selected_endpoint_notification(&device, "signal_diagnostic")?;

            let elapsed_section = (frame_cursor / SAMPLE_RATE as u64) / SEGMENT_SECONDS;
            if elapsed_section != last_section {
                last_section = elapsed_section;
                match elapsed_section {
                    0 => println!("0–2s: LEFT only, 440 Hz"),
                    1 => println!("2–4s: RIGHT only, 880 Hz"),
                    2 => println!("4–6s: stereo, left 440 Hz + right 880 Hz"),
                    3 => println!("6–8s: silence"),
                    4 => println!("8–10s: low-level impulse at the start, then silence"),
                    _ => {}
                }
            }

            let available = audio_client.get_available_space_in_frames()? as usize;
            if available == 0 {
                continue;
            }
            let remaining = (total_frames - frame_cursor) as usize;
            let frames_to_write = available.min(remaining);
            let pcm = make_pcm(frames_to_write, frame_cursor);
            render_client.write_to_device(frames_to_write, &pcm, None)?;
            frame_cursor += frames_to_write as u64;
        }

        thread::sleep(Duration::from_millis(150));
        Ok(())
    })();

    // Always attempt to stop the stream, including on cancellation, device loss,
    // buffer failures, and render errors.
    let stop_result = audio_client.stop_stream();
    if let Err(error) = playback_result {
        diagnostics::emit_event(
            "diagnostic_playback_stopping_after_error",
            &[
                ("endpoint_name", endpoint_name.clone()),
                ("endpoint_id", endpoint_id.clone()),
                ("error", error.to_string()),
            ],
        );
        if let Err(stop_error) = stop_result {
            diagnostics::emit_event(
                "stream_cleanup_failed",
                &[
                    ("pipeline", "signal_diagnostic".to_string()),
                    ("operation", "stop_stream".to_string()),
                    ("endpoint_name", endpoint_name),
                    ("endpoint_id", endpoint_id),
                    ("error", format!("{stop_error:?}")),
                ],
            );
        }
        return Err(error);
    }
    stop_result.map_err(|error| {
        io::Error::other(format!(
            "WASAPI stop failed after signal diagnostic: {error:?}"
        ))
    })?;

    println!(
        "Diagnostic completed in {:.2}s.",
        started.elapsed().as_secs_f64()
    );
    diagnostics::emit_event(
        "diagnostic_playback_completed",
        &[
            ("endpoint_name", endpoint_name),
            ("endpoint_id", endpoint_id),
            ("frames_written", frame_cursor.to_string()),
            (
                "elapsed_seconds",
                format!("{:.3}", started.elapsed().as_secs_f64()),
            ),
            ("result", "success".to_string()),
        ],
    );
    Ok(())
}

fn run_lifecycle_test(device: Device) -> Result<(), Box<dyn Error>> {
    let (audio_client, render_client, event) = open_shared_float_stream(&device)?;
    println!("Lifecycle test: pause/resume without reset, then stop + reset between tones.");
    println!("Keep volume low. First is left-only 440 Hz; second is right-only 880 Hz.");

    let frames_per_segment = SAMPLE_RATE as u64 * SEGMENT_SECONDS;
    let frames_per_stage = SAMPLE_RATE as u64 / 4;

    for (stage_name, first_frame) in [
        ("left-only 440 Hz", 0_u64),
        ("right-only 880 Hz", frames_per_segment),
    ] {
        check_selected_endpoint_active(&device, "shared_lifecycle")?;
        console_ctrl::check_cancelled()?;
        let target_frame = first_frame + frames_per_stage;
        let initial_frames = audio_client.get_available_space_in_frames()? as usize;
        if initial_frames == 0 {
            return Err(io::Error::other("WASAPI reported no initial render-buffer space").into());
        }

        let frames_to_prefill = initial_frames.min(frames_per_stage as usize);
        let pcm = make_pcm(frames_to_prefill, first_frame);
        render_client.write_to_device(frames_to_prefill, &pcm, None)?;
        let mut frame_cursor = first_frame + frames_to_prefill as u64;

        println!("Starting stage: {stage_name}");
        audio_client.start_stream()?;

        let stage_result: Result<(), Box<dyn Error>> = (|| {
            let mut pause_resume_tested = false;
            let pause_at_frame = first_frame + frames_per_stage / 2;
            while frame_cursor < target_frame {
                console_ctrl::check_cancelled()?;
                event.wait_for_event(1000).map_err(|error| {
                    io::Error::other(format!(
                        "WASAPI event wait failed during lifecycle test: {error:?}"
                    ))
                })?;
                check_selected_endpoint_notification(&device, "shared_lifecycle")?;

                let available = audio_client.get_available_space_in_frames()? as usize;
                if available == 0 {
                    continue;
                }
                let remaining = (target_frame - frame_cursor) as usize;
                let frames_to_write = available.min(remaining);
                let pcm = make_pcm(frames_to_write, frame_cursor);
                render_client.write_to_device(frames_to_write, &pcm, None)?;
                frame_cursor += frames_to_write as u64;

                if !pause_resume_tested && frame_cursor >= pause_at_frame {
                    audio_client.stop_stream().map_err(|error| {
                        io::Error::other(format!(
                            "WASAPI pause/stop failed during {stage_name}: {error:?}"
                        ))
                    })?;
                    println!("Paused stream without resetting its queued audio.");
                    thread::sleep(Duration::from_millis(150));
                    audio_client.start_stream().map_err(|error| {
                        io::Error::other(format!(
                            "WASAPI resume/start failed during {stage_name}: {error:?}"
                        ))
                    })?;
                    println!("Resumed stream without resetting its queued audio.");
                    pause_resume_tested = true;
                }
            }

            thread::sleep(Duration::from_millis(100));
            Ok(())
        })();

        let stop_result = audio_client.stop_stream();
        let reset_result = audio_client.reset_stream();

        if let Err(stage_error) = stage_result {
            if let Err(error) = stop_result {
                diagnostics::emit_event(
                    "stream_cleanup_failed",
                    &[
                        ("pipeline", "shared_lifecycle".to_string()),
                        ("stage", stage_name.to_string()),
                        ("operation", "stop_stream".to_string()),
                        ("error", format!("{error:?}")),
                    ],
                );
            }
            if let Err(error) = reset_result {
                diagnostics::emit_event(
                    "stream_cleanup_failed",
                    &[
                        ("pipeline", "shared_lifecycle".to_string()),
                        ("stage", stage_name.to_string()),
                        ("operation", "reset_stream".to_string()),
                        ("error", format!("{error:?}")),
                    ],
                );
            }
            return Err(stage_error);
        }
        stop_result.map_err(|error| {
            io::Error::other(format!("WASAPI stop failed after {stage_name}: {error:?}"))
        })?;
        reset_result.map_err(|error| {
            io::Error::other(format!(
                "WASAPI reset/flush failed after {stage_name}: {error:?}"
            ))
        })?;
        println!("Stopped and reset successfully after {stage_name}.");
    }

    println!(
        "Lifecycle test passed: start → write → pause → resume → stop → reset → restart → stop → reset."
    );
    Ok(())
}
