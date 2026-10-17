use std::{
    fs::File,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    thread,
    time::Duration,
};

use symphonia::{
    core::{
        audio::{Audio, AudioBytes, GenericAudioBufferRef},
        codecs::audio::{AudioDecoderOptions, well_known::CODEC_ID_FLAC},
        errors::Error as SymphoniaError,
        formats::{FormatOptions, SeekMode, SeekTo, TrackType, probe::Hint},
        io::MediaSourceStream,
        meta::MetadataOptions,
        units::Time,
    },
    default::get_probe,
};

const MAX_FLAC_FILE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const DECODE_QUEUE_CHUNKS: usize = 4;

pub(crate) fn ensure_file_is_bounded(path: &Path) -> io::Result<()> {
    let metadata = std::fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "FLAC input path is not a regular file",
        ));
    }
    if metadata.len() > MAX_FLAC_FILE_BYTES {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!(
                "FLAC file is {} bytes; the configured limit is {} bytes",
                metadata.len(),
                MAX_FLAC_FILE_BYTES
            ),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PcmFormat {
    S16,
    S24,
    S32,
}

impl PcmFormat {
    #[cfg(test)]
    pub(crate) fn bits(self) -> u16 {
        match self {
            Self::S16 => 16,
            Self::S24 => 24,
            Self::S32 => 32,
        }
    }

    #[cfg(test)]
    pub(crate) fn bytes_per_sample(self) -> usize {
        usize::from(self.bits() / 8)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct FlacInfo {
    pub sample_rate: u32,
    pub bits_per_sample: u32,
    pub channels: usize,
    pub total_frames: Option<u64>,
}

#[derive(Debug, Clone)]
pub(crate) struct PcmChunk {
    pub format: PcmFormat,
    pub frames: usize,
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub(crate) enum DecodeMessage {
    Info(FlacInfo),
    Pcm(PcmChunk),
    End { md5_verified: Option<bool> },
    Error(String),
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
    ensure_file_is_bounded(path).map_err(|error| format!("invalid FLAC input file: {error}"))?;
    let file = File::open(path).map_err(|error| format!("could not open FLAC file: {error}"))?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("flac");
    let mut format_reader = get_probe()
        .probe(
            &hint,
            source,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|error| format!("could not parse FLAC container: {error}"))?;

    let (track_id, codec_params) = {
        let track = format_reader
            .default_track(TrackType::Audio)
            .ok_or_else(|| "FLAC file has no default audio track".to_string())?;
        let params = track
            .codec_params
            .as_ref()
            .ok_or_else(|| "FLAC audio track has no codec parameters".to_string())?
            .audio()
            .ok_or_else(|| "FLAC track does not contain audio codec parameters".to_string())?
            .clone();
        if params.codec != CODEC_ID_FLAC {
            return Err("input is not a FLAC audio stream".to_string());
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
                format!("could not seek FLAC decoder to {start_position_ms} ms: {error}")
            })?;
    }

    let sample_rate = codec_params
        .sample_rate
        .ok_or_else(|| "FLAC stream does not declare a sample rate".to_string())?;
    let bits_per_sample = codec_params
        .bits_per_sample
        .ok_or_else(|| "FLAC stream does not declare its bit depth".to_string())?;
    let channels = codec_params
        .channels
        .as_ref()
        .ok_or_else(|| "FLAC stream does not declare its channel layout".to_string())?
        .count();

    if sample_rate == 0 || sample_rate > 384_000 {
        return Err(format!("unsupported FLAC sample rate: {sample_rate} Hz"));
    }
    if channels != 2 {
        return Err(format!(
            "the bit-preserving playback path currently requires stereo FLAC; this file has {channels} channel(s). No downmix was applied."
        ));
    }
    if bits_per_sample == 32 {
        return Err(
            "32-bit stereo FLAC is temporarily disabled: Symphonia 0.6.1 has a confirmed 33-bit stereo side-channel bug that can panic or corrupt decoded audio. Refusing to decode until the decoder is patched."
                .to_string(),
        );
    }
    if !matches!(bits_per_sample, 16 | 24) {
        return Err(format!(
            "the bit-preserving playback path currently supports 16- and 24-bit FLAC; this file is {bits_per_sample}-bit. No bit-depth conversion was applied."
        ));
    }

    let info = FlacInfo {
        sample_rate,
        bits_per_sample,
        channels,
        total_frames: None,
    };
    sender
        .send(DecodeMessage::Info(info.clone()))
        .map_err(|_| "playback stopped before FLAC decoding began".to_string())?;

    let mut decoder = crate::codec_registry::get_codec_registry()
        .make_audio_decoder(&codec_params, &AudioDecoderOptions::default().verify(true))
        .map_err(|error| format!("could not initialize FLAC decoder: {error}"))?;

    loop {
        let packet = match format_reader.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(error) => return Err(format!("FLAC demux failed: {error}")),
        };

        if packet.track_id != track_id {
            continue;
        }

        let decoded = decoder
            .decode(&packet)
            .map_err(|error| format!("FLAC decode failed: {error}"))?;
        if decoded.frames() == 0 {
            continue;
        }

        let chunk = pack_decoded(decoded, &info)?;
        sender
            .send(DecodeMessage::Pcm(chunk))
            .map_err(|_| "playback stopped while FLAC decoding was active".to_string())?;
    }

    let verification = if start_position_ms == 0 {
        decoder.finalize().verify_ok
    } else {
        // Seeking intentionally decodes only a suffix, so a full-stream MD5 check
        // cannot be used to validate this partial decode.
        let _ = decoder.finalize();
        None
    };
    if verification == Some(false) {
        return Err("FLAC STREAMINFO MD5 verification failed".to_string());
    }
    sender
        .send(DecodeMessage::End {
            md5_verified: verification,
        })
        .map_err(|_| "playback stopped before FLAC end-of-stream".to_string())?;
    Ok(())
}

fn pack_s32_interleaved(
    left: &[i32],
    right: &[i32],
    bits_per_sample: u32,
) -> Result<(PcmFormat, Vec<u8>), String> {
    if left.len() != right.len() {
        return Err("decoded FLAC stereo planes have different frame counts".to_string());
    }
    let format = match bits_per_sample {
        16 => PcmFormat::S16,
        24 => PcmFormat::S24,
        32 => PcmFormat::S32,
        _ => {
            return Err(format!(
                "cannot pack unsupported FLAC sample width: {bits_per_sample} bits"
            ));
        }
    };
    let bytes_per_sample = (bits_per_sample / 8) as usize;
    let capacity = left
        .len()
        .checked_mul(2)
        .and_then(|samples| samples.checked_mul(bytes_per_sample))
        .ok_or_else(|| "decoded FLAC packet size overflow".to_string())?;
    let mut bytes = Vec::with_capacity(capacity);

    for (&left_sample, &right_sample) in left.iter().zip(right) {
        for sample in [left_sample, right_sample] {
            let padding_bits = 32 - bits_per_sample;
            if padding_bits > 0 {
                let padding_mask = (1_u32 << padding_bits) - 1;
                if (sample as u32) & padding_mask != 0 {
                    return Err(format!(
                        "FLAC decoder produced non-zero low-order padding bits for {bits_per_sample}-bit source PCM; refusing a potentially lossy pack"
                    ));
                }
            }
            match bits_per_sample {
                16 => {
                    let value = (sample >> 16) as i16;
                    bytes.extend_from_slice(&value.to_le_bytes());
                }
                24 => {
                    let value = sample >> 8;
                    bytes.extend_from_slice(&value.to_le_bytes()[..3]);
                }
                32 => bytes.extend_from_slice(&sample.to_le_bytes()),
                _ => unreachable!("bit depth validated before packing"),
            }
        }
    }

    Ok((format, bytes))
}

fn pack_decoded(decoded: GenericAudioBufferRef<'_>, info: &FlacInfo) -> Result<PcmChunk, String> {
    let frames = decoded.frames();
    let spec = decoded.spec();
    if spec.rate() != info.sample_rate || spec.channels().count() != info.channels {
        return Err(
            "FLAC decoder changed the source rate or channel layout unexpectedly".to_string(),
        );
    }

    let expected_bytes = frames
        .checked_mul(info.channels)
        .and_then(|samples| samples.checked_mul((info.bits_per_sample / 8) as usize))
        .ok_or_else(|| "decoded FLAC packet size overflow".to_string())?;
    let (format, bytes) = match decoded {
        GenericAudioBufferRef::S16(buffer) if info.bits_per_sample == 16 => {
            let mut bytes = vec![0_u8; expected_bytes];
            buffer.copy_bytes_interleaved(&mut bytes[..]);
            (PcmFormat::S16, bytes)
        }
        GenericAudioBufferRef::S24(buffer) if info.bits_per_sample == 24 => {
            let mut bytes = vec![0_u8; expected_bytes];
            buffer.copy_bytes_interleaved(&mut bytes[..]);
            (PcmFormat::S24, bytes)
        }
        GenericAudioBufferRef::S32(buffer) if matches!(info.bits_per_sample, 16 | 24 | 32) => {
            // Symphonia's FLAC decoder stores decoded samples in S32 and left-aligns
            // sub-32-bit source samples. Repack those values without float conversion.
            let left = buffer
                .plane(0)
                .ok_or_else(|| "FLAC decoder omitted the left channel".to_string())?;
            let right = buffer
                .plane(1)
                .ok_or_else(|| "FLAC decoder omitted the right channel".to_string())?;
            pack_s32_interleaved(&left[..frames], &right[..frames], info.bits_per_sample)?
        }
        _ => {
            return Err(format!(
                "FLAC decoder output sample format does not match source bit depth {}; refusing implicit conversion",
                info.bits_per_sample
            ));
        }
    };

    if bytes.len() != expected_bytes {
        return Err(format!(
            "FLAC decoder returned {} bytes for a packet requiring {expected_bytes}",
            bytes.len()
        ));
    }

    Ok(PcmChunk {
        format,
        frames,
        bytes,
    })
}

pub(crate) fn receive_message(
    receiver: &Receiver<DecodeMessage>,
    timeout: Duration,
) -> io::Result<Option<DecodeMessage>> {
    match receiver.recv_timeout(timeout) {
        Ok(message) => Ok(Some(message)),
        Err(RecvTimeoutError::Timeout) => Ok(None),
        Err(RecvTimeoutError::Disconnected) => Err(io::Error::other(
            "FLAC decoder worker exited without an end-of-stream message",
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, time::Duration};

    use super::{
        DecodeMessage, PcmFormat, pack_s32_interleaved, receive_message, spawn_decoder,
        spawn_decoder_from,
    };

    #[test]
    fn s32_packer_preserves_full_width_signed_samples() {
        let (format, bytes) =
            pack_s32_interleaved(&[i32::MIN, i32::MAX], &[0x1234_5678, -1], 32).unwrap();

        assert_eq!(format, PcmFormat::S32);
        assert_eq!(
            bytes,
            [
                0x00, 0x00, 0x00, 0x80, // left frame 1: i32::MIN
                0x78, 0x56, 0x34, 0x12, // right frame 1
                0xff, 0xff, 0xff, 0x7f, // left frame 2: i32::MAX
                0xff, 0xff, 0xff, 0xff, // right frame 2: -1
            ]
        );
    }

    #[test]
    fn s32_packer_reconstructs_packed_s24_without_rounding() {
        let (format, bytes) = pack_s32_interleaved(&[0x1234_5600], &[-0x1234_5600], 24).unwrap();

        assert_eq!(format, PcmFormat::S24);
        assert_eq!(bytes, [0x56, 0x34, 0x12, 0xaa, 0xcb, 0xed]);
    }

    #[test]
    fn s32_packer_rejects_nonzero_decoder_padding_bits() {
        let error = pack_s32_interleaved(&[0x1234_5601], &[0], 24).unwrap_err();
        assert!(error.contains("non-zero low-order padding bits"));
    }

    #[test]
    fn pcm_format_sizes_match_packed_source_samples() {
        assert_eq!(PcmFormat::S16.bits(), 16);
        assert_eq!(PcmFormat::S24.bits(), 24);
        assert_eq!(PcmFormat::S32.bits(), 32);
        assert_eq!(PcmFormat::S16.bytes_per_sample(), 2);
        assert_eq!(PcmFormat::S24.bytes_per_sample(), 3);
        assert_eq!(PcmFormat::S32.bytes_per_sample(), 4);
    }

    #[test]
    fn decodes_stereo_24_bit_192khz_fixture_without_resampling() {
        let path = PathBuf::from("test-assets/stereo-192k-s24.flac");
        let (receiver, worker) = spawn_decoder(path);

        let first = receive_message(&receiver, Duration::from_secs(10))
            .expect("metadata channel should remain connected")
            .expect("decoder should publish metadata");
        let info = match first {
            DecodeMessage::Info(info) => info,
            DecodeMessage::Error(error) => panic!("fixture decode failed: {error}"),
            other => panic!("expected FLAC metadata, received {other:?}"),
        };
        assert_eq!(info.sample_rate, 192_000);
        assert_eq!(info.bits_per_sample, 24);
        assert_eq!(info.channels, 2);

        let mut total_frames = 0_u64;
        let mut differing_stereo_frames = 0_u64;
        let mut left_peak = 0_i32;
        let mut right_peak = 0_i32;

        loop {
            let message = receive_message(&receiver, Duration::from_secs(10))
                .expect("decoder channel should remain connected")
                .expect("decoder should produce packets or end-of-stream");
            match message {
                DecodeMessage::Pcm(chunk) => {
                    assert_eq!(chunk.format, PcmFormat::S24);
                    assert_eq!(chunk.bytes.len(), chunk.frames * 6);
                    total_frames += chunk.frames as u64;
                    for frame in chunk.bytes.chunks_exact(6) {
                        let left = read_s24_le(&frame[0..3]);
                        let right = read_s24_le(&frame[3..6]);
                        left_peak = left_peak.max(left.abs());
                        right_peak = right_peak.max(right.abs());
                        if left != right {
                            differing_stereo_frames += 1;
                        }
                    }
                }
                DecodeMessage::End { md5_verified } => {
                    assert_eq!(
                        md5_verified,
                        Some(true),
                        "fixture STREAMINFO MD5 should verify"
                    );
                    break;
                }
                DecodeMessage::Error(error) => panic!("fixture decode failed: {error}"),
                DecodeMessage::Info(_) => panic!("decoder sent metadata twice"),
            }
        }

        assert_eq!(total_frames, 384_000, "two seconds at 192 kHz");
        assert!(left_peak > 0, "left channel should contain its tone");
        assert!(right_peak > 0, "right channel should contain its tone");
        assert!(
            differing_stereo_frames > total_frames / 2,
            "the two test channels should remain distinct"
        );

        drop(receiver);
        assert!(
            worker
                .join()
                .expect("decoder worker should not panic")
                .is_ok()
        );
    }

    #[test]
    fn decodes_stereo_16_bit_44100_fixture_without_resampling() {
        assert_simple_stereo_fixture("test-assets/stereo-44k-s16.flac", 44_100, 16, 4_410);
    }

    #[test]
    fn decodes_stereo_24_bit_44100_fixture_without_resampling() {
        assert_simple_stereo_fixture("test-assets/stereo-44k-s24.flac", 44_100, 24, 4_410);
    }

    #[test]
    fn decodes_stereo_24_bit_48000_fixture_without_resampling() {
        assert_simple_stereo_fixture("test-assets/stereo-48k-s24.flac", 48_000, 24, 4_800);
    }

    #[test]
    fn decodes_stereo_24_bit_96000_fixture_without_resampling() {
        assert_simple_stereo_fixture("test-assets/stereo-96k-s24.flac", 96_000, 24, 9_600);
    }

    #[test]
    fn decodes_stereo_24_bit_88200_fixture_without_resampling() {
        assert_simple_stereo_fixture("test-assets/stereo-88k2-s24.flac", 88_200, 24, 8_820);
    }

    #[test]
    fn decodes_stereo_24_bit_176400_fixture_without_resampling() {
        assert_simple_stereo_fixture("test-assets/stereo-176k4-s24.flac", 176_400, 24, 17_640);
    }

    #[test]
    fn rejects_32_bit_stereo_flac_before_symphonia_decode() {
        let (receiver, worker) = spawn_decoder(PathBuf::from("test-assets/stereo-48k-s32.flac"));
        let first = receive_message(&receiver, Duration::from_secs(5))
            .expect("decoder channel should remain connected")
            .expect("unsupported bit depth should produce an error");
        match first {
            DecodeMessage::Error(error) => assert!(
                error.contains("32-bit stereo FLAC is temporarily disabled"),
                "unexpected unsupported-bit-depth error: {error}"
            ),
            other => panic!(
                "32-bit stereo FLAC must be rejected before invoking the affected decoder; received {other:?}"
            ),
        }

        drop(receiver);
        assert!(
            worker
                .join()
                .expect("worker should return an error instead of panicking")
                .is_err(),
            "32-bit stereo FLAC must not be passed to the affected Symphonia decoder"
        );
    }

    #[test]
    fn rejects_mono_flac_without_implicit_downmix_or_duplication() {
        let (receiver, worker) = spawn_decoder(PathBuf::from("test-assets/mono-44k-s16.flac"));
        let first = receive_message(&receiver, Duration::from_secs(5))
            .expect("decoder channel should remain connected")
            .expect("unsupported channel layout should produce an error");
        match first {
            DecodeMessage::Error(error) => {
                assert!(
                    error.contains("requires stereo"),
                    "unexpected unsupported-layout error: {error}"
                );
            }
            other => panic!(
                "mono FLAC should be rejected before playback metadata or PCM is sent; received {other:?}"
            ),
        }

        drop(receiver);
        assert!(
            worker
                .join()
                .expect("decoder worker should not panic on unsupported layout")
                .is_err(),
            "mono FLAC must not be silently converted to stereo"
        );
    }

    #[test]
    fn decoder_worker_stops_when_consumer_is_dropped() {
        let (receiver, worker) = spawn_decoder(PathBuf::from("test-assets/stereo-192k-s24.flac"));
        let first = receive_message(&receiver, Duration::from_secs(5))
            .expect("metadata channel should remain connected")
            .expect("decoder should publish metadata");
        assert!(
            matches!(first, DecodeMessage::Info(_)),
            "decoder should publish metadata before PCM"
        );

        // Dropping the bounded receiver must unblock a worker waiting to send
        // another PCM chunk, rather than leaving a thread blocked indefinitely.
        drop(receiver);
        let worker_result = worker
            .join()
            .expect("decoder worker should not panic when playback is cancelled");
        assert!(
            worker_result.is_err(),
            "worker should report that playback stopped when its receiver was dropped"
        );
    }

    #[test]
    fn seeking_flac_decoder_starts_from_requested_media_time() {
        let (receiver, worker) =
            spawn_decoder_from(PathBuf::from("test-assets/stereo-192k-s24.flac"), 1_000);
        let mut decoded_frames = 0_u64;
        loop {
            match receiver
                .recv_timeout(Duration::from_secs(10))
                .expect("seeked decoder should emit a message")
            {
                DecodeMessage::Info(_) => {}
                DecodeMessage::Pcm(chunk) => decoded_frames += chunk.frames as u64,
                DecodeMessage::End { .. } => break,
                DecodeMessage::Error(error) => panic!("seeked FLAC decode failed: {error}"),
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

    #[test]
    fn decodes_short_stereo_24_bit_192khz_fixture() {
        assert_simple_stereo_fixture("test-assets/stereo-192k-s24-short.flac", 192_000, 24, 960);
    }

    #[test]
    fn truncated_flac_returns_a_decoder_error() {
        let original = std::fs::read("test-assets/stereo-44k-s16.flac")
            .expect("the valid fixture should be readable");
        let truncated_path = std::env::temp_dir().join(format!(
            "livethemusic-truncated-{}.flac",
            std::process::id()
        ));
        std::fs::write(&truncated_path, &original[..original.len().min(64)])
            .expect("the truncated fixture should be written");

        let (receiver, worker) = spawn_decoder(truncated_path.clone());
        let saw_error = loop {
            let message = receive_message(&receiver, Duration::from_secs(5))
                .expect("decoder channel should remain connected");
            match message {
                Some(DecodeMessage::Error(_)) => break true,
                Some(DecodeMessage::End { .. }) => {
                    panic!("truncated FLAC must not be reported as successful end-of-stream")
                }
                Some(_) => {}
                None => panic!("truncated FLAC decoding timed out instead of returning an error"),
            }
        };

        drop(receiver);
        let worker_result = worker
            .join()
            .expect("decoder worker should not panic on malformed input");
        std::fs::remove_file(&truncated_path)
            .expect("temporary truncated fixture should be removed");

        assert!(saw_error, "truncated FLAC should surface a decoder error");
        assert!(
            worker_result.is_err(),
            "truncated FLAC must not decode successfully"
        );
    }

    #[test]
    fn rejects_flac_with_mismatched_streaminfo_md5() {
        let mut bytes = std::fs::read("test-assets/stereo-44k-s16.flac")
            .expect("the valid fixture should be readable");
        // FLAC marker (4), metadata header (4), then 18 bytes of STREAMINFO
        // fields before the 16-byte MD5 signature.
        const STREAMINFO_MD5_START: usize = 26;
        assert!(bytes.len() > STREAMINFO_MD5_START);
        bytes[STREAMINFO_MD5_START] ^= 0x01;

        let corrupted_path =
            std::env::temp_dir().join(format!("livethemusic-bad-md5-{}.flac", std::process::id()));
        std::fs::write(&corrupted_path, bytes).expect("the bad-MD5 fixture should be written");

        let (receiver, worker) = spawn_decoder(corrupted_path.clone());
        let saw_error = loop {
            let message = receive_message(&receiver, Duration::from_secs(5))
                .expect("decoder channel should remain connected");
            match message {
                Some(DecodeMessage::Error(error)) => {
                    assert!(
                        error.contains("MD5 verification failed"),
                        "unexpected integrity error: {error}"
                    );
                    break true;
                }
                Some(DecodeMessage::End { .. }) => {
                    panic!("FLAC with a mismatched STREAMINFO MD5 must not complete successfully")
                }
                Some(_) => {}
                None => panic!("bad-MD5 FLAC timed out instead of returning an error"),
            }
        };

        drop(receiver);
        let worker_result = worker
            .join()
            .expect("decoder worker should not panic on an integrity failure");
        std::fs::remove_file(&corrupted_path).expect("temporary bad-MD5 fixture should be removed");

        assert!(
            saw_error,
            "mismatched STREAMINFO MD5 should surface an error"
        );
        assert!(
            worker_result.is_err(),
            "mismatched STREAMINFO MD5 must not decode successfully"
        );
    }

    fn assert_simple_stereo_fixture(
        path: &str,
        expected_rate: u32,
        expected_bits: u32,
        expected_frames: u64,
    ) {
        let (receiver, worker) = spawn_decoder(PathBuf::from(path));
        let first = receive_message(&receiver, Duration::from_secs(10))
            .expect("metadata channel should remain connected")
            .expect("decoder should publish metadata");
        let info = match first {
            DecodeMessage::Info(info) => info,
            DecodeMessage::Error(error) => panic!("fixture decode failed: {error}"),
            other => panic!("expected FLAC metadata, received {other:?}"),
        };
        assert_eq!(info.sample_rate, expected_rate);
        assert_eq!(info.bits_per_sample, expected_bits);
        assert_eq!(info.channels, 2);

        let expected_format = match expected_bits {
            16 => PcmFormat::S16,
            24 => PcmFormat::S24,
            32 => PcmFormat::S32,
            _ => panic!("test fixture bit depth is unsupported"),
        };
        let bytes_per_sample = (expected_bits / 8) as usize;
        let bytes_per_frame = bytes_per_sample * 2;
        let mut total_frames = 0_u64;
        let mut left_peak = 0_i32;
        let mut right_peak = 0_i32;
        let mut matching_channel_frames = 0_u64;

        loop {
            let message = receive_message(&receiver, Duration::from_secs(10))
                .expect("metadata channel should remain connected")
                .expect("decoder should produce packets or end-of-stream");
            match message {
                DecodeMessage::Pcm(chunk) => {
                    assert_eq!(chunk.format, expected_format);
                    assert_eq!(chunk.bytes.len(), chunk.frames * bytes_per_frame);
                    total_frames += chunk.frames as u64;

                    for frame in chunk.bytes.chunks_exact(bytes_per_frame) {
                        let left = read_sample_le(&frame[..bytes_per_sample], expected_bits);
                        let right = read_sample_le(&frame[bytes_per_sample..], expected_bits);
                        left_peak = left_peak.max(left.abs());
                        right_peak = right_peak.max(right.abs());
                        if left == right {
                            matching_channel_frames += 1;
                        }
                    }
                }
                DecodeMessage::End { md5_verified } => {
                    assert_eq!(
                        md5_verified,
                        Some(true),
                        "fixture STREAMINFO MD5 should verify"
                    );
                    break;
                }
                DecodeMessage::Error(error) => panic!("fixture decode failed: {error}"),
                DecodeMessage::Info(_) => panic!("decoder sent metadata twice"),
            }
        }

        assert_eq!(total_frames, expected_frames);
        assert!(left_peak > 0, "left channel should contain audio");
        assert!(right_peak > 0, "right channel should contain audio");
        assert_eq!(
            matching_channel_frames, total_frames,
            "the mono test signal should remain duplicated identically into both channels"
        );

        drop(receiver);
        assert!(
            worker
                .join()
                .expect("decoder worker should not panic")
                .is_ok()
        );
    }

    fn read_sample_le(bytes: &[u8], bits: u32) -> i32 {
        match bits {
            16 => i32::from(i16::from_le_bytes([bytes[0], bytes[1]])),
            24 => read_s24_le(bytes),
            32 => i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            _ => unreachable!("fixture bit depth validated before decode"),
        }
    }

    fn read_s24_le(bytes: &[u8]) -> i32 {
        let value = i32::from(bytes[0]) | (i32::from(bytes[1]) << 8) | (i32::from(bytes[2]) << 16);
        if value & 0x0080_0000 != 0 {
            value | !0x00ff_ffff
        } else {
            value
        }
    }
}
