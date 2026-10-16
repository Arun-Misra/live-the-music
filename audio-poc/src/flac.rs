use std::{
    error::Error,
    fs::File,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    thread,
    time::Duration,
};

use symphonia::{
    core::{
        audio::{AudioBufferRef, RawSampleBuffer, sample::i24},
        codecs::{CODEC_TYPE_FLAC, DecoderOptions},
        errors::Error as SymphoniaError,
        formats::FormatOptions,
        io::MediaSourceStream,
        meta::MetadataOptions,
        probe::Hint,
    },
    default::{get_codecs, get_probe},
};

const MAX_FLAC_FILE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const DECODE_QUEUE_CHUNKS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PcmFormat {
    S16,
    S24,
    S32,
}

impl PcmFormat {
    pub(crate) fn bits(self) -> u16 {
        match self {
            Self::S16 => 16,
            Self::S24 => 24,
            Self::S32 => 32,
        }
    }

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

#[derive(Debug)]
pub(crate) struct PcmChunk {
    pub format: PcmFormat,
    pub frames: usize,
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub(crate) enum DecodeMessage {
    Info(FlacInfo),
    Pcm(PcmChunk),
    End,
    Error(String),
}

pub(crate) fn spawn_decoder(
    path: PathBuf,
) -> (
    Receiver<DecodeMessage>,
    thread::JoinHandle<Result<(), String>>,
) {
    let (sender, receiver) = mpsc::sync_channel(DECODE_QUEUE_CHUNKS);
    let worker = thread::spawn(move || decode_file(&path, sender));
    (receiver, worker)
}

fn decode_file(path: &Path, sender: SyncSender<DecodeMessage>) -> Result<(), String> {
    let result = decode_file_inner(path, &sender);
    if let Err(error) = &result {
        let _ = sender.send(DecodeMessage::Error(error.clone()));
    }
    result
}

fn decode_file_inner(path: &Path, sender: &SyncSender<DecodeMessage>) -> Result<(), String> {
    let file = File::open(path).map_err(|error| format!("could not open FLAC file: {error}"))?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("flac");
    let format_options = FormatOptions {
        enable_gapless: true,
        ..Default::default()
    };

    let probed = get_probe()
        .format(&hint, source, &format_options, &MetadataOptions::default())
        .map_err(|error| format!("could not parse FLAC container: {error}"))?;
    let mut format_reader = probed.format;

    let (track_id, codec_params) = {
        let track = format_reader
            .default_track()
            .ok_or_else(|| "FLAC file has no default audio track".to_string())?;
        if track.codec_params.codec != CODEC_TYPE_FLAC {
            return Err("input is not a FLAC audio stream".to_string());
        }
        (track.id, track.codec_params.clone())
    };

    let sample_rate = codec_params
        .sample_rate
        .ok_or_else(|| "FLAC stream does not declare a sample rate".to_string())?;
    let bits_per_sample = codec_params
        .bits_per_sample
        .ok_or_else(|| "FLAC stream does not declare its bit depth".to_string())?;
    let channels = codec_params
        .channels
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
    if !matches!(bits_per_sample, 16 | 24 | 32) {
        return Err(format!(
            "the bit-preserving playback path currently supports 16-, 24-, and 32-bit FLAC; this file is {bits_per_sample}-bit. No bit-depth conversion was applied."
        ));
    }

    let info = FlacInfo {
        sample_rate,
        bits_per_sample,
        channels,
        total_frames: codec_params.n_frames,
    };
    sender
        .send(DecodeMessage::Info(info.clone()))
        .map_err(|_| "playback stopped before FLAC decoding began".to_string())?;

    let mut decoder = get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .map_err(|error| format!("could not initialize FLAC decoder: {error}"))?;

    loop {
        let packet = match format_reader.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(error) => return Err(format!("FLAC demux failed: {error}")),
        };

        if packet.track_id() != track_id {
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

    sender
        .send(DecodeMessage::End)
        .map_err(|_| "playback stopped before FLAC end-of-stream".to_string())?;
    Ok(())
}

fn pack_decoded(decoded: AudioBufferRef<'_>, info: &FlacInfo) -> Result<PcmChunk, String> {
    let frames = decoded.frames();
    let spec = *decoded.spec();
    if spec.rate != info.sample_rate || spec.channels.count() != info.channels {
        return Err(
            "FLAC decoder changed the source rate or channel layout unexpectedly".to_string(),
        );
    }

    let (format, bytes) = match decoded {
        AudioBufferRef::S16(buffer) if info.bits_per_sample == 16 => {
            let mut raw = RawSampleBuffer::<i16>::new(buffer.capacity() as u64, *buffer.spec());
            raw.copy_interleaved_ref(AudioBufferRef::S16(buffer));
            (PcmFormat::S16, raw.as_bytes().to_vec())
        }
        AudioBufferRef::S24(buffer) if info.bits_per_sample == 24 => {
            let mut raw = RawSampleBuffer::<i24>::new(buffer.capacity() as u64, *buffer.spec());
            raw.copy_interleaved_ref(AudioBufferRef::S24(buffer));
            (PcmFormat::S24, raw.as_bytes().to_vec())
        }
        AudioBufferRef::S32(buffer) if info.bits_per_sample == 32 => {
            let mut raw = RawSampleBuffer::<i32>::new(buffer.capacity() as u64, *buffer.spec());
            raw.copy_interleaved_ref(AudioBufferRef::S32(buffer));
            (PcmFormat::S32, raw.as_bytes().to_vec())
        }
        _ => {
            return Err(format!(
                "FLAC decoder output sample format does not match the source's {}-bit integer PCM; refusing implicit conversion",
                info.bits_per_sample
            ));
        }
    };

    let expected_bytes = frames
        .checked_mul(info.channels)
        .and_then(|samples| samples.checked_mul(format.bytes_per_sample()))
        .ok_or_else(|| "decoded FLAC packet size overflow".to_string())?;
    if bytes.len() < expected_bytes {
        return Err(format!(
            "FLAC decoder returned {} bytes for a packet requiring {expected_bytes}",
            bytes.len()
        ));
    }

    Ok(PcmChunk {
        format,
        frames,
        bytes: bytes[..expected_bytes].to_vec(),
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

    use super::{DecodeMessage, PcmFormat, receive_message, spawn_decoder};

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
                DecodeMessage::End => break,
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

    fn read_s24_le(bytes: &[u8]) -> i32 {
        let value = i32::from(bytes[0]) | (i32::from(bytes[1]) << 8) | (i32::from(bytes[2]) << 16);
        if value & 0x0080_0000 != 0 {
            value | !0x00ff_ffff
        } else {
            value
        }
    }
}
