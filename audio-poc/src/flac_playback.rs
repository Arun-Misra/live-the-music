use std::{
    collections::VecDeque,
    error::Error,
    io,
    path::Path,
    sync::mpsc::Receiver,
    thread,
    time::{Duration, Instant},
};

use wasapi::{
    AudioClient, AudioRenderClient, Device, Direction, SampleType, ShareMode, StreamMode,
    WaveFormat,
};

use crate::flac::{
    self, DecodeMessage, FlacInfo, PcmChunk, PcmFormat, receive_message, spawn_decoder,
};

const INITIAL_PREBUFFER_CHUNKS: usize = 3;
const DECODE_WAIT: Duration = Duration::from_millis(25);

pub(crate) fn play(path: &Path, device: Device) -> Result<(), Box<dyn Error>> {
    play_from(path, device, 0)
}

pub(crate) fn play_from(
    path: &Path,
    device: Device,
    start_position_ms: u64,
) -> Result<(), Box<dyn Error>> {
    play_inner(path, device, false, start_position_ms)
}

pub(crate) fn play_lifecycle(path: &Path, device: Device) -> Result<(), Box<dyn Error>> {
    play_inner(path, device, true, 0)
}

/// Explicit shared-mode fallback for endpoints that do not permit exclusive mode.
/// Converts source S16/S24 integer PCM to float32 and lets the Windows shared mixer
/// perform any required mix-format conversion. This is intentionally separate from
/// source-native exclusive playback and never runs automatically.
pub(crate) fn play_shared(path: &Path, device: Device) -> Result<(), Box<dyn Error>> {
    play_shared_from(path, device, 0)
}

