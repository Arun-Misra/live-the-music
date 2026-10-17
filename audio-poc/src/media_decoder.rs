use std::{
    fs::File,
    io,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    thread,
    time::Duration,
};

use symphonia::{
    core::{
        audio::{AudioBytes, GenericAudioBufferRef},
        codecs::audio::{AudioDecoderOptions, well_known::CODEC_ID_FLAC},
        errors::Error as SymphoniaError,
        formats::{FormatOptions, SeekMode, SeekTo, TrackType, probe::Hint},
        io::MediaSourceStream,
        meta::MetadataOptions,
        units::Time,
    },
    default::get_probe,
};

use crate::codec_registry::get_codec_registry;

const MAX_INPUT_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const DECODE_QUEUE_CHUNKS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecodedPcmFormat {
    U8,
    S16,
    S24,
    S32,
    F32,
    F64,
}

impl DecodedPcmFormat {
    fn bytes_per_sample(self) -> usize {
        match self {
            Self::U8 => 1,
            Self::S16 => 2,
            Self::S24 => 3,
            Self::S32 | Self::F32 => 4,
            Self::F64 => 8,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::U8 => "U8",
            Self::S16 => "S16",
            Self::S24 => "S24",
            Self::S32 => "S32",
            Self::F32 => "F32",
            Self::F64 => "F64",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct DecodedTrackInfo {
    pub codec: String,
    pub source_sample_rate: Option<u32>,
    pub source_bits_per_sample: Option<u32>,
    pub source_channels: Option<usize>,
}

#[derive(Debug)]
pub(crate) struct DecodedPcmChunk {
    pub format: DecodedPcmFormat,
    pub sample_rate: u32,
    pub channels: usize,
    pub frames: usize,
    /// Interleaved bytes in the decoder's native PCM sample representation.
    /// This is decoded PCM, not necessarily the original source representation.
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub(crate) enum DecodeMessage {
    Info(DecodedTrackInfo),
    Pcm(DecodedPcmChunk),
    End {
        packets_decoded: u64,
        frames_decoded: u64,
    },
    Error(String),
}

/// Metadata discovered by probing a local media file without decoding the full track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalMediaMetadata {
    pub codec: String,
    pub sample_rate_hz: Option<u32>,
    pub channels: Option<u16>,
    pub bits_per_sample: Option<u32>,
    pub duration_ms: Option<u64>,
}

/// Probe the selected audio track without starting a decoder or output stream.
pub(crate) fn probe_local_file(path: &Path) -> Result<LocalMediaMetadata, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("could not inspect input file: {error}"))?;
    if !metadata.is_file() {
        return Err("input path is not a regular file".to_string());
    }
    if metadata.len() > MAX_INPUT_BYTES {
        return Err(format!(
            "input file is {} bytes; limit is {MAX_INPUT_BYTES} bytes",
            metadata.len()
        ));
    }

    let file = File::open(path).map_err(|error| format!("could not open input file: {error}"))?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|value| value.to_str()) {
        hint.with_extension(extension);
    }
    let format_reader = get_probe()
        .probe(
            &hint,
            source,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|error| format!("could not parse media container: {error}"))?;

    let track = format_reader
        .default_track(TrackType::Audio)
        .ok_or_else(|| "input has no default audio track".to_string())?;
    let codec_params = track
        .codec_params
        .as_ref()
        .ok_or_else(|| "audio track has no codec parameters".to_string())?;
    let audio_params = codec_params
        .audio()
        .ok_or_else(|| "selected track is not audio".to_string())?;

    let duration_ms = track
        .num_frames
        .zip(audio_params.sample_rate)
        .filter(|(_, sample_rate)| *sample_rate > 0)
        .map(|(frames, sample_rate)| {
            ((u128::from(frames) * 1_000) / u128::from(sample_rate)).min(u128::from(u64::MAX))
                as u64
        });

