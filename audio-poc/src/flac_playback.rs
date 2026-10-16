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
    play_inner(path, device, false)
}

pub(crate) fn play_lifecycle(path: &Path, device: Device) -> Result<(), Box<dyn Error>> {
    play_inner(path, device, true)
}

fn play_inner(path: &Path, device: Device, test_pause_resume: bool) -> Result<(), Box<dyn Error>> {
    flac::ensure_file_is_bounded(path)?;
    let path = path.to_path_buf();
    let display_path = path.clone();
    let (receiver, worker) = spawn_decoder(path);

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

    let started = Instant::now();
    let mut current: Option<PcmChunk> = None;
    let mut current_offset_frames = 0_usize;
    let mut stream_started = false;
    let mut written_frames = 0_u64;
    let mut starvation_events = 0_u64;
    let mut pause_resume_tested = false;
    let mut buffer_frames_observed = 0_usize;

    let playback_result = (|| -> Result<(), Box<dyn Error>> {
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
        println!("FLAC playback started.");

        while current.is_some() || !queue.is_empty() || !ended {
            event.wait_for_event(1000).map_err(|error| {
                io::Error::other(format!("WASAPI render event failed: {error:?}"))
            })?;
            crate::console_ctrl::check_cancelled()?;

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
        None,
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

    let float_format = WaveFormat::new(
        32,
        32,
        &SampleType::Float,
        sample_rate as usize,
        channels,
        None,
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
        None,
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
            return Err(io::Error::other(format!(
                "output device rejected exact exclusive PCM format ({format_description}): {error:?}. No shared-mode or resampling fallback was attempted."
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

    render_client
        .write_to_device(buffer_frames, &bytes, None)
        .map_err(|error| {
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