pub(crate) fn play_shared_from(
    path: &Path,
    device: Device,
    start_position_ms: u64,
) -> Result<(), Box<dyn Error>> {
    flac::ensure_file_is_bounded(path)?;
    let (receiver, worker) = flac::spawn_decoder_from(path.to_path_buf(), start_position_ms);
    let first_message = match receive_message_cancellable(&receiver, Duration::from_secs(10)) {
        Ok(Some(message)) => message,
        Ok(None) => {
            drop(receiver);
            let _ = worker.join();
            return Err(io::Error::other("timed out waiting for FLAC stream metadata").into());
        }
        Err(error) => {
            drop(receiver);
            let _ = worker.join();
            return Err(error.into());
        }
    };
    let info = match first_message {
        DecodeMessage::Info(info) => info,
        DecodeMessage::Error(error) => {
            drop(receiver);
            let _ = worker.join();
            return Err(io::Error::other(error).into());
        }
        _ => {
            drop(receiver);
            let _ = worker.join();
            return Err(io::Error::other("FLAC decoder did not send metadata first").into());
        }
    };

    if info.channels != 2 || !matches!(info.bits_per_sample, 16 | 24) {
        drop(receiver);
        let _ = worker.join();
        return Err(io::Error::other(format!(
            "explicit shared FLAC fallback currently requires stereo S16/S24 input; received {} channels / {} bits",
            info.channels, info.bits_per_sample
        ))
        .into());
    }

    let endpoint_name = device.get_friendlyname()?;
    let endpoint_id = device.get_id()?;
    let mix_format = {
        let client = device.get_iaudioclient()?;
        client.get_mixformat()?
    };
    println!("Input FLAC: {}", path.display());
    println!(
        "Source PCM: {} Hz / {}-bit integer / {} channels",
        info.sample_rate, info.bits_per_sample, info.channels
    );
    println!("Endpoint shared-mode mix format: {mix_format:?}");
    println!(
        "Explicit fallback: request float32 at {} Hz; Windows shared-mode mixer conversion is enabled. This is not source-native or bit-perfect output.",
        info.sample_rate
    );

    let setup_result: Result<
        (AudioClient, AudioRenderClient, wasapi::Handle, usize),
        Box<dyn Error>,
    > = (|| {
        let mut audio_client: AudioClient = device.get_iaudioclient()?;
        let desired_format = WaveFormat::new(
            32,
            32,
            &SampleType::Float,
            info.sample_rate as usize,
            info.channels,
            crate::channel_mask_for_channels(info.channels),
        );
        let (default_period, minimum_period) = audio_client.get_device_period()?;
        let mode = StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: default_period.max(minimum_period),
        };
        audio_client.initialize_client(&desired_format, &Direction::Render, &mode)?;
        let buffer_frames = audio_client.get_buffer_size()? as usize;
        if buffer_frames == 0 {
            return Err(
                io::Error::other("WASAPI initialized a zero-frame shared render buffer").into(),
            );
        }
        let event = audio_client.set_get_eventhandle()?;
        let render_client = audio_client.get_audiorenderclient()?;
        Ok((audio_client, render_client, event, buffer_frames))
    })();

    let (audio_client, render_client, event, buffer_frames) = match setup_result {
        Ok(setup) => setup,
        Err(error) => {
            drop(receiver);
            let _ = worker.join();
            return Err(error);
        }
    };

    crate::diagnostics::emit_event(
        "shared_flac_fallback_initialized",
        &[
            ("pipeline", "flac_shared_conversion".to_string()),
            ("endpoint_name", endpoint_name.clone()),
            ("endpoint_id", endpoint_id.clone()),
            ("source_sample_rate_hz", info.sample_rate.to_string()),
            ("source_bits_per_sample", info.bits_per_sample.to_string()),
            ("channels", info.channels.to_string()),
            ("output_sample_format", "float32".to_string()),
            ("share_mode", "shared".to_string()),
            ("autoconvert", "true".to_string()),
            ("buffer_frames", buffer_frames.to_string()),
            ("format_status", "shared_stream_initialized".to_string()),
        ],
    );
    crate::diagnostics::emit_track_output_report(&[
        ("pipeline", "flac_shared_conversion".to_string()),
        ("track_path", path.display().to_string()),
        ("endpoint_name", endpoint_name.clone()),
        ("endpoint_id", endpoint_id.clone()),
        ("source_sample_rate_hz", info.sample_rate.to_string()),
        ("source_bits_per_sample", info.bits_per_sample.to_string()),
        ("source_channels", info.channels.to_string()),
        ("decoded_sample_rate_hz", info.sample_rate.to_string()),
        ("decoded_channels", info.channels.to_string()),
        (
            "decoded_sample_format",
            format!("signed_integer_{}", info.bits_per_sample),
        ),
        (
            "shared_device_format_property",
            device
                .get_device_format()
                .map(|format| format!("{format:?}"))
                .unwrap_or_else(|error| format!("unavailable: {error:?}")),
        ),
        (
            "output_format_initialized",
            format!(
                "float32 {} Hz stereo with shared-mode autoconversion",
                info.sample_rate
            ),
        ),
        ("output_sample_format", "float32".to_string()),
        ("share_mode", "shared".to_string()),
        ("timing_mode", "event_driven".to_string()),
        ("buffer_frames", buffer_frames.to_string()),
        (
            "conversion_path",
            "source signed integer PCM to float32; Windows shared mixer conversion enabled"
                .to_string(),
        ),
        (
            "bit_perfect_status",
            "not_verified; shared-mode conversion enabled".to_string(),
        ),
    ]);

    let mut queue = VecDeque::new();
    let mut ended = false;
    let mut current: Option<PcmChunk> = None;
    let mut current_offset_frames = 0_usize;
    let mut stream_started = false;
    let mut stream_paused = false;
    let mut written_frames = 0_u64;
    let mut starvation_events = 0_u64;
    let mut last_endpoint_check = Instant::now();
    let playback_started = Instant::now();
    let mut playback_clock = crate::playback_clock::PlaybackClock::new(&audio_client);

    let playback_result = (|| -> Result<(), Box<dyn Error>> {
        while queue.len() < INITIAL_PREBUFFER_CHUNKS && !ended {
            if !receive_chunk(&receiver, &mut queue, &mut ended, Duration::from_secs(10))? {
                return Err(
                    io::Error::other("timed out prebuffering shared-mode FLAC playback").into(),
                );
            }
        }

        let initial_available = audio_client.get_available_space_in_frames()? as usize;
        if initial_available == 0 {
            return Err(io::Error::other(
                "shared-mode WASAPI render buffer has no available frames",
            )
            .into());
        }
        let (mut bytes, frames, starved) = collect_shared_float_frames(
            &receiver,
            &info,
            &mut queue,
            &mut current,
            &mut current_offset_frames,
            &mut ended,
            initial_available,
            Duration::from_secs(2),
        )?;
        if starved {
            starvation_events += 1;
        }
        if frames == 0 {
            return Err(
                io::Error::other("shared-mode FLAC prebuffer produced no PCM frames").into(),
            );
        }
        crate::volume::apply_playback_volume(&mut bytes, crate::volume::OutputPcmFormat::Float32);
        render_client
            .write_to_device(frames, &bytes, None)
            .map_err(|error| {
                crate::diagnostics::emit_event(
                    "wasapi_buffer_write_failed",
                    &[
                        ("pipeline", "flac_shared_conversion".to_string()),
                        ("buffer_frames", frames.to_string()),
                        ("buffer_bytes", bytes.len().to_string()),
                        ("required_full_packet", "false".to_string()),
                        ("error", format!("{error:?}")),
                    ],
                );
                io::Error::other(format!(
                    "shared-mode FLAC prebuffer write failed: {error:?}"
                ))
            })?;
        written_frames += frames as u64;
        audio_client.start_stream()?;
        stream_started = true;
        crate::notify_playback_started(info.sample_rate, info.channels);
        crate::diagnostics::emit_event(
            "shared_flac_playback_started",
            &[
                ("pipeline", "flac_shared_conversion".to_string()),
                ("endpoint_name", endpoint_name.clone()),
                ("endpoint_id", endpoint_id.clone()),
                ("buffer_frames", buffer_frames.to_string()),
                ("source_sample_rate_hz", info.sample_rate.to_string()),
            ],
        );

        loop {
            crate::console_ctrl::check_cancelled()?;
            event.wait_for_event(1000).map_err(|error| {
                crate::diagnostics::emit_event(
                    "wasapi_render_event_failed",
                    &[
                        ("pipeline", "flac_shared_conversion".to_string()),
                        ("endpoint_name", endpoint_name.clone()),
                        ("endpoint_id", endpoint_id.clone()),
                        ("error", format!("{error:?}")),
                    ],
                );
                io::Error::other(format!("shared-mode FLAC render event failed: {error:?}"))
            })?;
            crate::console_ctrl::check_cancelled()?;
            crate::handle_pause_state(
                &audio_client,
                &device,
                "flac_shared_conversion",
                &mut stream_paused,
            )?;
            if let Some(clock) = playback_clock.as_mut() {
                clock.report_if_due(crate::notify_playback_position);
            }
            crate::check_selected_endpoint_notification(&device, "flac_shared_conversion")?;
            if last_endpoint_check.elapsed() >= Duration::from_secs(5) {
                crate::check_selected_endpoint_active(&device, "flac_shared_conversion")?;
                last_endpoint_check = Instant::now();
            }

            let available = audio_client.get_available_space_in_frames()? as usize;
            if available == 0 {
                continue;
            }
            let (mut bytes, frames, starved) = collect_shared_float_frames(
                &receiver,
                &info,
                &mut queue,
                &mut current,
                &mut current_offset_frames,
                &mut ended,
                available,
                DECODE_WAIT,
            )?;
            if starved {
                starvation_events += 1;
                crate::diagnostics::emit_output_starvation(
                    "native_flac",
                    "shared",
                    info.sample_rate,
                    available,
                    frames,
                    playback_started.elapsed().as_secs_f64(),
                );
            }
            if frames > 0 {
                crate::volume::apply_playback_volume(
                    &mut bytes,
                    crate::volume::OutputPcmFormat::Float32,
                );
                render_client
                    .write_to_device(frames, &bytes, None)
                    .map_err(|error| {
                        crate::diagnostics::emit_event(
                            "wasapi_buffer_write_failed",
                            &[
                                ("pipeline", "flac_shared_conversion".to_string()),
                                ("buffer_frames", frames.to_string()),
                                ("buffer_bytes", bytes.len().to_string()),
                                ("required_full_packet", "false".to_string()),
                                ("error", format!("{error:?}")),
                            ],
                        );
                        io::Error::other(format!("shared-mode FLAC render write failed: {error:?}"))
                    })?;
                written_frames += frames as u64;
            }

            if ended
                && current.is_none()
                && queue.is_empty()
                && audio_client.get_available_space_in_frames()? as usize >= buffer_frames
            {
                break;
            }
        }
        Ok(())
    })();

    let stop_result = if stream_started {
        audio_client
            .stop_stream()
            .map_err(|error| io::Error::other(format!("WASAPI shared FLAC stop failed: {error:?}")))
    } else {
        Ok(())
    };
    drop(receiver);
    let worker_result = worker
        .join()
        .map_err(|_| io::Error::other("FLAC decoder thread panicked during shared playback"))
        .and_then(|result| result.map_err(io::Error::other));

    playback_result?;
    stop_result?;
    worker_result?;
    if let Some(expected_frames) = info.total_frames {
        if written_frames != expected_frames {
            return Err(io::Error::other(format!(
                "shared FLAC fallback queued {written_frames} frames, but decoder metadata declared {expected_frames}"
            ))
            .into());
        }
    }
    crate::diagnostics::emit_event(
        "playback_completed",
        &[
            ("pipeline", "flac_shared_conversion".to_string()),
            ("endpoint_name", endpoint_name),
            ("endpoint_id", endpoint_id),
            ("share_mode", "shared".to_string()),
            ("timing_mode", "event_driven".to_string()),
            (
                "format_status",
                "explicit_float32_shared_conversion".to_string(),
            ),
            ("source_sample_rate_hz", info.sample_rate.to_string()),
            ("channels", info.channels.to_string()),
            ("source_bits_per_sample", info.bits_per_sample.to_string()),
            ("output_format", "float32".to_string()),
            ("buffer_frames", buffer_frames.to_string()),
            ("source_frames_queued", written_frames.to_string()),
            (
                "decoder_starvation_observations",
                starvation_events.to_string(),
            ),
            ("result", "success".to_string()),
        ],
    );
    println!(
        "Shared-mode FLAC fallback completed: {written_frames} source frames queued, {starvation_events} decoder-starvation observations. Windows shared-mode conversion was enabled; this is not source-native output."
    );
    Ok(())
}