    Ok(LocalMediaMetadata {
        codec: format!("{:?}", audio_params.codec),
        sample_rate_hz: audio_params.sample_rate,
        channels: audio_params
            .channels
            .as_ref()
            .map(|channels| channels.count().min(u16::MAX as usize) as u16),
        bits_per_sample: audio_params.bits_per_sample,
        duration_ms,
    })
}

pub(crate) fn spawn_decoder(
    path: PathBuf,
) -> (
    Receiver<DecodeMessage>,
    thread::JoinHandle<Result<(), String>>,
) {
    spawn_decoder_from(path, 0)
}

pub(crate) fn spawn_decoder_from(
    path: PathBuf,
    start_position_ms: u64,
) -> (
    Receiver<DecodeMessage>,
    thread::JoinHandle<Result<(), String>>,
) {
    let (sender, receiver) = mpsc::sync_channel(DECODE_QUEUE_CHUNKS);
    let worker = thread::spawn(move || decode_file(&path, sender, start_position_ms));
    (receiver, worker)
}

fn spawn_decoder_with_capacity(
    path: PathBuf,
    queue_capacity: usize,
) -> (
    Receiver<DecodeMessage>,
    thread::JoinHandle<Result<(), String>>,
) {
    let (sender, receiver) = mpsc::sync_channel(queue_capacity);
    let worker = thread::spawn(move || decode_file(&path, sender, 0));
    (receiver, worker)
}

pub(crate) fn receive_message(
    receiver: &Receiver<DecodeMessage>,
    timeout: Duration,
) -> io::Result<Option<DecodeMessage>> {
    match receiver.recv_timeout(timeout) {
        Ok(message) => Ok(Some(message)),
        Err(RecvTimeoutError::Timeout) => Ok(None),
        Err(RecvTimeoutError::Disconnected) => Err(io::Error::other(
            "decoder worker exited without an end-of-stream message",
        )),
    }
}

fn decode_file(
    path: &Path,
    sender: SyncSender<DecodeMessage>,
    start_position_ms: u64,
) -> Result<(), String> {
    let result = decode_file_inner(path, &sender, start_position_ms);
    if let Err(error) = &result {
        let _ = sender.send(DecodeMessage::Error(error.clone()));
    }
    result
}

