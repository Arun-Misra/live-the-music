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
    AudioClient, AudioRenderClient, Device, Direction, SampleType, StreamMode, WaveFormat,
};

use crate::{
    flac_playback::{MediaPcmOutputFormat, open_exclusive_media_stream},
    media_decoder::{self, DecodeMessage, DecodedPcmChunk, DecodedPcmFormat},
};

const INITIAL_PREBUFFER_CHUNKS: usize = 3;
const DECODE_WAIT: Duration = Duration::from_millis(25);

/// Shared-mode playback for decoded AAC/Opus and other supported media.
/// F32 remains float PCM; S32 remains signed integer PCM. Windows performs any
/// endpoint mix-format conversion, without forcing decoded integer PCM through float.
pub(crate) fn play_shared(
    path: &Path,
    device: Device,
    test_pause_resume: bool,
) -> Result<(), Box<dyn Error>> {
    play_shared_from(path, device, test_pause_resume, 0)
}

pub(crate) fn play_shared_from(
    path: &Path,
    device: Device,
    test_pause_resume: bool,
    start_position_ms: u64,
) -> Result<(), Box<dyn Error>> {
    let (receiver, worker) =
        media_decoder::spawn_decoder_from(path.to_path_buf(), start_position_ms);
    let first_message = match receive_message_cancellable(&receiver, Duration::from_secs(10)) {
        Ok(Some(message)) => message,
        Ok(None) => {
            drop(receiver);
            let _ = worker.join();
            return Err(io::Error::other("timed out waiting for decoded media metadata").into());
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
            return Err(io::Error::other("media decoder did not send metadata first").into());
        }
    };

    if info.source_channels.is_some_and(|channels| channels != 2) {
        drop(receiver);
        let _ = worker.join();
        return Err(io::Error::other(
            "this shared playback path currently requires stereo source audio; no channel conversion was applied",
        ).into());
    }

    let mut queue = VecDeque::new();
    let mut ended = false;
    let mut reported_end = None;
    let mut pcm_spec = None;
    let prebuffer_result = (|| -> Result<(), Box<dyn Error>> {
        while queue.len() < INITIAL_PREBUFFER_CHUNKS && !ended {
            if !receive_chunk(
                &receiver,
                &mut queue,
                &mut ended,
                &mut reported_end,
                &mut pcm_spec,
                true,
                Duration::from_secs(10),
            )? {
                return Err(
                    io::Error::other("timed out while prebuffering decoded media PCM").into(),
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
        return Err(io::Error::other("input produced no playable PCM frames").into());
    }

    let (sample_rate, channels) =
        pcm_spec.ok_or_else(|| io::Error::other("decoder did not provide a PCM format"))?;
    if channels != 2 {
        drop(receiver);
        let _ = worker.join();
        return Err(io::Error::other(format!(
            "decoded media has {channels} channels; shared output requires stereo"
        ))
        .into());
    }

    let decoded_format = queue
        .front()
        .map(|chunk| chunk.format)
        .ok_or_else(|| io::Error::other("prebuffer did not contain a decoded PCM chunk"))?;
    let endpoint_name = device.get_friendlyname()?;
    let endpoint_id = device.get_id()?;
    let mix_format = {
        let client: AudioClient = device.get_iaudioclient()?;
        client.get_mixformat()?
    };
    let shared_device_format = device
        .get_device_format()
        .map(|format| format!("{format:?}"))
        .unwrap_or_else(|error| format!("unavailable: {error:?}"));

    let setup_result: Result<
        (AudioClient, AudioRenderClient, wasapi::Handle, usize),
        Box<dyn Error>,
    > = (|| {
        let mut audio_client: AudioClient = device.get_iaudioclient()?;
        let sample_type = match decoded_format {
            DecodedPcmFormat::F32 => SampleType::Float,
            DecodedPcmFormat::S32 => SampleType::Int,
            other => {
                return Err(
                    io::Error::other(format!("unsupported shared PCM format: {other:?}")).into(),
                );
            }
        };
        let desired_format = WaveFormat::new(
            32,
            32,
            &sample_type,
            sample_rate as usize,
            channels,
            crate::channel_mask_for_channels(channels),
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

    println!("Input media: {}", path.display());
    println!("Detected codec: {}", info.codec);
    println!(
        "Declared source: {:?} Hz, {:?}-bit, {:?} channel(s)",
        info.source_sample_rate, info.source_bits_per_sample, info.source_channels
    );
    println!(
        "Decoded PCM: {sample_rate} Hz, {channels} channels, {decoded_format:?}; shared-mode Windows conversion enabled."
    );
    println!("Endpoint shared-mode mix format: {mix_format:?}");
    println!(
        "Explicit output mode: shared, event-driven, {decoded_format:?}; Windows shared mixer conversion enabled."
    );
    crate::diagnostics::emit_track_output_report(&[
        ("pipeline", info.codec.clone()),
        ("track_path", path.display().to_string()),
        ("endpoint_name", endpoint_name.clone()),
        ("endpoint_id", endpoint_id.clone()),
        (
            "source_sample_rate_hz",
            info.source_sample_rate
                .map(|value| value.to_string())
                .unwrap_or_else(|| "unknown".to_string()),
        ),
        (
            "source_bits_per_sample",
            info.source_bits_per_sample
                .map(|value| value.to_string())
                .unwrap_or_else(|| "unknown".to_string()),
        ),
        (
            "source_channels",
            info.source_channels
                .map(|value| value.to_string())
                .unwrap_or_else(|| "unknown".to_string()),
        ),
        ("decoded_sample_rate_hz", sample_rate.to_string()),
        ("decoded_channels", channels.to_string()),
        ("decoded_sample_format", format!("{decoded_format:?}")),
        ("shared_mix_format", format!("{mix_format:?}")),
        ("shared_device_format_property", shared_device_format),
        (
            "output_format_initialized",
            format!("{decoded_format:?} {sample_rate} Hz stereo; shared-mode autoconvert enabled"),
        ),
        ("output_sample_format", format!("{decoded_format:?}")),
        ("share_mode", "shared".to_string()),
        ("timing_mode", "event_driven".to_string()),
        ("buffer_frames", buffer_frames.to_string()),
        (
            "conversion_path",
            format!(
                "decoded {decoded_format:?} submitted to Windows shared mixer; autoconversion enabled"
            ),
        ),
        (
            "bit_perfect_status",
            "not_verified; shared-mode conversion enabled".to_string(),
        ),
    ]);

    let started = Instant::now();
    let mut current: Option<DecodedPcmChunk> = None;
    let mut current_offset_frames = 0_usize;
    let mut stream_started = false;
    let mut stream_paused = false;
    let mut written_frames = 0_u64;
    let mut starvation_events = 0_u64;
    let mut pause_resume_tested = false;
    let mut last_write_frames = 0_usize;
    let mut last_endpoint_check = Instant::now();
    let mut playback_clock = crate::playback_clock::PlaybackClock::new(&audio_client);

    let playback_result = (|| -> Result<(), Box<dyn Error>> {
        let initial_space = audio_client.get_available_space_in_frames()? as usize;
        if initial_space == 0 {
            return Err(io::Error::other(
                "shared WASAPI stream reported no initial render-buffer space",
            )
            .into());
        }
        let (frames, wrote, starved) = write_shared_available(
            &render_client,
            &receiver,
            &mut queue,
            &mut current,
            &mut current_offset_frames,
            &mut ended,
            &mut reported_end,
            &mut pcm_spec,
            decoded_format,
            initial_space,
            Duration::from_secs(2),
        )?;
        written_frames += frames as u64;
        if starved {
            starvation_events += 1;
        }
        if !wrote {
            return Err(
                io::Error::other("could not prefill the shared WASAPI render buffer").into(),
            );
        }
        last_write_frames = if ended && current.is_none() && queue.is_empty() {
            frames
        } else {
            initial_space
        };
        audio_client.start_stream()?;
        stream_started = true;
        crate::notify_playback_started(sample_rate, channels);
        crate::diagnostics::emit_event(
            "shared_media_playback_started",
            &[
                ("pipeline", info.codec.clone()),
                ("endpoint_name", endpoint_name.clone()),
                ("endpoint_id", endpoint_id.clone()),
                ("sample_rate_hz", sample_rate.to_string()),
                ("channels", channels.to_string()),
                ("buffer_frames", buffer_frames.to_string()),
                ("autoconvert", "true".to_string()),
            ],
        );

        while current.is_some() || !queue.is_empty() || !ended {
            event.wait_for_event(1000).map_err(|error| {
                crate::diagnostics::emit_event(
                    "wasapi_render_event_failed",
                    &[
                        ("pipeline", info.codec.clone()),
                        ("share_mode", "shared".to_string()),
                        ("error", format!("{error:?}")),
                    ],
                );
                io::Error::other(format!("shared WASAPI render event failed: {error:?}"))
            })?;
            crate::console_ctrl::check_cancelled()?;
            crate::handle_pause_state(&audio_client, &device, &info.codec, &mut stream_paused)?;
            if let Some(clock) = playback_clock.as_mut() {
                clock.report_if_due(crate::notify_playback_position);
            }
            crate::check_selected_endpoint_notification(&device, &info.codec)?;
            if last_endpoint_check.elapsed() >= Duration::from_secs(5) {
                crate::check_selected_endpoint_active(&device, &info.codec)?;
                last_endpoint_check = Instant::now();
            }

            if test_pause_resume && !pause_resume_tested {
                audio_client.stop_stream().map_err(|error| {
                    io::Error::other(format!("shared WASAPI media pause failed: {error:?}"))
                })?;
                println!("Shared media stream paused without resetting queued audio.");
                thread::sleep(Duration::from_millis(150));
                audio_client.start_stream().map_err(|error| {
                    io::Error::other(format!("shared WASAPI media resume failed: {error:?}"))
                })?;
                println!("Shared media stream resumed without resetting queued audio.");
                pause_resume_tested = true;
            }

            let available = audio_client.get_available_space_in_frames()? as usize;
            if available == 0 {
                continue;
            }
            let (frames, wrote, starved) = write_shared_available(
                &render_client,
                &receiver,
                &mut queue,
                &mut current,
                &mut current_offset_frames,
                &mut ended,
                &mut reported_end,
                &mut pcm_spec,
                decoded_format,
                available,
                DECODE_WAIT,
            )?;
            written_frames += frames as u64;
            if starved {
                starvation_events += 1;
                crate::diagnostics::emit_output_starvation(
                    &info.codec,
                    "shared",
                    sample_rate,
                    available,
                    frames,
                    started.elapsed().as_secs_f64(),
                );
            }
            if wrote {
                last_write_frames = if ended && current.is_none() && queue.is_empty() {
                    frames
                } else {
                    available
                };
            }
            if !wrote && ended && current.is_none() && queue.is_empty() {
                break;
            }
        }
        if last_write_frames > 0 {
            drain_final_event_buffer(last_write_frames, sample_rate);
        }
        Ok(())
    })();

    let stop_result = if stream_started {
        audio_client.stop_stream().map_err(|error| {
            io::Error::other(format!(
                "WASAPI stop failed after shared media playback: {error:?}"
            ))
        })
    } else {
        Ok(())
    };

    if let Err(error) = &playback_result {
        let category = crate::diagnostics::classify_error(error.as_ref());
        crate::diagnostics::emit_event(
            "playback_terminated",
            &[
                ("pipeline", info.codec.clone()),
                ("share_mode", "shared".to_string()),
                (
                    "result",
                    if category == crate::diagnostics::ErrorCategory::Cancelled {
                        "cancelled".to_string()
                    } else {
                        "failed".to_string()
                    },
                ),
                ("category", category.as_str().to_string()),
                ("stream_started", stream_started.to_string()),
                ("frames_queued", written_frames.to_string()),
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
                ("pipeline", info.codec.clone()),
                ("share_mode", "shared".to_string()),
                ("stage", "stop_stream".to_string()),
                ("error", error.to_string()),
            ],
        );
    }

    drop(receiver);
    let worker_result = worker
        .join()
        .map_err(|_| io::Error::other("media decoder thread panicked"))?;
    playback_result?;
    stop_result?;
    worker_result.map_err(io::Error::other)?;
    if let Some((_, decoded_frames)) = reported_end {
        if written_frames != decoded_frames {
            return Err(io::Error::other(format!(
                "decoder reported {decoded_frames} PCM frames, but {written_frames} source frames were queued"
            )).into());
        }
    }

    let elapsed_seconds = started.elapsed().as_secs_f64();
    crate::diagnostics::emit_event(
        "playback_completed",
        &[
            ("pipeline", info.codec),
            ("endpoint_name", endpoint_name),
            ("endpoint_id", endpoint_id),
            ("share_mode", "shared".to_string()),
            ("timing_mode", "event_driven".to_string()),
            (
                "format_status",
                "shared_pcm_with_autoconversion".to_string(),
            ),
            ("sample_rate_hz", sample_rate.to_string()),
            ("channels", channels.to_string()),
            ("output_format", format!("{decoded_format:?}")),
            ("buffer_frames", buffer_frames.to_string()),
            ("decoded_frames_queued", written_frames.to_string()),
            ("elapsed_seconds", format!("{elapsed_seconds:.3}")),
            (
                "decoder_starvation_observations",
                starvation_events.to_string(),
            ),
            ("result", "success".to_string()),
        ],
    );
    println!(
        "Shared media playback completed: {written_frames} decoded frames queued, {elapsed_seconds:.2}s wall time, {starvation_events} decoder-starvation observations."
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_shared_available(
    render_client: &AudioRenderClient,
    receiver: &Receiver<DecodeMessage>,
    queue: &mut VecDeque<DecodedPcmChunk>,
    current: &mut Option<DecodedPcmChunk>,
    current_offset_frames: &mut usize,
    ended: &mut bool,
    reported_end: &mut Option<(u64, u64)>,
    pcm_spec: &mut Option<(u32, usize)>,
    source_format: DecodedPcmFormat,
    requested_frames: usize,
    receive_timeout: Duration,
) -> Result<(usize, bool, bool), Box<dyn Error>> {
    let (_, channels) = pcm_spec.ok_or_else(|| io::Error::other("missing decoded PCM format"))?;
    let bytes_per_frame = channels * 4;
    let buffer_bytes = requested_frames
        .checked_mul(bytes_per_frame)
        .ok_or_else(|| io::Error::other("shared WASAPI render-buffer byte size overflow"))?;
    let mut bytes = vec![0_u8; buffer_bytes];
    let mut source_frames = 0_usize;
    let mut starved = false;

    while source_frames < requested_frames {
        if current.is_none() {
            if let Some(chunk) = queue.pop_front() {
                *current = Some(chunk);
            } else if *ended {
                break;
            } else if !receive_chunk(
                receiver,
                queue,
                ended,
                reported_end,
                pcm_spec,
                true,
                receive_timeout,
            )? {
                starved = true;
                break;
            } else {
                continue;
            }
        }

        let chunk = current
            .as_ref()
            .ok_or_else(|| io::Error::other("missing current decoded PCM chunk"))?;
        if chunk.format != source_format
            || chunk.channels != channels
            || Some((chunk.sample_rate, chunk.channels)) != *pcm_spec
        {
            return Err(io::Error::other(
                "decoded PCM chunk does not match the shared stream format",
            )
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
        let frames_to_copy = (requested_frames - source_frames).min(remaining_frames);
        let source_start = *current_offset_frames * bytes_per_frame;
        let source_end = source_start + frames_to_copy * bytes_per_frame;
        let destination_start = source_frames * bytes_per_frame;
        let destination_end = destination_start + frames_to_copy * bytes_per_frame;
        bytes[destination_start..destination_end]
            .copy_from_slice(&chunk.bytes[source_start..source_end]);
        source_frames += frames_to_copy;
        *current_offset_frames += frames_to_copy;
        if *current_offset_frames == chunk.frames {
            *current = None;
            *current_offset_frames = 0;
        }
    }

    if source_frames == 0 && *ended && current.is_none() && queue.is_empty() {
        return Ok((0, false, false));
    }
    let write_frames = if *ended && current.is_none() && queue.is_empty() {
        source_frames
    } else {
        requested_frames
    };
    if write_frames == 0 {
        return Ok((0, false, starved));
    }
    let write_bytes = write_frames * bytes_per_frame;
    let volume_format = match source_format {
        DecodedPcmFormat::F32 => crate::volume::OutputPcmFormat::Float32,
        DecodedPcmFormat::S32 => crate::volume::OutputPcmFormat::SignedInteger(32),
        other => {
            return Err(
                io::Error::other(format!("unsupported shared PCM format: {other:?}")).into(),
            );
        }
    };
    crate::volume::apply_playback_volume(&mut bytes[..write_bytes], volume_format);
    render_client
        .write_to_device(write_frames, &bytes[..write_bytes], None)
        .map_err(|error| {
            crate::diagnostics::emit_event(
                "wasapi_buffer_write_failed",
                &[
                    ("pipeline", "decoded_media_shared".to_string()),
                    ("buffer_frames", write_frames.to_string()),
                    ("buffer_bytes", write_bytes.to_string()),
                    ("share_mode", "shared".to_string()),
                    ("error", format!("{error:?}")),
                ],
            );
            io::Error::other(format!(
                "shared event-driven PCM write failed for {write_frames} frames: {error:?}"
            ))
        })?;
    Ok((source_frames, true, starved))
}

pub(crate) fn play(
    path: &Path,
    device: Device,
    test_pause_resume: bool,
) -> Result<(), Box<dyn Error>> {
    play_from(path, device, test_pause_resume, 0)
}

pub(crate) fn play_from(
    path: &Path,
    device: Device,
    test_pause_resume: bool,
    start_position_ms: u64,
) -> Result<(), Box<dyn Error>> {
    let (receiver, worker) =
        media_decoder::spawn_decoder_from(path.to_path_buf(), start_position_ms);
    let first_message = match receive_message_cancellable(&receiver, Duration::from_secs(10)) {
        Ok(Some(message)) => message,
        Ok(None) => {
            drop(receiver);
            let _ = worker.join();
            return Err(io::Error::other("timed out waiting for decoded media metadata").into());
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
            return Err(io::Error::other("media decoder did not send metadata first").into());
        }
    };

    println!("Input media: {}", path.display());
    println!("Detected codec: {}", info.codec);
    println!(
        "Declared source: {:?} Hz, {:?}-bit, {:?} channel(s)",
        info.source_sample_rate, info.source_bits_per_sample, info.source_channels
    );
    if info.source_channels.is_some_and(|channels| channels != 2) {
        drop(receiver);
        let _ = worker.join();
        return Err(io::Error::other(
            "this playback path currently requires stereo source audio; no channel conversion was applied",
        ).into());
    }

    let mut queue = VecDeque::new();
    let mut ended = false;
    let mut reported_end = None;
    let mut pcm_spec = None;
    let prebuffer_result = (|| -> Result<(), Box<dyn Error>> {
        while queue.len() < INITIAL_PREBUFFER_CHUNKS && !ended {
            if !receive_chunk(
                &receiver,
                &mut queue,
                &mut ended,
                &mut reported_end,
                &mut pcm_spec,
                true,
                Duration::from_secs(10),
            )? {
                return Err(
                    io::Error::other("timed out while prebuffering decoded media PCM").into(),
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
        return Err(io::Error::other("input produced no playable PCM frames").into());
    }

    let (sample_rate, channels) =
        pcm_spec.ok_or_else(|| io::Error::other("decoder did not provide a PCM format"))?;
    let decoded_format = queue
        .front()
        .map(|chunk| chunk.format)
        .ok_or_else(|| io::Error::other("decoded media prebuffer is empty"))?;
    println!(
        "Decoded PCM: {} Hz, {} channels, {}",
        sample_rate,
        channels,
        decoded_format.label()
    );
    println!(
        "Output policy: preserve decoded sample rate/channels; S32 decoder output is narrowed directly to packed signed 24-bit integer PCM, while F32 follows the existing exact-format policy."
    );
    println!(
        "AAC/Opus decoded PCM is lossy-source output, not source-bit-perfect audio. This exclusive path does not resample or remap channels; only the default-output dispatcher may retry shared mode after an exclusive format rejection."
    );

    let (audio_client, render_client, event, negotiated_format, output_format) =
        match open_exclusive_media_stream(
            &device,
            sample_rate,
            channels,
            decoded_format == DecodedPcmFormat::S32,
        ) {
            Ok(stream) => stream,
            Err(error) => {
                drop(receiver);
                let _ = worker.join();
                return Err(error);
            }
        };
    println!("Selected WASAPI exclusive format: {negotiated_format:?}");
    let endpoint_name = device.get_friendlyname()?;
    let endpoint_id = device.get_id()?;
    let shared_device_format = device
        .get_device_format()
        .map(|format| format!("{format:?}"))
        .unwrap_or_else(|error| format!("unavailable: {error:?}"));
    let conversion_path = match output_format {
        MediaPcmOutputFormat::F32 => "decoded float32 submitted unchanged",
        MediaPcmOutputFormat::S24 => "decoded float32 converted to packed signed 24-bit integer",
    };
    match output_format {
        MediaPcmOutputFormat::F32 => {
            println!("Output conversion: none; decoded F32 PCM is submitted unchanged.")
        }
        MediaPcmOutputFormat::S24 => println!(
            "Output conversion: {} to packed S24 using integer-domain narrowing or finite-value sanitization, clamping, and round-to-nearest; no dither is applied.",
            decoded_format.label()
        ),
    }

    let started = Instant::now();
    let mut current: Option<DecodedPcmChunk> = None;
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
            ("pipeline", info.codec.clone()),
            ("track_path", path.display().to_string()),
            ("endpoint_name", endpoint_name.clone()),
            ("endpoint_id", endpoint_id.clone()),
            (
                "source_sample_rate_hz",
                info.source_sample_rate
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "unknown".to_string()),
            ),
            (
                "source_bits_per_sample",
                info.source_bits_per_sample
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "unknown".to_string()),
            ),
            (
                "source_channels",
                info.source_channels
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "unknown".to_string()),
            ),
            ("decoded_sample_rate_hz", sample_rate.to_string()),
            ("decoded_channels", channels.to_string()),
            ("decoded_sample_format", "float32".to_string()),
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
                match output_format {
                    MediaPcmOutputFormat::F32 => "float32".to_string(),
                    MediaPcmOutputFormat::S24 => "packed_signed_24_bit_integer".to_string(),
                },
            ),
            ("share_mode", "exclusive".to_string()),
            ("timing_mode", "event_driven".to_string()),
            ("buffer_frames", buffer_frames.to_string()),
            ("conversion_path", conversion_path.to_string()),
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
            )).into());
        }

        let (source_frames, wrote, starved) = write_event_buffer(
            &render_client,
            &receiver,
            &mut queue,
            &mut current,
            &mut current_offset_frames,
            &mut ended,
            &mut reported_end,
            &mut pcm_spec,
            decoded_format,
            output_format,
            buffer_frames,
            Duration::from_secs(2),
        )?;
        written_frames += source_frames as u64;
        if starved {
            starvation_events += 1;
        }
        if !wrote {
            return Err(io::Error::other("could not prefill the WASAPI render buffer").into());
        }

        audio_client.start_stream()?;
        stream_started = true;
        crate::notify_playback_started(sample_rate, channels);
        println!("Decoded media playback started.");
        let mut last_endpoint_check = Instant::now();

        while current.is_some() || !queue.is_empty() || !ended {
            event.wait_for_event(1000).map_err(|error| {
                crate::diagnostics::emit_event(
                    "wasapi_render_event_failed",
                    &[
                        ("pipeline", info.codec.clone()),
                        ("error", format!("{error:?}")),
                    ],
                );
                io::Error::other(format!("WASAPI render event failed: {error:?}"))
            })?;
            crate::console_ctrl::check_cancelled()?;
            crate::handle_pause_state(&audio_client, &device, &info.codec, &mut stream_paused)?;
            if let Some(clock) = playback_clock.as_mut() {
                clock.report_if_due(crate::notify_playback_position);
            }
            crate::check_selected_endpoint_notification(&device, &info.codec)?;
            if last_endpoint_check.elapsed() >= Duration::from_secs(5) {
                crate::check_selected_endpoint_active(&device, &info.codec)?;
                last_endpoint_check = Instant::now();
            }

            if test_pause_resume && !pause_resume_tested {
                audio_client.stop_stream().map_err(|error| {
                    io::Error::other(format!("WASAPI media pause failed: {error:?}"))
                })?;
                println!("Media stream paused without resetting queued audio.");
                thread::sleep(Duration::from_millis(150));
                audio_client.start_stream().map_err(|error| {
                    io::Error::other(format!("WASAPI media resume failed: {error:?}"))
                })?;
                println!("Media stream resumed without resetting queued audio.");
                pause_resume_tested = true;
            }

            let (source_frames, wrote, starved) = write_event_buffer(
                &render_client,
                &receiver,
                &mut queue,
                &mut current,
                &mut current_offset_frames,
                &mut ended,
                &mut reported_end,
                &mut pcm_spec,
                decoded_format,
                output_format,
                buffer_frames,
                DECODE_WAIT,
            )?;
            written_frames += source_frames as u64;
            if starved {
                starvation_events += 1;
                crate::diagnostics::emit_output_starvation(
                    &info.codec,
                    "exclusive",
                    sample_rate,
                    buffer_frames,
                    source_frames,
                    started.elapsed().as_secs_f64(),
                );
            }
            if !wrote && ended && current.is_none() && queue.is_empty() {
                break;
            }
        }

        drain_final_event_buffer(buffer_frames, sample_rate);
        Ok(())
    })();

    let stop_result = if stream_started {
        audio_client.stop_stream().map_err(|error| {
            io::Error::other(format!(
                "WASAPI stop failed after media playback: {error:?}"
            ))
        })
    } else {
        Ok(())
    };

    if let Err(error) = &playback_result {
        let category = crate::diagnostics::classify_error(error.as_ref());
        crate::diagnostics::emit_event(
            "playback_terminated",
            &[
                ("pipeline", "decoded_media".to_string()),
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
                ("pipeline", "decoded_media".to_string()),
                ("stage", "stop_stream".to_string()),
                ("error", error.to_string()),
            ],
        );
    }

    drop(receiver);
    let worker_result = worker
        .join()
        .map_err(|_| io::Error::other("media decoder thread panicked"))?;
    playback_result?;
    stop_result?;
    worker_result.map_err(io::Error::other)?;

    if let Some((_, decoded_frames)) = reported_end {
        if written_frames != decoded_frames {
            return Err(io::Error::other(format!(
                "decoder reported {decoded_frames} PCM frames, but {written_frames} source frames were queued"
            )).into());
        }
    }

    let elapsed_seconds = started.elapsed().as_secs_f64();
    crate::diagnostics::emit_event(
        "playback_completed",
        &[
            ("pipeline", info.codec.clone()),
            ("endpoint_name", device.get_friendlyname()?),
            ("endpoint_id", device.get_id()?),
            ("share_mode", "exclusive".to_string()),
            ("timing_mode", "event_driven".to_string()),
            (
                "format_status",
                "initialized_selected_exact_format".to_string(),
            ),
            ("sample_rate_hz", sample_rate.to_string()),
            ("channels", channels.to_string()),
            (
                "output_format",
                match output_format {
                    MediaPcmOutputFormat::F32 => "float32".to_string(),
                    MediaPcmOutputFormat::S24 => "packed_s24".to_string(),
                },
            ),
            ("buffer_frames", buffer_frames_observed.to_string()),
            ("decoded_frames_queued", written_frames.to_string()),
            ("elapsed_seconds", format!("{elapsed_seconds:.3}")),
            (
                "decoder_starvation_observations",
                starvation_events.to_string(),
            ),
            ("result", "success".to_string()),
        ],
    );
    println!(
        "Media playback completed: {written_frames} decoded frames queued, {elapsed_seconds:.2}s wall time, {starvation_events} decoder-starvation observations.",
    );
    if test_pause_resume && !pause_resume_tested {
        println!("Media lifecycle test ended before a pause/resume cycle was needed.");
    }
    Ok(())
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
        match media_decoder::receive_message(receiver, remaining.min(DECODE_WAIT))? {
            Some(message) => return Ok(Some(message)),
            None => continue,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn receive_chunk(
    receiver: &Receiver<DecodeMessage>,
    queue: &mut VecDeque<DecodedPcmChunk>,
    ended: &mut bool,
    reported_end: &mut Option<(u64, u64)>,
    pcm_spec: &mut Option<(u32, usize)>,
    allow_s32: bool,
    timeout: Duration,
) -> Result<bool, Box<dyn Error>> {
    let Some(message) = receive_message_cancellable(receiver, timeout)? else {
        return Ok(false);
    };
    match message {
        DecodeMessage::Info(_) => {
            Err(io::Error::other("media decoder sent metadata more than once").into())
        }
        DecodeMessage::Pcm(chunk) => {
            if chunk.format != DecodedPcmFormat::F32
                && !(allow_s32 && chunk.format == DecodedPcmFormat::S32)
            {
                return Err(io::Error::other(format!(
                    "decoded media format {:?} is not supported by this playback output path",
                    chunk.format
                ))
                .into());
            }
            if chunk.channels != 2 {
                return Err(io::Error::other(format!(
                    "decoded media has {} channels; this output path requires stereo and will not remap channels",
                    chunk.channels
                )).into());
            }
            let spec = (chunk.sample_rate, chunk.channels);
            if let Some(expected) = *pcm_spec {
                if spec != expected {
                    return Err(io::Error::other(format!(
                        "decoded PCM format changed midstream from {expected:?} to {spec:?}"
                    ))
                    .into());
                }
            } else {
                if chunk.sample_rate == 0 {
                    return Err(io::Error::other("decoder returned a zero PCM sample rate").into());
                }
                *pcm_spec = Some(spec);
            }
            let expected_bytes = chunk
                .frames
                .checked_mul(chunk.channels)
                .and_then(|samples| samples.checked_mul(4))
                .ok_or_else(|| io::Error::other("decoded PCM chunk size overflow"))?;
            if chunk.bytes.len() != expected_bytes {
                return Err(io::Error::other(format!(
                    "decoded PCM chunk has {} bytes; expected {expected_bytes}",
                    chunk.bytes.len()
                ))
                .into());
            }
            queue.push_back(chunk);
            Ok(true)
        }
        DecodeMessage::End {
            packets_decoded,
            frames_decoded,
        } => {
            *reported_end = Some((packets_decoded, frames_decoded));
            *ended = true;
            Ok(true)
        }
        DecodeMessage::Error(error) => Err(io::Error::other(error).into()),
    }
}

#[allow(clippy::too_many_arguments)]
fn write_event_buffer(
    render_client: &AudioRenderClient,
    receiver: &Receiver<DecodeMessage>,
    queue: &mut VecDeque<DecodedPcmChunk>,
    current: &mut Option<DecodedPcmChunk>,
    current_offset_frames: &mut usize,
    ended: &mut bool,
    reported_end: &mut Option<(u64, u64)>,
    pcm_spec: &mut Option<(u32, usize)>,
    source_format: DecodedPcmFormat,
    output_format: MediaPcmOutputFormat,
    buffer_frames: usize,
    receive_timeout: Duration,
) -> Result<(usize, bool, bool), Box<dyn Error>> {
    let (_, channels) = pcm_spec.ok_or_else(|| io::Error::other("missing decoded PCM format"))?;
    let source_bytes_per_frame = channels * 4;
    let output_bytes_per_sample = match output_format {
        MediaPcmOutputFormat::F32 => 4,
        MediaPcmOutputFormat::S24 => 3,
    };
    let output_bytes_per_frame = channels * output_bytes_per_sample;
    let buffer_bytes = buffer_frames
        .checked_mul(output_bytes_per_frame)
        .ok_or_else(|| io::Error::other("WASAPI render-buffer byte size overflow"))?;
    let mut bytes = vec![0_u8; buffer_bytes];
    let mut source_frames = 0_usize;
    let mut starved = false;

    while source_frames < buffer_frames {
        if current.is_none() {
            if let Some(chunk) = queue.pop_front() {
                *current = Some(chunk);
                *current_offset_frames = 0;
            } else if *ended {
                break;
            } else if !receive_chunk(
                receiver,
                queue,
                ended,
                reported_end,
                pcm_spec,
                true,
                receive_timeout,
            )? {
                starved = true;
                break;
            } else {
                continue;
            }
        }

        let chunk = current
            .as_ref()
            .ok_or_else(|| io::Error::other("missing current decoded PCM chunk"))?;
        if chunk.format != source_format
            || chunk.channels != channels
            || Some((chunk.sample_rate, chunk.channels)) != *pcm_spec
        {
            return Err(io::Error::other(
                "decoded PCM chunk does not match the opened WASAPI stream format",
            )
            .into());
        }
        if chunk.bytes.len() != chunk.frames * source_bytes_per_frame {
            return Err(io::Error::other("decoded PCM chunk is not frame-aligned").into());
        }

        let remaining_frames = chunk.frames.saturating_sub(*current_offset_frames);
        if remaining_frames == 0 {
            *current = None;
            *current_offset_frames = 0;
            continue;
        }
        let frames_to_copy = (buffer_frames - source_frames).min(remaining_frames);
        let source_start = *current_offset_frames * source_bytes_per_frame;
        let source_end = source_start + frames_to_copy * source_bytes_per_frame;
        let destination_start = source_frames * output_bytes_per_frame;
        let destination_end = destination_start + frames_to_copy * output_bytes_per_frame;
        let source_slice = &chunk.bytes[source_start..source_end];
        let destination_slice = &mut bytes[destination_start..destination_end];
        match (source_format, output_format) {
            (DecodedPcmFormat::F32, MediaPcmOutputFormat::F32) => {
                destination_slice.copy_from_slice(source_slice)
            }
            (DecodedPcmFormat::F32, MediaPcmOutputFormat::S24) => {
                copy_float_samples_to_s24(source_slice, destination_slice)?
            }
            (DecodedPcmFormat::S32, MediaPcmOutputFormat::S24) => {
                copy_s32_samples_to_s24(source_slice, destination_slice)?
            }
            (DecodedPcmFormat::S32, MediaPcmOutputFormat::F32) => {
                return Err(io::Error::other(
                    "S32 decoded PCM must not be routed through a float32 output stream",
                )
                .into());
            }
            (format, output) => {
                return Err(io::Error::other(format!(
                    "unsupported decoded/output PCM combination: {format:?} -> {output:?}"
                ))
                .into());
            }
        }

        source_frames += frames_to_copy;
        *current_offset_frames += frames_to_copy;
        if *current_offset_frames == chunk.frames {
            *current = None;
            *current_offset_frames = 0;
        }
    }

    if source_frames == 0 && *ended && current.is_none() && queue.is_empty() {
        return Ok((0, false, false));
    }

    crate::volume::apply_playback_volume(
        &mut bytes,
        match output_format {
            MediaPcmOutputFormat::F32 => crate::volume::OutputPcmFormat::Float32,
            MediaPcmOutputFormat::S24 => crate::volume::OutputPcmFormat::SignedInteger(24),
        },
    );
    render_client
        .write_to_device(buffer_frames, &bytes, None)
        .map_err(|error| {
            crate::diagnostics::emit_event(
                "wasapi_buffer_write_failed",
                &[
                    ("pipeline", "decoded_media".to_string()),
                    ("buffer_frames", buffer_frames.to_string()),
                    ("buffer_bytes", bytes.len().to_string()),
                    ("required_full_packet", "true".to_string()),
                    ("error", format!("{error:?}")),
                ],
            );
            io::Error::other(format!(
                "exclusive event-driven float write failed for full packet of {buffer_frames} frames ({} bytes): {error:?}",
                bytes.len()
            ))
        })?;
    Ok((source_frames, true, starved))
}

fn drain_final_event_buffer(buffer_frames: usize, sample_rate: u32) {
    let duration = Duration::from_secs_f64(buffer_frames as f64 / sample_rate as f64);
    thread::sleep(duration + Duration::from_millis(2));
}

fn copy_s32_samples_to_s24(source: &[u8], destination: &mut [u8]) -> Result<(), Box<dyn Error>> {
    if source.len() % 4 != 0 || destination.len() != (source.len() / 4) * 3 {
        return Err(
            io::Error::other("S32 to S24 conversion received a misaligned sample buffer").into(),
        );
    }

    for (source_sample, destination_sample) in
        source.chunks_exact(4).zip(destination.chunks_exact_mut(3))
    {
        let sample = i32::from_le_bytes(source_sample.try_into()?);
        // Keep conversion in the integer domain: round to nearest (ties
        // away from zero), saturate to signed 24-bit, then pack little-endian.
        let wide = i64::from(sample);
        let magnitude = wide.unsigned_abs();
        let rounded_magnitude = (magnitude + 128) >> 8;
        let rounded = if wide < 0 {
            -(rounded_magnitude as i64)
        } else {
            rounded_magnitude as i64
        };
        let narrowed = rounded.clamp(-8_388_608, 8_388_607) as i32;
        let bytes = narrowed.to_le_bytes();
        destination_sample.copy_from_slice(&bytes[..3]);
    }
    Ok(())
}

fn copy_float_samples_to_s24(source: &[u8], destination: &mut [u8]) -> Result<(), Box<dyn Error>> {
    if source.len() % 4 != 0 || destination.len() != (source.len() / 4) * 3 {
        return Err(
            io::Error::other("F32 to S24 conversion received a misaligned sample buffer").into(),
        );
    }

    for (source_sample, destination_sample) in
        source.chunks_exact(4).zip(destination.chunks_exact_mut(3))
    {
        let value = f32::from_le_bytes([
            source_sample[0],
            source_sample[1],
            source_sample[2],
            source_sample[3],
        ]);
        let finite_value = if value.is_finite() { value } else { 0.0 };
        let scaled = (finite_value.clamp(-1.0, 1.0) * 8_388_608.0).round();
        let integer = scaled.clamp(-8_388_608.0, 8_388_607.0) as i32;
        let bytes = integer.to_le_bytes();
        destination_sample.copy_from_slice(&bytes[..3]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{copy_float_samples_to_s24, copy_s32_samples_to_s24};

    #[test]
    fn float_to_s24_conversion_clamps_and_rounds_signed_samples() {
        let source: Vec<u8> = [0.0_f32, 0.5, -0.5, 1.0, -1.0, f32::NAN]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect();
        let mut destination = vec![0_u8; 18];
        copy_float_samples_to_s24(&source, &mut destination).unwrap();
        assert_eq!(
            destination,
            [
                0x00, 0x00, 0x00, // zero
                0x00, 0x00, 0x40, // +0.5
                0x00, 0x00, 0xc0, // -0.5
                0xff, 0xff, 0x7f, // +1.0 saturates to max S24
                0x00, 0x00, 0x80, // -1.0 maps to min S24
                0x00, 0x00, 0x00, // non-finite values become silence
            ]
        );
    }

    #[test]
    fn s32_to_s24_conversion_preserves_sign_and_rounds_in_integer_domain() {
        let source: Vec<u8> = [
            0_i32,
            256,
            -256,
            0x4000_0000,
            -0x4000_0000,
            i32::MAX,
            i32::MIN,
        ]
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect();
        let mut destination = vec![0_u8; 21];
        copy_s32_samples_to_s24(&source, &mut destination).unwrap();
        assert_eq!(
            destination,
            [
                0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0xff, 0xff, 0xff, 0x00, 0x00, 0x40, 0x00, 0x00,
                0xc0, 0xff, 0xff, 0x7f, 0x00, 0x00, 0x80,
            ]
        );
    }

    #[test]
    fn s32_to_s24_conversion_rejects_misaligned_buffers() {
        assert!(copy_s32_samples_to_s24(&[0, 0, 0], &mut [0, 0, 0]).is_err());
    }

    #[test]
    fn float_to_s24_conversion_rejects_misaligned_buffers() {
        assert!(copy_float_samples_to_s24(&[0, 0, 0], &mut [0, 0, 0]).is_err());
    }
}