fn play_inner(
    path: &Path,
    device: Device,
    test_pause_resume: bool,
    start_position_ms: u64,
) -> Result<(), Box<dyn Error>> {
    flac::ensure_file_is_bounded(path)?;
    let path = path.to_path_buf();
    let display_path = path.clone();
    let (receiver, worker) = flac::spawn_decoder_from(path, start_position_ms);

    let first_message = match receive_message_cancellable(&receiver, Duration::from_secs(10)) {
        Ok(Some(message)) => message,
        Ok(None) => {
            drop(receiver);
            let _ = worker.join();
            return Err(io::Error::other("timed out waiting for FLAC stream metadata").into());
        }
        Err(error) => {
            drop(receiver);
            let _ = worker.join();
            return Err(error.into());
        }
    };
    let info = match first_message {
        DecodeMessage::Info(info) => info,
        DecodeMessage::Error(error) => {
            let _ = worker.join();
            return Err(io::Error::other(error).into());
        }
        _ => {
            drop(receiver);
            let _ = worker.join();
            return Err(io::Error::other("FLAC decoder did not send metadata first").into());
        }
    };

    println!("Input FLAC: {}", display_path.display());
    println!(
        "Source PCM: {} Hz, {}-bit signed integer, {} channels{}",
        info.sample_rate,
        info.bits_per_sample,
        info.channels,
        info.total_frames
            .map(|frames| format!(", {frames} frames"))
            .unwrap_or_default()
    );
    println!(
        "Output request: WASAPI exclusive, event-driven, {} Hz / {}-bit integer / {} channels",
        info.sample_rate, info.bits_per_sample, info.channels
    );
    println!(
        "No app-side resampling, channel remapping, or bit-depth conversion is performed. Exact-format initialization must succeed; this run does not by itself prove bit-perfect output."
    );

    let mut queue = VecDeque::new();
    let mut ended = false;
    let prebuffer_result = (|| -> Result<(), Box<dyn Error>> {
        while queue.len() < INITIAL_PREBUFFER_CHUNKS && !ended {
            if !receive_chunk(&receiver, &mut queue, &mut ended, Duration::from_secs(10))? {
                return Err(
                    io::Error::other("timed out while prebuffering decoded FLAC audio").into(),
                );
            }
        }
        Ok(())
    })();
    if let Err(error) = prebuffer_result {
        drop(receiver);
        let _ = worker.join();
        return Err(error);
    }
    if queue.is_empty() {
        drop(receiver);
        let worker_result = worker.join();
        if let Ok(Err(error)) = worker_result {
            return Err(io::Error::other(error).into());
        }
        return Err(io::Error::other("FLAC contains no decoded audio frames").into());
    }

    let (audio_client, render_client, event, negotiated_format) =
        match open_exclusive_stream(&device, &info) {
            Ok(stream) => stream,
            Err(error) => {
                drop(receiver);
                let _ = worker.join();
                return Err(error);
            }
        };
    println!("Exact format accepted by WASAPI: {negotiated_format:?}");
    let endpoint_name = device.get_friendlyname()?;
    let endpoint_id = device.get_id()?;
    let shared_device_format = device
        .get_device_format()
        .map(|format| format!("{format:?}"))
        .unwrap_or_else(|error| format!("unavailable: {error:?}"));

    let started = Instant::now();
    let mut current: Option<PcmChunk> = None;
    let mut current_offset_frames = 0_usize;
    let mut stream_started = false;
    let mut written_frames = 0_u64;
    let mut starvation_events = 0_u64;
    let mut stream_paused = false;
    let mut pause_resume_tested = false;
    let mut buffer_frames_observed = 0_usize;
    let mut playback_clock = crate::playback_clock::PlaybackClock::new(&audio_client);

    let playback_result = (|| -> Result<(), Box<dyn Error>> {
        let buffer_frames = audio_client.get_buffer_size()? as usize;
        buffer_frames_observed = buffer_frames;
        if buffer_frames == 0 {
            return Err(io::Error::other("WASAPI initialized a zero-frame render buffer").into());
        }
        crate::diagnostics::emit_track_output_report(&[
            ("pipeline", "native_flac".to_string()),
            ("track_path", display_path.display().to_string()),
            ("endpoint_name", endpoint_name.clone()),
            ("endpoint_id", endpoint_id.clone()),
            ("source_sample_rate_hz", info.sample_rate.to_string()),
            ("source_bits_per_sample", info.bits_per_sample.to_string()),
            ("source_channels", info.channels.to_string()),
            ("decoded_sample_rate_hz", info.sample_rate.to_string()),
            ("decoded_channels", info.channels.to_string()),
            (
                "decoded_sample_format",
                format!("signed_integer_{}", info.bits_per_sample),
            ),
            (
                "shared_device_format_property",
                shared_device_format.clone(),
            ),
            (
                "output_format_initialized",
                format!("{negotiated_format:?}"),
            ),
            (
                "output_sample_format",
                format!("signed_integer_{}", info.bits_per_sample),
            ),
            ("share_mode", "exclusive".to_string()),
            ("timing_mode", "event_driven".to_string()),
            ("buffer_frames", buffer_frames.to_string()),
            (
                "conversion_path",
                "none; decoded integer PCM submitted unchanged".to_string(),
            ),
            ("bit_perfect_status", "not_verified".to_string()),
        ]);
        let initial_space = audio_client
            .get_available_space_in_frames()
            .map_err(|error| {
                io::Error::other(format!("WASAPI initial buffer query failed: {error:?}"))
            })? as usize;
        println!(
            "WASAPI initial render buffer: {buffer_frames} frames; reported available space: {initial_space} frames"
        );
        if initial_space != buffer_frames {
            return Err(io::Error::other(format!(
                "exclusive event-driven stream reported {initial_space} available frames for a {buffer_frames}-frame buffer before start; refusing a partial packet"
            ))
            .into());
        }

        let (initial_source_frames, initial_wrote, initial_starved) = write_event_buffer(
            &render_client,
            &receiver,
            &info,
            &mut queue,
            &mut current,
            &mut current_offset_frames,
            &mut ended,
            buffer_frames,
            Duration::from_secs(2),
        )
        .map_err(|error| {
            io::Error::other(format!("WASAPI initial full-buffer write failed: {error}"))
        })?;
        written_frames += initial_source_frames as u64;
        if initial_starved {
            starvation_events += 1;
        }
        if !initial_wrote {
            return Err(io::Error::other("could not prefill the WASAPI render buffer").into());
        }

        audio_client.start_stream()?;
        stream_started = true;
        crate::notify_playback_started(info.sample_rate, info.channels);
        println!("FLAC playback started.");
        let mut last_endpoint_check = Instant::now();

        while current.is_some() || !queue.is_empty() || !ended {
            event.wait_for_event(1000).map_err(|error| {
                crate::diagnostics::emit_event(
                    "wasapi_render_event_failed",
                    &[
                        ("pipeline", "native_flac".to_string()),
                        ("error", format!("{error:?}")),
                    ],
                );
                io::Error::other(format!("WASAPI render event failed: {error:?}"))
            })?;
            crate::console_ctrl::check_cancelled()?;
            crate::handle_pause_state(&audio_client, &device, "native_flac", &mut stream_paused)?;
            if let Some(clock) = playback_clock.as_mut() {
                clock.report_if_due(crate::notify_playback_position);
            }
            crate::check_selected_endpoint_notification(&device, "native_flac")?;
            if last_endpoint_check.elapsed() >= Duration::from_secs(5) {
                crate::check_selected_endpoint_active(&device, "native_flac")?;
                last_endpoint_check = Instant::now();
            }

            if test_pause_resume && !pause_resume_tested {
                audio_client.stop_stream().map_err(|error| {
                    io::Error::other(format!("WASAPI FLAC pause failed: {error:?}"))
                })?;
                println!("FLAC stream paused without resetting queued audio.");
                thread::sleep(Duration::from_millis(150));
                audio_client.start_stream().map_err(|error| {
                    io::Error::other(format!("WASAPI FLAC resume failed: {error:?}"))
                })?;
                println!("FLAC stream resumed without resetting queued audio.");
                pause_resume_tested = true;
            }

            let (source_frames, wrote_buffer, starved) = write_event_buffer(
                &render_client,
                &receiver,
                &info,
                &mut queue,
                &mut current,
                &mut current_offset_frames,
                &mut ended,
                buffer_frames,
                DECODE_WAIT,
            )?;
            written_frames += source_frames as u64;
            if starved {
                starvation_events += 1;
                crate::diagnostics::emit_output_starvation(
                    "native_flac",
                    "exclusive",
                    info.sample_rate,
                    buffer_frames,
                    source_frames,
                    started.elapsed().as_secs_f64(),
                );
            }
            if !wrote_buffer && ended && current.is_none() && queue.is_empty() {
                break;
            }
        }

        drain_final_event_buffer(buffer_frames, info.sample_rate);
        Ok(())
    })();

    let stop_result = if stream_started {
        audio_client.stop_stream().map_err(|error| {
            io::Error::other(format!("WASAPI stop failed after FLAC playback: {error:?}"))
        })
    } else {
        Ok(())
    };

    if let Err(error) = &playback_result {
        let category = crate::diagnostics::classify_error(error.as_ref());
        crate::diagnostics::emit_event(
            "playback_terminated",
            &[
                ("pipeline", "native_flac".to_string()),
                (
                    "result",
                    if category == crate::diagnostics::ErrorCategory::Cancelled {
                        "cancelled".to_string()
                    } else {
                        "failed".to_string()
                    },
                ),
                ("stage", "playback_session".to_string()),
                ("category", category.as_str().to_string()),
                ("stream_started", stream_started.to_string()),
                ("frames_queued", written_frames.to_string()),
                (
                    "elapsed_seconds",
                    format!("{:.3}", started.elapsed().as_secs_f64()),
                ),
                (
                    "decoder_starvation_observations",
                    starvation_events.to_string(),
                ),
                ("error", error.to_string()),
            ],
        );
    }
    if let Err(error) = &stop_result {
        crate::diagnostics::emit_event(
            "playback_cleanup_failed",
            &[
                ("pipeline", "native_flac".to_string()),
                ("stage", "stop_stream".to_string()),
                ("error", error.to_string()),
            ],
        );
    }

    drop(receiver);
    let worker_result = worker
        .join()
        .map_err(|_| io::Error::other("FLAC decoder thread panicked"))?;

    playback_result?;
    stop_result?;
    worker_result.map_err(io::Error::other)?;

    let elapsed_seconds = started.elapsed().as_secs_f64();
    crate::diagnostics::emit_event(
        "playback_completed",
        &[
            ("pipeline", "native_flac".to_string()),
            ("endpoint_name", device.get_friendlyname()?),
            ("endpoint_id", device.get_id()?),
            ("share_mode", "exclusive".to_string()),
            ("timing_mode", "event_driven".to_string()),
            (
                "format_status",
                "initialized_exact_requested_format".to_string(),
            ),
            ("sample_rate_hz", info.sample_rate.to_string()),
            ("channels", info.channels.to_string()),
            ("source_bits_per_sample", info.bits_per_sample.to_string()),
            ("buffer_frames", buffer_frames_observed.to_string()),
            ("source_frames_queued", written_frames.to_string()),
            ("elapsed_seconds", format!("{elapsed_seconds:.3}")),
            (
                "decoder_starvation_observations",
                starvation_events.to_string(),
            ),
            ("result", "success".to_string()),
        ],
    );
    println!(
        "FLAC playback completed: {written_frames} source frames queued, {elapsed_seconds:.2}s wall time, {starvation_events} decoder-starvation observations.",
    );
    if test_pause_resume && !pause_resume_tested {
        println!(
            "FLAC lifecycle test ended before a pause/resume cycle was needed (source ended within the initial buffer)."
        );
    }
    Ok(())
}