fn decode_file_inner(
    path: &Path,
    sender: &SyncSender<DecodeMessage>,
    start_position_ms: u64,
) -> Result<(), String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("could not inspect input file: {error}"))?;
    if !metadata.is_file() {
        return Err("input path is not a regular file".to_string());
    }
    if metadata.len() > MAX_INPUT_BYTES {
        return Err(format!(
            "input file is {} bytes; limit is {MAX_INPUT_BYTES} bytes",
            metadata.len()
        ));
    }

    let file = File::open(path).map_err(|error| format!("could not open input file: {error}"))?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|value| value.to_str()) {
        hint.with_extension(extension);
    }

    let mut format_reader = get_probe()
        .probe(
            &hint,
            source,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|error| format!("could not parse media container: {error}"))?;

    let (track_id, codec_params) = {
        let track = format_reader
            .default_track(TrackType::Audio)
            .ok_or_else(|| "input has no default audio track".to_string())?;
        let params = track
            .codec_params
            .as_ref()
            .ok_or_else(|| "audio track has no codec parameters".to_string())?
            .audio()
            .ok_or_else(|| "selected track is not audio".to_string())?
            .clone();

        // Symphonia 0.6.1 has a confirmed 33-bit stereo side-channel bug in
        // 32-bit FLAC decoding. Keep the strict FLAC playback guard in effect
        // for every decoder entry point, including this generic pipeline.
        if params.codec == CODEC_ID_FLAC
            && params.bits_per_sample == Some(32)
            && params
                .channels
                .as_ref()
                .is_some_and(|channels| channels.count() == 2)
        {
            return Err(
                "32-bit stereo FLAC is temporarily disabled: Symphonia 0.6.1 has a confirmed 33-bit stereo side-channel bug; refusing to decode."
                    .to_string(),
            );
        }
        (track.id, params)
    };

    if start_position_ms > 0 {
        format_reader
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: Time::try_from_secs_f64(start_position_ms as f64 / 1_000.0).ok_or_else(
                        || format!("seek position {start_position_ms} ms is out of range"),
                    )?,
                    track_id: Some(track_id),
                },
            )
            .map_err(|error| {
                format!("could not seek media decoder to {start_position_ms} ms: {error}")
            })?;
    }

    let info = DecodedTrackInfo {
        codec: format!("{:?}", codec_params.codec),
        source_sample_rate: codec_params.sample_rate,
        source_bits_per_sample: codec_params.bits_per_sample,
        source_channels: codec_params
            .channels
            .as_ref()
            .map(|channels| channels.count()),
    };
    sender
        .send(DecodeMessage::Info(info))
        .map_err(|_| "decoding cancelled before the first packet".to_string())?;

    let is_flac = codec_params.codec == CODEC_ID_FLAC;
    let mut decoder = get_codec_registry()
        .make_audio_decoder(&codec_params, &AudioDecoderOptions::default().verify(true))
        .map_err(|error| format!("no usable decoder for this audio track: {error}"))?;

    let mut packets_decoded = 0_u64;
    let mut frames_decoded = 0_u64;
    loop {
        let packet = match format_reader.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(error) => return Err(format!("container demux failed: {error}")),
        };
        if packet.track_id != track_id {
            continue;
        }

        let decoded = decoder
            .decode(&packet)
            .map_err(|error| format!("audio decode failed: {error}"))?;
        let frames = decoded.frames();
        if frames == 0 {
            continue;
        }

        let spec = decoded.spec();
        let format = match &decoded {
            GenericAudioBufferRef::U8(_) => DecodedPcmFormat::U8,
            GenericAudioBufferRef::S16(_) => DecodedPcmFormat::S16,
            GenericAudioBufferRef::S24(_) => DecodedPcmFormat::S24,
            GenericAudioBufferRef::S32(_) => DecodedPcmFormat::S32,
            GenericAudioBufferRef::F32(_) => DecodedPcmFormat::F32,
            GenericAudioBufferRef::F64(_) => DecodedPcmFormat::F64,
            _ => {
                return Err("decoder returned an unsupported PCM sample representation".to_string());
            }
        };
        let channels = spec.channels().count();
        let expected_bytes = frames
            .checked_mul(channels)
            .and_then(|samples| samples.checked_mul(format.bytes_per_sample()))
            .ok_or_else(|| "decoded PCM chunk size overflow".to_string())?;
        let mut bytes = vec![0_u8; expected_bytes];
        match &decoded {
            GenericAudioBufferRef::U8(buffer) => buffer.copy_bytes_interleaved(&mut bytes),
            GenericAudioBufferRef::S16(buffer) => buffer.copy_bytes_interleaved(&mut bytes),
            GenericAudioBufferRef::S24(buffer) => buffer.copy_bytes_interleaved(&mut bytes),
            GenericAudioBufferRef::S32(buffer) => buffer.copy_bytes_interleaved(&mut bytes),
            GenericAudioBufferRef::F32(buffer) => buffer.copy_bytes_interleaved(&mut bytes),
            GenericAudioBufferRef::F64(buffer) => buffer.copy_bytes_interleaved(&mut bytes),
            _ => unreachable!("unsupported PCM representation rejected above"),
        }
        if bytes.len() != expected_bytes {
            return Err(format!(
                "decoder produced {} PCM bytes for a chunk requiring {expected_bytes}",
                bytes.len()
            ));
        }

        frames_decoded = frames_decoded
            .checked_add(frames as u64)
            .ok_or_else(|| "decoded frame count overflow".to_string())?;
        packets_decoded = packets_decoded
            .checked_add(1)
            .ok_or_else(|| "decoded packet count overflow".to_string())?;

        sender
            .send(DecodeMessage::Pcm(DecodedPcmChunk {
                format,
                sample_rate: spec.rate(),
                channels,
                frames,
                bytes,
            }))
            .map_err(|_| "decoding cancelled while producing PCM".to_string())?;
    }

    let verification = if start_position_ms == 0 {
        decoder.finalize().verify_ok
    } else {
        // A seek decodes only a suffix, so the whole-stream FLAC MD5 cannot be checked.
        let _ = decoder.finalize();
        None
    };
    if is_flac && verification == Some(false) {
        return Err("FLAC STREAMINFO MD5 verification failed".to_string());
    }
    if frames_decoded == 0 {
        return Err("decoder completed without producing any audio frames".to_string());
    }

    sender
        .send(DecodeMessage::End {
            packets_decoded,
            frames_decoded,
        })
        .map_err(|_| "decoding cancelled before end of stream".to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, time::Duration};

    use super::{
        DecodeMessage, DecodedPcmFormat, receive_message, spawn_decoder, spawn_decoder_from,
        spawn_decoder_with_capacity,
    };

    fn collect(
        path: &str,
    ) -> (
        String,
        Vec<(DecodedPcmFormat, u32, usize, usize, Vec<u8>)>,
        u64,
        u64,
    ) {
        let (receiver, worker) = spawn_decoder(PathBuf::from(path));
        let mut codec = String::new();
        let mut chunks = Vec::new();
        let (packets, frames) = loop {
            let message = receive_message(&receiver, Duration::from_secs(10))
                .expect("receive should succeed")
                .expect("decoder should send messages before timeout");
            match message {
                DecodeMessage::Info(info) => {
                    codec = info.codec;
                    assert!(info.source_sample_rate.is_some());
                    assert!(info.source_channels.is_some());
                }
                DecodeMessage::Pcm(chunk) => {
                    assert_eq!(
                        chunk.bytes.len(),
                        chunk.frames * chunk.channels * chunk.format.bytes_per_sample()
                    );
                    chunks.push((
                        chunk.format,
                        chunk.sample_rate,
                        chunk.channels,
                        chunk.frames,
                        chunk.bytes,
                    ));
                }
                DecodeMessage::End {
                    packets_decoded,
                    frames_decoded,
                } => break (packets_decoded, frames_decoded),
                DecodeMessage::Error(error) => panic!("decode failed: {error}"),
            }
        };

        worker
            .join()
            .expect("decoder worker should not panic")
            .expect("decode worker should succeed");
        (codec, chunks, packets, frames)
    }

    #[test]
    fn seeking_decoder_starts_from_requested_media_time() {
        let (receiver, worker) =
            spawn_decoder_from(PathBuf::from("test-assets/stereo-192k-s24.flac"), 1_000);
        let mut decoded_frames = 0_u64;
        loop {
            match receive_message(&receiver, Duration::from_secs(10))
                .expect("decoder receiver should stay connected")
                .expect("seeked decoder should emit a message")
            {
                DecodeMessage::Info(_) => {}
                DecodeMessage::Pcm(chunk) => decoded_frames += chunk.frames as u64,
                DecodeMessage::End { frames_decoded, .. } => {
                    assert_eq!(decoded_frames, frames_decoded);
                    break;
                }
                DecodeMessage::Error(error) => panic!("seeked decode failed: {error}"),
            }
        }
        worker
            .join()
            .expect("seek worker should not panic")
            .expect("seek decode should succeed");
        assert!(decoded_frames > 0);
        assert!(
            decoded_frames < 384_000,
            "seek should decode only the remaining suffix"
        );
    }

    fn assert_stereo_channels_are_preserved(
        chunks: &[(DecodedPcmFormat, u32, usize, usize, Vec<u8>)],
    ) {
        let mut left_peak = 0.0_f32;
        let mut right_peak = 0.0_f32;
        let mut different_frames = 0_u64;

        for (format, _, channels, frames, bytes) in chunks {
            assert_eq!(*format, DecodedPcmFormat::F32);
            assert_eq!(*channels, 2);
            assert_eq!(bytes.len(), frames * channels * 4);
            for frame in 0..*frames {
                let offset = frame * 8;
                let left = f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
                let right = f32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap());
                left_peak = left_peak.max(left.abs());
                right_peak = right_peak.max(right.abs());
                if (left - right).abs() > 1.0e-5 {
                    different_frames += 1;
                }
            }
        }

        assert!(
            left_peak > 1.0e-4,
            "left channel should contain decoded signal"
        );
        assert!(
            right_peak > 1.0e-4,
            "right channel should contain decoded signal"
        );
        assert!(
            different_frames > 0,
            "left and right channels should not be identical"
        );
    }

    #[test]
    fn streams_aac_lc_as_float_pcm_chunks_with_distinct_stereo_channels() {
        let (codec, chunks, packets, frames) = collect("test-assets/stereo-aac.m4a");
        assert!(!codec.is_empty());
        assert!(!chunks.is_empty());
        assert!(packets > 0);
        assert_eq!(frames, 46_080);
        assert_eq!(
            frames,
            chunks.iter().map(|chunk| chunk.3 as u64).sum::<u64>()
        );
        assert!(chunks.iter().all(|chunk| {
            chunk.0 == DecodedPcmFormat::F32 && chunk.1 == 44_100 && chunk.2 == 2
        }));
        assert_stereo_channels_are_preserved(&chunks);
    }

    #[test]
    fn streams_opus_as_float_pcm_chunks_with_distinct_stereo_channels() {
        let (codec, chunks, packets, frames) = collect("test-assets/stereo-opus.ogg");
        assert!(!codec.is_empty());
        assert!(!chunks.is_empty());
        assert!(packets > 0);
        assert_eq!(frames, 48_000);
        assert_eq!(
            frames,
            chunks.iter().map(|chunk| chunk.3 as u64).sum::<u64>()
        );
        assert!(chunks.iter().all(|chunk| {
            chunk.0 == DecodedPcmFormat::F32 && chunk.1 == 48_000 && chunk.2 == 2
        }));
        assert_stereo_channels_are_preserved(&chunks);
    }

    #[test]
    fn reports_missing_input_as_a_decoder_error() {
        let (receiver, worker) = spawn_decoder(PathBuf::from("test-assets/does-not-exist.media"));
        let message = receive_message(&receiver, Duration::from_secs(10))
            .expect("receiving decoder error should succeed")
            .expect("decoder should report an error");
        match message {
            DecodeMessage::Error(error) => {
                assert!(error.contains("could not inspect input file"));
            }
            other => panic!("expected input error, got {other:?}"),
        }
        assert!(worker.join().expect("worker should not panic").is_err());
    }

    #[test]
    fn truncated_media_returns_a_decoder_error() {
        let original = std::fs::read("test-assets/stereo-aac.m4a")
            .expect("the valid AAC fixture should be readable");
        let truncated_path = std::env::temp_dir().join(format!(
            "livethemusic-truncated-media-{}.m4a",
            std::process::id()
        ));
        std::fs::write(&truncated_path, &original[..original.len().min(64)])
            .expect("the truncated fixture should be written");

        let (receiver, worker) = spawn_decoder(truncated_path.clone());
        let error = loop {
            let message = receive_message(&receiver, Duration::from_secs(5))
                .expect("decoder channel should remain connected");
            match message {
                Some(DecodeMessage::Error(error)) => break error,
                Some(DecodeMessage::End { .. }) => {
                    panic!("truncated media must not be reported as successful end-of-stream")
                }
                Some(_) => {}
                None => panic!("truncated media timed out instead of returning an error"),
            }
        };

        drop(receiver);
        let worker_result = worker
            .join()
            .expect("decoder worker should not panic on malformed input");
        std::fs::remove_file(&truncated_path)
            .expect("temporary truncated fixture should be removed");
        assert!(
            error.contains("could not parse media container")
                || error.contains("container demux failed")
                || error.contains("audio decode failed"),
            "unexpected malformed-media error: {error}"
        );
        assert!(
            worker_result.is_err(),
            "truncated media must not decode successfully"
        );
    }

    #[test]
    fn decoder_worker_exits_when_consumer_is_dropped() {
        let (receiver, worker) = spawn_decoder(PathBuf::from("test-assets/stereo-aac.m4a"));
        let first = receive_message(&receiver, Duration::from_secs(5))
            .expect("decoder channel should remain connected")
            .expect("decoder should publish metadata");
        assert!(
            matches!(first, DecodeMessage::Info(_)),
            "decoder should publish metadata before PCM"
        );

        // The receiver is dropped only after the worker has started decoding.
        // Its next bounded send must fail rather than leave a worker blocked.
        drop(receiver);
        let result = worker.join().expect("decoder worker should not panic");
        assert!(
            result.is_err(),
            "worker should stop when its bounded output receiver is dropped"
        );
    }

    #[test]
    fn rejects_32_bit_stereo_flac_before_decoding() {
        let (receiver, worker) = spawn_decoder(PathBuf::from("test-assets/stereo-48k-s32.flac"));
        let message = receive_message(&receiver, Duration::from_secs(10))
            .expect("receive should succeed")
            .expect("decoder should report the guarded input");
        match message {
            DecodeMessage::Error(error) => {
                assert!(error.contains("32-bit stereo FLAC is temporarily disabled"));
            }
            other => panic!("expected guarded FLAC error, got {other:?}"),
        }
        assert!(worker.join().expect("worker should not panic").is_err());
    }
    #[test]
    fn decoder_cancellation_unblocks_a_producer_waiting_for_buffer_capacity() {
        let (receiver, worker) =
            spawn_decoder_with_capacity(PathBuf::from("test-assets/stereo-aac.m4a"), 0);

        let first = receive_message(&receiver, Duration::from_secs(5))
            .expect("decoder channel should remain connected")
            .expect("decoder should publish metadata");
        assert!(matches!(first, DecodeMessage::Info(_)));

        let pcm = receive_message(&receiver, Duration::from_secs(5))
            .expect("decoder should stay connected while buffering")
            .expect("decoder should produce a PCM chunk");
        assert!(matches!(pcm, DecodeMessage::Pcm(_)));

        // A zero-capacity channel is a rendezvous: after the PCM handoff, the
        // next send cannot complete until the consumer receives again. Dropping
        // the receiver must release that blocked producer.
        drop(receiver);
        let result = worker
            .join()
            .expect("decoder worker should not panic during stop");
        assert!(
            result.is_err(),
            "decoder must exit with cancellation instead of remaining blocked"
        );
    }
}

#[cfg(test)]
mod metadata_probe_tests {
    use super::probe_local_file;
    use std::path::Path;

    #[test]
    fn probes_duration_and_source_format_from_flac_streaminfo() {
        let info = probe_local_file(Path::new("test-assets/stereo-192k-s24.flac")).unwrap();
        assert_eq!(info.sample_rate_hz, Some(192_000));
        assert_eq!(info.channels, Some(2));
        assert_eq!(info.bits_per_sample, Some(24));
        assert_eq!(info.duration_ms, Some(2_000));
    }

    #[test]
    fn probes_short_flac_duration_without_decoding_the_track() {
        let info = probe_local_file(Path::new("test-assets/stereo-192k-s24-short.flac")).unwrap();
        assert_eq!(info.duration_ms, Some(5));
    }

    #[test]
    fn reports_missing_file_during_metadata_probe() {
        let error = probe_local_file(Path::new("test-assets/does-not-exist.flac")).unwrap_err();
        assert!(error.contains("could not inspect input file"));
    }
}