const CONTINUOUS_SOAK_MAX_DECODED_BYTES: usize = 64 * 1024 * 1024;

/// Runs a bounded continuous output soak using PCM decoded and checksum-verified
/// from one FLAC file. The source is decoded once into a capped fixture buffer;
/// a bounded producer then repeats those frames while one WASAPI client stays open.
pub(crate) fn soak_continuous(
    path: &Path,
    device: Device,
    duration: Duration,
) -> Result<(), Box<dyn Error>> {
    let (info, decoded_chunks) = decode_flac_for_continuous_soak(path)?;
    let decoded_bytes: usize = decoded_chunks.iter().map(|chunk| chunk.bytes.len()).sum();
    println!(
        "Continuous FLAC soak source: {} Hz / {}-bit / {} channels; {} decoded chunks, {} bytes cached after checksum verification.",
        info.sample_rate,
        info.bits_per_sample,
        info.channels,
        decoded_chunks.len(),
        decoded_bytes
    );
    println!(
        "One exclusive WASAPI stream will remain initialized for at least {:.0} seconds. Ctrl+C stops the run.",
        duration.as_secs_f64()
    );

    let (audio_client, render_client, event, negotiated_format) =
        open_exclusive_stream(&device, &info)?;
    println!("Exact format accepted by WASAPI: {negotiated_format:?}");

    let (sender, receiver) = std::sync::mpsc::sync_channel(4);
    let stop_producer = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let producer_stop = std::sync::Arc::clone(&stop_producer);
    let producer = thread::spawn(move || {
        while !producer_stop.load(std::sync::atomic::Ordering::Acquire) {
            for chunk in &decoded_chunks {
                if producer_stop.load(std::sync::atomic::Ordering::Acquire) {
                    break;
                }
                if sender.send(DecodeMessage::Pcm(chunk.clone())).is_err() {
                    return;
                }
            }
        }
        let _ = sender.send(DecodeMessage::End {
            md5_verified: Some(true),
        });
    });

    let mut started = Instant::now();
    let mut queue = VecDeque::new();
    let mut ended = false;
    let mut current: Option<PcmChunk> = None;
    let mut current_offset_frames = 0_usize;
    let mut stream_started = false;
    let mut written_frames = 0_u64;
    let mut starvation_events = 0_u64;
    let mut buffer_frames_observed = 0_usize;
    let mut last_progress = Instant::now();
    let mut stop_requested = false;
    let mut last_endpoint_check = Instant::now();

    let playback_result = (|| -> Result<(), Box<dyn Error>> {
        while queue.len() < INITIAL_PREBUFFER_CHUNKS && !ended {
            if !receive_chunk(&receiver, &mut queue, &mut ended, Duration::from_secs(10))? {
                return Err(
                    io::Error::other("timed out prebuffering the continuous FLAC soak").into(),
                );
            }
        }
        if queue.is_empty() {
            return Err(io::Error::other("continuous FLAC soak decoded no PCM frames").into());
        }

        let buffer_frames = audio_client.get_buffer_size()? as usize;
        buffer_frames_observed = buffer_frames;
        if buffer_frames == 0 {
            return Err(io::Error::other("WASAPI initialized a zero-frame render buffer").into());
        }
        let initial_space = audio_client
            .get_available_space_in_frames()
            .map_err(|error| {
                io::Error::other(format!("WASAPI initial buffer query failed: {error:?}"))
            })? as usize;
        if initial_space != buffer_frames {
            return Err(io::Error::other(format!(
                "exclusive event stream reported {initial_space} available frames for a {buffer_frames}-frame buffer"
            ))
            .into());
        }

        let (frames, wrote, starved) = write_event_buffer(
            &render_client,
            &receiver,
            &info,
            &mut queue,
            &mut current,
            &mut current_offset_frames,
            &mut ended,
            buffer_frames,
            Duration::from_secs(2),
        )?;
        written_frames += frames as u64;
        if starved {
            starvation_events += 1;
        }
        if !wrote {
            return Err(io::Error::other("could not prefill the continuous soak buffer").into());
        }

        audio_client.start_stream()?;
        stream_started = true;
        started = Instant::now();
        last_progress = started;
        crate::diagnostics::emit_event(
            "continuous_soak_started",
            &[
                ("pipeline", "native_flac".to_string()),
                ("endpoint_name", device.get_friendlyname()?),
                ("endpoint_id", device.get_id()?),
                ("sample_rate_hz", info.sample_rate.to_string()),
                ("channels", info.channels.to_string()),
                ("source_bits_per_sample", info.bits_per_sample.to_string()),
                ("buffer_frames", buffer_frames.to_string()),
                ("target_seconds", duration.as_secs().to_string()),
                ("decoded_pcm_bytes", decoded_bytes.to_string()),
                ("single_stream", "true".to_string()),
            ],
        );

        loop {
            crate::console_ctrl::check_cancelled()?;
            if !stop_requested && started.elapsed() >= duration {
                stop_requested = true;
                stop_producer.store(true, std::sync::atomic::Ordering::Release);
                crate::diagnostics::emit_event(
                    "continuous_soak_target_reached",
                    &[
                        (
                            "elapsed_seconds",
                            format!("{:.3}", started.elapsed().as_secs_f64()),
                        ),
                        ("source_frames_queued", written_frames.to_string()),
                    ],
                );
            }

            event.wait_for_event(1000).map_err(|error| {
                crate::diagnostics::emit_event(
                    "wasapi_render_event_failed",
                    &[
                        ("pipeline", "continuous_flac_soak".to_string()),
                        ("error", format!("{error:?}")),
                    ],
                );
                io::Error::other(format!(
                    "WASAPI continuous soak render event failed: {error:?}"
                ))
            })?;
            crate::console_ctrl::check_cancelled()?;
            crate::check_selected_endpoint_notification(&device, "continuous_flac_soak")?;
            if last_endpoint_check.elapsed() >= Duration::from_secs(5) {
                crate::check_selected_endpoint_active(&device, "continuous_flac_soak")?;
                last_endpoint_check = Instant::now();
            }

            let (frames, wrote, starved) = write_event_buffer(
                &render_client,
                &receiver,
                &info,
                &mut queue,
                &mut current,
                &mut current_offset_frames,
                &mut ended,
                buffer_frames,
                DECODE_WAIT,
            )?;
            written_frames += frames as u64;
            if starved {
                starvation_events += 1;
                crate::diagnostics::emit_output_starvation(
                    "native_flac_continuous_soak",
                    "exclusive",
                    info.sample_rate,
                    buffer_frames,
                    frames,
                    started.elapsed().as_secs_f64(),
                );
            }
            if !wrote && ended && current.is_none() && queue.is_empty() {
                break;
            }

            if last_progress.elapsed() >= Duration::from_secs(10) {
                crate::diagnostics::emit_event(
                    "continuous_soak_progress",
                    &[
                        (
                            "elapsed_seconds",
                            format!("{:.3}", started.elapsed().as_secs_f64()),
                        ),
                        ("source_frames_queued", written_frames.to_string()),
                        (
                            "decoder_starvation_observations",
                            starvation_events.to_string(),
                        ),
                        ("stream_open", "true".to_string()),
                    ],
                );
                last_progress = Instant::now();
            }
        }

        drain_final_event_buffer(buffer_frames, info.sample_rate);
        Ok(())
    })();

    stop_producer.store(true, std::sync::atomic::Ordering::Release);
    drop(receiver);
    let producer_result = producer
        .join()
        .map_err(|_| io::Error::other("continuous soak PCM producer thread panicked"));
    let stop_result = if stream_started {
        audio_client.stop_stream().map_err(|error| {
            io::Error::other(format!(
                "WASAPI stop failed after continuous soak: {error:?}"
            ))
        })
    } else {
        Ok(())
    };

    if let Err(error) = &playback_result {
        let category = crate::diagnostics::classify_error(error.as_ref());
        crate::diagnostics::emit_event(
            "continuous_soak_terminated",
            &[
                (
                    "result",
                    if category == crate::diagnostics::ErrorCategory::Cancelled {
                        "cancelled"
                    } else {
                        "failed"
                    }
                    .to_string(),
                ),
                ("category", category.as_str().to_string()),
                ("stream_started", stream_started.to_string()),
                (
                    "elapsed_seconds",
                    format!("{:.3}", started.elapsed().as_secs_f64()),
                ),
                ("source_frames_queued", written_frames.to_string()),
                (
                    "decoder_starvation_observations",
                    starvation_events.to_string(),
                ),
                ("error", error.to_string()),
            ],
        );
    }
    if let Err(error) = &stop_result {
        crate::diagnostics::emit_event(
            "playback_cleanup_failed",
            &[
                ("pipeline", "continuous_flac_soak".to_string()),
                ("stage", "stop_stream".to_string()),
                ("error", error.to_string()),
            ],
        );
    }

    playback_result?;
    producer_result?;
    stop_result?;
    crate::diagnostics::emit_event(
        "continuous_soak_completed",
        &[
            ("pipeline", "native_flac".to_string()),
            ("endpoint_name", device.get_friendlyname()?),
            ("endpoint_id", device.get_id()?),
            ("sample_rate_hz", info.sample_rate.to_string()),
            ("channels", info.channels.to_string()),
            ("source_bits_per_sample", info.bits_per_sample.to_string()),
            ("buffer_frames", buffer_frames_observed.to_string()),
            (
                "elapsed_seconds",
                format!("{:.3}", started.elapsed().as_secs_f64()),
            ),
            ("source_frames_queued", written_frames.to_string()),
            (
                "decoder_starvation_observations",
                starvation_events.to_string(),
            ),
            ("single_stream", "true".to_string()),
            ("result", "success".to_string()),
        ],
    );
    println!(
        "Continuous FLAC soak completed: {:.1}s, {} source frames queued, {} decoder-starvation observations. One WASAPI stream remained open throughout.",
        started.elapsed().as_secs_f64(),
        written_frames,
        starvation_events
    );
    Ok(())
}

fn decode_flac_for_continuous_soak(
    path: &Path,
) -> Result<(FlacInfo, Vec<PcmChunk>), Box<dyn Error>> {
    flac::ensure_file_is_bounded(path)?;
    let (receiver, worker) = spawn_decoder(path.to_path_buf());
    let decode_result = (|| -> Result<(FlacInfo, Vec<PcmChunk>), Box<dyn Error>> {
        let mut info: Option<FlacInfo> = None;
        let mut chunks = Vec::new();
        let mut decoded_bytes = 0_usize;
        loop {
            crate::console_ctrl::check_cancelled()?;
            let message = receive_message_cancellable(&receiver, Duration::from_secs(30))?
                .ok_or_else(|| io::Error::other("timed out decoding FLAC soak fixture"))?;
            match message {
                DecodeMessage::Info(value) => {
                    if info.replace(value).is_some() {
                        return Err(
                            io::Error::other("FLAC decoder sent metadata more than once").into(),
                        );
                    }
                }
                DecodeMessage::Pcm(chunk) => {
                    decoded_bytes = decoded_bytes
                        .checked_add(chunk.bytes.len())
                        .ok_or_else(|| io::Error::other("decoded FLAC fixture size overflow"))?;
                    if decoded_bytes > CONTINUOUS_SOAK_MAX_DECODED_BYTES {
                        return Err(io::Error::other(format!(
                            "continuous soak fixture decodes to more than {} MiB; choose a shorter deterministic FLAC fixture",
                            CONTINUOUS_SOAK_MAX_DECODED_BYTES / (1024 * 1024)
                        )).into());
                    }
                    chunks.push(chunk);
                }
                DecodeMessage::End { md5_verified } => {
                    match md5_verified {
                        Some(true) => {
                            println!("FLAC STREAMINFO MD5 verification passed for soak source.")
                        }
                        Some(false) => {
                            return Err(io::Error::other(
                                "FLAC STREAMINFO MD5 verification failed for soak source",
                            )
                            .into());
                        }
                        None => println!(
                            "FLAC source has no STREAMINFO MD5 checksum; checksum verification unavailable."
                        ),
                    }
                    let info = info
                        .take()
                        .ok_or_else(|| io::Error::other("FLAC decoder ended before metadata"))?;
                    if chunks.is_empty() {
                        return Err(io::Error::other(
                            "continuous soak fixture contains no decoded PCM",
                        )
                        .into());
                    }
                    return Ok((info, chunks));
                }
                DecodeMessage::Error(error) => return Err(io::Error::other(error).into()),
            }
        }
    })();
    drop(receiver);
    let worker_result = worker
        .join()
        .map_err(|_| io::Error::other("FLAC decoder thread panicked"));
    let decoded = decode_result?;
    worker_result??;
    Ok(decoded)
}

fn open_exclusive_stream(
    device: &Device,
    info: &FlacInfo,
) -> Result<(AudioClient, AudioRenderClient, wasapi::Handle, WaveFormat), Box<dyn Error>> {
    let bits = u16::try_from(info.bits_per_sample)
        .map_err(|_| io::Error::other("FLAC bit depth cannot be represented by WASAPI"))?;
    let desired_format = WaveFormat::new(
        usize::from(bits),
        usize::from(bits),
        &SampleType::Int,
        info.sample_rate as usize,
        info.channels,
        crate::channel_mask_for_channels(info.channels),
    );
    open_exclusive_format(
        device,
        desired_format,
        info.sample_rate,
        &format!(
            "{} Hz / {}-bit integer / {}-channel PCM",
            info.sample_rate, info.bits_per_sample, info.channels
        ),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MediaPcmOutputFormat {
    F32,
    S24,
}

pub(crate) fn open_exclusive_media_stream(
    device: &Device,
    sample_rate: u32,
    channels: usize,
    force_s24_integer_output: bool,
) -> Result<
    (
        AudioClient,
        AudioRenderClient,
        wasapi::Handle,
        WaveFormat,
        MediaPcmOutputFormat,
    ),
    Box<dyn Error>,
> {
    if sample_rate == 0 || channels == 0 {
        return Err(
            io::Error::other("decoded PCM has an invalid sample rate or channel count").into(),
        );
    }

    if force_s24_integer_output {
        return open_exclusive_s24_media_stream(device, sample_rate, channels);
    }

    let float_format = WaveFormat::new(
        32,
        32,
        &SampleType::Float,
        sample_rate as usize,
        channels,
        crate::channel_mask_for_channels(channels),
    );
    let probe_client: AudioClient = device.get_iaudioclient()?;
    match probe_client.is_supported(&float_format, &ShareMode::Exclusive) {
        Ok(None) => {
            drop(probe_client);
            let (client, render, event, format) = open_exclusive_format(
                device,
                float_format,
                sample_rate,
                &format!("{sample_rate} Hz / 32-bit float / {channels}-channel PCM"),
            )?;
            Ok((client, render, event, format, MediaPcmOutputFormat::F32))
        }
        Ok(Some(alternative)) => {
            println!(
                "WASAPI suggested {alternative:?} instead of exact float32 exclusive output; trying explicit float32-to-packed-S24 conversion at the same rate and channel count."
            );
            drop(probe_client);
            open_exclusive_s24_media_stream(device, sample_rate, channels)
        }
        Err(error) if format!("{error:?}").contains("0x88890008") => {
            println!(
                "WASAPI rejected exact float32 exclusive output ({error:?}); trying explicit float32-to-packed-S24 conversion at the same rate and channel count."
            );
            drop(probe_client);
            open_exclusive_s24_media_stream(device, sample_rate, channels)
        }
        Err(error) => Err(io::Error::other(format!(
            "float32 exclusive-format probing failed unexpectedly: {error:?}; refusing to switch output representation"
        )).into()),
    }
}

fn open_exclusive_s24_media_stream(
    device: &Device,
    sample_rate: u32,
    channels: usize,
) -> Result<
    (
        AudioClient,
        AudioRenderClient,
        wasapi::Handle,
        WaveFormat,
        MediaPcmOutputFormat,
    ),
    Box<dyn Error>,
> {
    let integer_format = WaveFormat::new(
        24,
        24,
        &SampleType::Int,
        sample_rate as usize,
        channels,
        crate::channel_mask_for_channels(channels),
    );
    let (client, render, event, format) = open_exclusive_format(
        device,
        integer_format,
        sample_rate,
        &format!("{sample_rate} Hz / packed 24-bit integer / {channels}-channel PCM"),
    )?;
    Ok((client, render, event, format, MediaPcmOutputFormat::S24))
}

fn open_exclusive_format(
    device: &Device,
    desired_format: WaveFormat,
    sample_rate: u32,
    format_description: &str,
) -> Result<(AudioClient, AudioRenderClient, wasapi::Handle, WaveFormat), Box<dyn Error>> {
    let mut audio_client: AudioClient = device.get_iaudioclient()?;
    match audio_client.is_supported(&desired_format, &ShareMode::Exclusive) {
        Ok(None) => {}
        Ok(Some(alternative)) => {
            return Err(io::Error::other(format!(
                "WASAPI did not confirm the exact requested format ({format_description}); it suggested {alternative:?}. Refusing to convert silently."
            ))
            .into());
        }
        Err(error) => {
            let detail = format!("{error:?}");
            if detail.contains("0x8889000E") {
                return Err(io::Error::other(format!(
                    "WASAPI exclusive mode is not allowed by this endpoint or the current system configuration (HRESULT 0x8889000E); the {format_description} format was not evaluated. No shared-mode or resampling fallback was attempted."
                ))
                .into());
            }
            return Err(io::Error::other(format!(
                "output device rejected exact exclusive PCM format ({format_description}): {detail}. No shared-mode or resampling fallback was attempted."
            ))
            .into());
        }
    }

    let (default_period, minimum_period) = audio_client.get_device_period()?;
    let requested_period_hns = default_period.max(minimum_period);
    println!(
        "WASAPI exclusive periods: default={default_period}, minimum={minimum_period}, requested={requested_period_hns} (100 ns units)"
    );
    let mode = StreamMode::EventsExclusive {
        period_hns: requested_period_hns,
    };
    let actual_period_hns = match audio_client.initialize_client(
        &desired_format,
        &Direction::Render,
        &mode,
    ) {
        Ok(()) => requested_period_hns,
        Err(error) if format!("{error:?}").contains("0x88890019") => {
            // Windows may require the exclusive event buffer to be aligned to
            // the endpoint's hardware period. GetBufferSize reports the next
            // aligned frame count after AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED.
            let aligned_frames = audio_client.get_buffer_size().map_err(|buffer_error| {
                io::Error::other(format!(
                    "WASAPI requested aligned-buffer retry but GetBufferSize failed after {error:?}: {buffer_error:?}"
                ))
            })? as u64;
            if aligned_frames == 0 {
                return Err(io::Error::other(
                    "WASAPI reported a zero-frame aligned buffer after AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED",
                )
                .into());
            }
            let aligned_period_hns = aligned_buffer_duration_hns(aligned_frames, sample_rate)?;
            println!(
                "WASAPI requested buffer was not frame-aligned; retrying with {aligned_frames} frames ({aligned_period_hns} x 100 ns)"
            );

            // Microsoft requires a fresh IAudioClient after this failure.
            drop(audio_client);
            let mut retry_client: AudioClient = device.get_iaudioclient()?;
            match retry_client.is_supported(&desired_format, &ShareMode::Exclusive) {
                Ok(None) => {}
                Ok(Some(alternative)) => {
                    return Err(io::Error::other(format!(
                        "WASAPI aligned-buffer retry no longer confirms the exact format; suggested {alternative:?}"
                    ))
                    .into());
                }
                Err(support_error) => {
                    return Err(io::Error::other(format!(
                        "WASAPI exact-format probe failed during aligned-buffer retry: {support_error:?}"
                    ))
                    .into());
                }
            }
            let retry_mode = StreamMode::EventsExclusive {
                period_hns: aligned_period_hns,
            };
            retry_client
                .initialize_client(&desired_format, &Direction::Render, &retry_mode)
                .map_err(|retry_error| {
                    io::Error::other(format!(
                        "WASAPI initialization still failed after aligned-buffer retry ({aligned_frames} frames / {aligned_period_hns} x 100 ns): {retry_error:?}"
                    ))
                })?;
            audio_client = retry_client;
            aligned_period_hns
        }
        Err(error) => {
            return Err(io::Error::other(format!(
                "WASAPI exclusive initialization failed for exact format ({format_description}): {error:?}"
            ))
            .into());
        }
    };
    println!(
        "WASAPI initialized exclusive stream; buffer frames={}, actual period={actual_period_hns} (100 ns units)",
        audio_client.get_buffer_size()?
    );
    let event = audio_client.set_get_eventhandle()?;
    let render_client = audio_client.get_audiorenderclient()?;
    Ok((audio_client, render_client, event, desired_format))
}

fn aligned_buffer_duration_hns(frames: u64, sample_rate: u32) -> Result<i64, Box<dyn Error>> {
    if sample_rate == 0 {
        return Err(io::Error::other("cannot align a WASAPI buffer for a zero sample rate").into());
    }
    let duration = (frames as f64 * 10_000_000.0 / f64::from(sample_rate)).round();
    if !duration.is_finite() || duration < 1.0 || duration > i64::MAX as f64 {
        return Err(io::Error::other("aligned WASAPI buffer duration is out of range").into());
    }
    Ok(duration as i64)
}

#[cfg(test)]
mod tests {
    use super::aligned_buffer_duration_hns;

    #[test]
    fn aligned_duration_matches_wasapi_frame_count() {
        assert_eq!(aligned_buffer_duration_hns(444, 44_100).unwrap(), 100_680);
        assert_eq!(aligned_buffer_duration_hns(960, 96_000).unwrap(), 100_000);
        assert_eq!(
            aligned_buffer_duration_hns(1_920, 192_000).unwrap(),
            100_000
        );
    }

    #[test]
    fn aligned_duration_rejects_zero_sample_rate() {
        assert!(aligned_buffer_duration_hns(444, 0).is_err());
    }

    #[test]
    fn signed_s16_and_s24_samples_convert_to_normalized_float() {
        assert_eq!(
            super::integer_pcm_sample_to_float(&[0x00, 0x80], 16).unwrap(),
            -1.0
        );
        assert_eq!(
            super::integer_pcm_sample_to_float(&[0x00, 0x00], 16).unwrap(),
            0.0
        );
        assert!(super::integer_pcm_sample_to_float(&[0xFF, 0x7F], 16).unwrap() < 1.0);

        assert_eq!(
            super::integer_pcm_sample_to_float(&[0x00, 0x00, 0x80], 24).unwrap(),
            -1.0
        );
        assert_eq!(
            super::integer_pcm_sample_to_float(&[0x00, 0x00, 0x00], 24).unwrap(),
            0.0
        );
        assert!(super::integer_pcm_sample_to_float(&[0xFF, 0xFF, 0x7F], 24).unwrap() < 1.0);
    }

    #[test]
    fn integer_pcm_to_float_rejects_wrong_sample_width() {
        assert!(super::integer_pcm_sample_to_float(&[0x00], 16).is_err());
        assert!(super::integer_pcm_sample_to_float(&[0x00, 0x00], 24).is_err());
    }

    #[test]
    fn continuous_soak_fixture_decode_is_bounded_and_verified() {
        let (info, chunks) = super::decode_flac_for_continuous_soak(std::path::Path::new(
            "test-assets/stereo-192k-s24.flac",
        ))
        .expect("the checked-in FLAC fixture should decode and pass STREAMINFO MD5");

        assert_eq!(info.sample_rate, 192_000);
        assert_eq!(info.bits_per_sample, 24);
        assert_eq!(info.channels, 2);
        assert_eq!(
            chunks.iter().map(|chunk| chunk.frames as u64).sum::<u64>(),
            384_000
        );
        let decoded_bytes = chunks.iter().map(|chunk| chunk.bytes.len()).sum::<usize>();
        assert!(decoded_bytes > 0);
        assert!(decoded_bytes <= super::CONTINUOUS_SOAK_MAX_DECODED_BYTES);
    }

    #[test]
    fn cancellable_receive_respects_its_deadline() {
        use std::{sync::mpsc, time::Instant};

        let (_sender, receiver) = mpsc::channel();
        let started = Instant::now();
        let message =
            super::receive_message_cancellable(&receiver, std::time::Duration::from_millis(40))
                .expect("an empty but connected decoder channel should time out normally");

        assert!(message.is_none());
        assert!(started.elapsed() >= std::time::Duration::from_millis(40));
        assert!(started.elapsed() < std::time::Duration::from_millis(250));
    }
}

fn receive_message_cancellable(
    receiver: &Receiver<DecodeMessage>,
    timeout: Duration,
) -> io::Result<Option<DecodeMessage>> {
    let deadline = Instant::now() + timeout;
    loop {
        crate::console_ctrl::check_cancelled()?;
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(None);
        }
        match receive_message(receiver, remaining.min(DECODE_WAIT))? {
            Some(message) => return Ok(Some(message)),
            None => continue,
        }
    }
}

fn receive_chunk(
    receiver: &Receiver<DecodeMessage>,
    queue: &mut VecDeque<PcmChunk>,
    ended: &mut bool,
    timeout: Duration,
) -> Result<bool, Box<dyn Error>> {
    let Some(message) = receive_message_cancellable(receiver, timeout)? else {
        return Ok(false);
    };
    match message {
        DecodeMessage::Pcm(chunk) => {
            queue.push_back(chunk);
            Ok(true)
        }
        DecodeMessage::End { md5_verified } => {
            match md5_verified {
                Some(true) => println!("FLAC STREAMINFO MD5 verification passed."),
                Some(false) => {
                    return Err(io::Error::other("FLAC STREAMINFO MD5 verification failed").into());
                }
                None => println!(
                    "FLAC has no STREAMINFO MD5 checksum; decoder checksum verification was unavailable."
                ),
            }
            *ended = true;
            Ok(true)
        }
        DecodeMessage::Error(error) => Err(io::Error::other(error).into()),
        DecodeMessage::Info(_) => {
            Err(io::Error::other("FLAC decoder sent metadata more than once").into())
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_shared_float_frames(
    receiver: &Receiver<DecodeMessage>,
    info: &FlacInfo,
    queue: &mut VecDeque<PcmChunk>,
    current: &mut Option<PcmChunk>,
    current_offset_frames: &mut usize,
    ended: &mut bool,
    max_frames: usize,
    receive_timeout: Duration,
) -> Result<(Vec<u8>, usize, bool), Box<dyn Error>> {
    let bytes_per_sample = info.bits_per_sample as usize / 8;
    let bytes_per_frame = info.channels * bytes_per_sample;
    let mut bytes = Vec::with_capacity(max_frames * info.channels * 4);
    let mut output_frames = 0_usize;
    let mut starved = false;

    while output_frames < max_frames {
        if current.is_none() {
            if let Some(chunk) = queue.pop_front() {
                *current = Some(chunk);
                *current_offset_frames = 0;
            } else if *ended {
                break;
            } else if !receive_chunk(receiver, queue, ended, receive_timeout)? {
                starved = true;
                break;
            } else {
                continue;
            }
        }

        let chunk = current
            .as_ref()
            .ok_or_else(|| io::Error::other("missing current shared FLAC PCM chunk"))?;
        let expected_format = match info.bits_per_sample {
            16 => PcmFormat::S16,
            24 => PcmFormat::S24,
            _ => return Err(io::Error::other("shared FLAC fallback only supports S16/S24").into()),
        };
        if chunk.format != expected_format {
            return Err(io::Error::other(format!(
                "decoded PCM format {:?} does not match expected {:?}",
                chunk.format, expected_format
            ))
            .into());
        }
        if chunk.bytes.len() != chunk.frames * bytes_per_frame {
            return Err(io::Error::other("shared FLAC PCM chunk is not frame-aligned").into());
        }

        let remaining_frames = chunk.frames.saturating_sub(*current_offset_frames);
        if remaining_frames == 0 {
            *current = None;
            *current_offset_frames = 0;
            continue;
        }
        let frames_to_copy = (max_frames - output_frames).min(remaining_frames);
        for frame in *current_offset_frames..(*current_offset_frames + frames_to_copy) {
            let frame_start = frame * bytes_per_frame;
            for channel in 0..info.channels {
                let sample_start = frame_start + channel * bytes_per_sample;
                let sample = integer_pcm_sample_to_float(
                    &chunk.bytes[sample_start..sample_start + bytes_per_sample],
                    info.bits_per_sample,
                )?;
                bytes.extend_from_slice(&sample.to_le_bytes());
            }
        }
        output_frames += frames_to_copy;
        *current_offset_frames += frames_to_copy;
        if *current_offset_frames == chunk.frames {
            *current = None;
            *current_offset_frames = 0;
        }
    }

    Ok((bytes, output_frames, starved))
}

fn integer_pcm_sample_to_float(sample: &[u8], bits_per_sample: u32) -> Result<f32, Box<dyn Error>> {
    match bits_per_sample {
        16 if sample.len() == 2 => {
            let value = i16::from_le_bytes([sample[0], sample[1]]);
            Ok(value as f32 / 32_768.0)
        }
        24 if sample.len() == 3 => {
            let raw =
                i32::from(sample[0]) | (i32::from(sample[1]) << 8) | (i32::from(sample[2]) << 16);
            let signed = if raw & 0x0080_0000 != 0 {
                raw | !0x00FF_FFFF
            } else {
                raw
            };
            Ok(signed as f32 / 8_388_608.0)
        }
        _ => Err(io::Error::other(format!(
            "cannot convert {}-byte PCM sample with declared depth {bits_per_sample} to float32",
            sample.len()
        ))
        .into()),
    }
}

#[allow(clippy::too_many_arguments)]
fn write_event_buffer(
    render_client: &AudioRenderClient,
    receiver: &Receiver<DecodeMessage>,
    info: &FlacInfo,
    queue: &mut VecDeque<PcmChunk>,
    current: &mut Option<PcmChunk>,
    current_offset_frames: &mut usize,
    ended: &mut bool,
    buffer_frames: usize,
    receive_timeout: Duration,
) -> Result<(usize, bool, bool), Box<dyn Error>> {
    let bytes_per_frame = info.channels * (info.bits_per_sample as usize / 8);
    let buffer_bytes = buffer_frames
        .checked_mul(bytes_per_frame)
        .ok_or_else(|| io::Error::other("WASAPI render-buffer byte size overflow"))?;
    let mut bytes = vec![0_u8; buffer_bytes];
    let mut source_frames = 0_usize;
    let mut starved = false;

    // Exclusive event-driven WASAPI requires each GetBuffer/ReleaseBuffer packet
    // to equal the complete endpoint buffer size. Gather decoded frames across
    // FLAC packets and issue exactly one write per event; zero-fill only any
    // unfilled tail at EOF or during an observable decoder starvation.
    while source_frames < buffer_frames {
        if current.is_none() {
            if let Some(chunk) = queue.pop_front() {
                *current = Some(chunk);
                *current_offset_frames = 0;
            } else if *ended {
                break;
            } else if !receive_chunk(receiver, queue, ended, receive_timeout)? {
                starved = true;
                break;
            } else {
                continue;
            }
        }

        let chunk = current
            .as_ref()
            .ok_or_else(|| io::Error::other("missing current FLAC PCM chunk"))?;
        let expected_format = match info.bits_per_sample {
            16 => PcmFormat::S16,
            24 => PcmFormat::S24,
            32 => PcmFormat::S32,
            _ => return Err(io::Error::other("unsupported FLAC PCM bit depth").into()),
        };
        if chunk.format != expected_format {
            return Err(io::Error::other(format!(
                "decoded PCM format {:?} does not match expected {:?}; refusing conversion",
                chunk.format, expected_format
            ))
            .into());
        }
        if chunk.bytes.len() != chunk.frames * bytes_per_frame {
            return Err(io::Error::other("decoded PCM chunk is not frame-aligned").into());
        }

        let remaining_frames = chunk.frames.saturating_sub(*current_offset_frames);
        if remaining_frames == 0 {
            *current = None;
            *current_offset_frames = 0;
            continue;
        }

        let frames_to_copy = (buffer_frames - source_frames).min(remaining_frames);
        let source_byte_start = *current_offset_frames * bytes_per_frame;
        let source_byte_end = source_byte_start + frames_to_copy * bytes_per_frame;
        let destination_byte_start = source_frames * bytes_per_frame;
        let destination_byte_end = destination_byte_start + frames_to_copy * bytes_per_frame;
        bytes[destination_byte_start..destination_byte_end]
            .copy_from_slice(&chunk.bytes[source_byte_start..source_byte_end]);

        source_frames += frames_to_copy;
        *current_offset_frames += frames_to_copy;
        if *current_offset_frames == chunk.frames {
            *current = None;
            *current_offset_frames = 0;
        }
    }

    // Once the decoder has ended and no source samples remain, don't queue an
    // unnecessary all-silence packet. Previously queued packets are still drained.
    if source_frames == 0 && *ended && current.is_none() && queue.is_empty() {
        return Ok((0, false, false));
    }

    crate::volume::apply_playback_volume(
        &mut bytes,
        crate::volume::OutputPcmFormat::SignedInteger(info.bits_per_sample),
    );
    render_client
        .write_to_device(buffer_frames, &bytes, None)
        .map_err(|error| {
            crate::diagnostics::emit_event(
                "wasapi_buffer_write_failed",
                &[
                    ("pipeline", "native_flac".to_string()),
                    ("buffer_frames", buffer_frames.to_string()),
                    ("buffer_bytes", bytes.len().to_string()),
                    ("required_full_packet", "true".to_string()),
                    ("error", format!("{error:?}")),
                ],
            );
            io::Error::other(format!(
                "exclusive event-driven write failed for the required full packet of {buffer_frames} frames ({} bytes): {error:?}",
                bytes.len()
            ))
        })?;

    Ok((source_frames, true, starved))
}

fn drain_final_event_buffer(buffer_frames: usize, sample_rate: u32) {
    // WASAPI documents that GetCurrentPadding is not useful for exclusive
    // event-driven streams. The final full packet is already queued, so wait
    // for its duration before stopping the client.
    let buffer_duration = Duration::from_secs_f64(buffer_frames as f64 / sample_rate as f64);
    thread::sleep(buffer_duration + Duration::from_millis(2));
}
