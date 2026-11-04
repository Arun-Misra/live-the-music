//! Decoder-to-device sample-rate conversion worker.
//!
//! Runs DSP away from the WASAPI event loop. It preserves the decoded sample
//! representation while using f64 for the resampling calculation.

use std::{
    collections::VecDeque,
    sync::mpsc::{sync_channel, Receiver, SyncSender},
    thread::{self, JoinHandle},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    audio_processing::FixedRateResampler,
    media_decoder::{DecodeMessage, DecodedPcmChunk, DecodedPcmFormat},
};

const OUTPUT_CHUNK_FRAMES: usize = 4096;
const OUTPUT_CHANNEL_CAPACITY: usize = 8;

pub(crate) fn spawn_media_resampling_worker(
    source: Receiver<DecodeMessage>,
    initial_chunks: VecDeque<DecodedPcmChunk>,
    input_rate: u32,
    output_rate: u32,
    channels: usize,
    format: DecodedPcmFormat,
    initial_end: Option<(u64, u64)>,
) -> (Receiver<DecodeMessage>, JoinHandle<Result<(), String>>) {
    let (sender, receiver) = sync_channel(OUTPUT_CHANNEL_CAPACITY);
    let worker = thread::spawn(move || {
        let mut processor = FixedRateResampler::new(input_rate, output_rate, channels)
            .map_err(|error| error.to_string())?;
        let mut initial_chunks = initial_chunks;
        let mut initial_end = initial_end;
        let mut dither = DitherRng::new();
        let mut output_packets = 0_u64;

        loop {
            let message = match initial_chunks.pop_front() {
                Some(chunk) => DecodeMessage::Pcm(chunk),
                None => match initial_end.take() {
                    Some((packets_decoded, frames_decoded)) => DecodeMessage::End {
                        packets_decoded,
                        frames_decoded,
                    },
                    None => source.recv().map_err(|_| {
                        "source decoder channel closed before an end-of-stream message".to_string()
                    })?,
                },
            };

            match message {
                DecodeMessage::Info(_) => {
                    return Err("decoder sent metadata more than once".to_string());
                }
                DecodeMessage::Pcm(chunk) => {
                    if chunk.sample_rate != input_rate
                        || chunk.channels != channels
                        || chunk.format != format
                    {
                        return Err(format!(
                            "decoded PCM format changed during resampling: expected {input_rate} Hz / {channels} channels / {format:?}, received {} Hz / {} channels / {:?}",
                            chunk.sample_rate, chunk.channels, chunk.format
                        ));
                    }
                    let samples = decode_to_f64(&chunk)?;
                    processor
                        .push_interleaved(&samples)
                        .map_err(|error| error.to_string())?;
                    send_available(
                        &sender,
                        &mut processor,
                        output_rate,
                        channels,
                        format,
                        &mut dither,
                        &mut output_packets,
                    )?;
                }
                DecodeMessage::End { .. } => {
                    processor.finish().map_err(|error| error.to_string())?;
                    send_available(
                        &sender,
                        &mut processor,
                        output_rate,
                        channels,
                        format,
                        &mut dither,
                        &mut output_packets,
                    )?;
                    let output_frames = processor.output_frames_emitted();
                    sender
                        .send(DecodeMessage::End {
                            packets_decoded: output_packets,
                            frames_decoded: output_frames,
                        })
                        .map_err(|_| {
                            "playback consumer dropped during resampler flush".to_string()
                        })?;
                    return Ok(());
                }
                DecodeMessage::Error(error) => {
                    let _ = sender.send(DecodeMessage::Error(error.clone()));
                    return Err(error);
                }
            }
        }
    });

    (receiver, worker)
}

fn send_available(
    sender: &SyncSender<DecodeMessage>,
    processor: &mut FixedRateResampler,
    output_rate: u32,
    channels: usize,
    format: DecodedPcmFormat,
    dither: &mut DitherRng,
    output_packets: &mut u64,
) -> Result<(), String> {
    loop {
        let samples = processor.pop_interleaved(OUTPUT_CHUNK_FRAMES);
        if samples.is_empty() {
            break;
        }
        let frames = samples.len() / channels;
        let bytes = encode_from_f64(&samples, format, dither)?;
        sender
            .send(DecodeMessage::Pcm(DecodedPcmChunk {
                sample_rate: output_rate,
                channels,
                frames,
                format,
                bytes,
            }))
            .map_err(|_| "playback consumer dropped during resampler output".to_string())?;
        *output_packets += 1;
    }
    Ok(())
}

fn decode_to_f64(chunk: &DecodedPcmChunk) -> Result<Vec<f64>, String> {
    let expected = chunk
        .frames
        .checked_mul(chunk.channels)
        .and_then(|samples| samples.checked_mul(4))
        .ok_or_else(|| "decoded PCM byte count overflow".to_string())?;
    if chunk.bytes.len() != expected {
        return Err(format!(
            "decoded PCM chunk has {} bytes; expected {expected}",
            chunk.bytes.len()
        ));
    }

    let mut output = Vec::with_capacity(chunk.frames * chunk.channels);
    for sample in chunk.bytes.chunks_exact(4) {
        let value = match chunk.format {
            DecodedPcmFormat::F32 => {
                let decoded = f32::from_le_bytes(sample.try_into().unwrap());
                if decoded.is_finite() {
                    f64::from(decoded)
                } else {
                    0.0
                }
            }
            DecodedPcmFormat::S32 => {
                f64::from(i32::from_le_bytes(sample.try_into().unwrap())) / 2_147_483_648.0
            }
            other => {
                return Err(format!(
                    "resampling does not support decoded format {other:?}"
                ))
            }
        };
        output.push(value);
    }
    Ok(output)
}

fn encode_from_f64(
    samples: &[f64],
    format: DecodedPcmFormat,
    dither: &mut DitherRng,
) -> Result<Vec<u8>, String> {
    let bytes_per_sample = match format {
        DecodedPcmFormat::F32 | DecodedPcmFormat::S32 => 4,
        other => return Err(format!("resampling cannot encode decoded format {other:?}")),
    };
    let mut output = Vec::with_capacity(samples.len() * bytes_per_sample);
    for sample in samples {
        let finite = if sample.is_finite() { *sample } else { 0.0 };
        match format {
            DecodedPcmFormat::F32 => {
                let quantized = finite.clamp(-1.0, 1.0) as f32;
                output.extend_from_slice(&quantized.to_le_bytes());
            }
            DecodedPcmFormat::S32 => {
                let quantized = if finite <= -1.0 {
                    i32::MIN
                } else if finite >= 1.0 {
                    i32::MAX
                } else {
                    let scaled = finite * 2_147_483_648.0 + dither.tpdf();
                    scaled.round().clamp(i32::MIN as f64, i32::MAX as f64) as i32
                };
                output.extend_from_slice(&quantized.to_le_bytes());
            }
            _ => unreachable!("format validated before sample conversion"),
        }
    }
    Ok(output)
}

pub(crate) struct DitherRng(u64);

impl DitherRng {
    pub(crate) fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9_7f4a_7c15);
        Self(seed.max(1))
    }

    fn next_unit(&mut self) -> f64 {
        let mut value = self.0;
        value ^= value >> 12;
        value ^= value << 25;
        value ^= value >> 27;
        self.0 = value;
        let random = value.wrapping_mul(0x2545_f491_4f6c_dd1d);
        (random >> 11) as f64 / ((1_u64 << 53) as f64)
    }

    /// Triangular-PDF noise with a peak amplitude of one destination LSB.
    pub(crate) fn tpdf(&mut self) -> f64 {
        self.next_unit() - self.next_unit()
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_to_f64, encode_from_f64, DitherRng};
    use crate::media_decoder::{DecodedPcmChunk, DecodedPcmFormat};

    #[test]
    fn converts_signed_integer_pcm_to_double_without_losing_sign_or_scale() {
        let chunk = DecodedPcmChunk {
            sample_rate: 48_000,
            channels: 2,
            frames: 2,
            format: DecodedPcmFormat::S32,
            bytes: [i32::MIN, 0, i32::MAX, -1]
                .into_iter()
                .flat_map(i32::to_le_bytes)
                .collect(),
        };
        let decoded = decode_to_f64(&chunk).unwrap();
        assert_eq!(decoded[0], -1.0);
        assert_eq!(decoded[1], 0.0);
        assert!(decoded[2] < 1.0 && decoded[2] > 0.999_999_99);
        assert!(decoded[3] < 0.0 && decoded[3] > -1e-8);
    }

    #[test]
    fn float_output_keeps_interleaved_channel_order() {
        let mut rng = DitherRng::new();
        let input = [0.25_f64, -0.5, 0.75, -1.0];
        let bytes = encode_from_f64(&input, DecodedPcmFormat::F32, &mut rng).unwrap();
        let decoded: Vec<f32> = bytes
            .chunks_exact(4)
            .map(|sample| f32::from_le_bytes(sample.try_into().unwrap()))
            .collect();
        assert_eq!(decoded, [0.25, -0.5, 0.75, -1.0]);
    }

    #[test]
    fn worker_transforms_decoder_messages_and_reports_exact_resampled_frame_count() {
        use crate::media_decoder::DecodeMessage;
        use std::{collections::VecDeque, sync::mpsc};

        let input_rate = 44_100;
        let output_rate = 48_000;
        let input_frames = input_rate as usize;
        let samples: Vec<f32> = (0..input_frames)
            .flat_map(|frame| {
                let sample = (std::f64::consts::TAU * 440.0 * frame as f64 / input_rate as f64)
                    .sin() as f32
                    * 0.4;
                [sample, -sample]
            })
            .collect();
        let bytes = samples
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        let mut chunks = VecDeque::new();
        chunks.push_back(DecodedPcmChunk {
            sample_rate: input_rate,
            channels: 2,
            frames: input_frames,
            format: DecodedPcmFormat::F32,
            bytes,
        });
        let (_source_sender, source_receiver) = mpsc::channel();
        let (receiver, worker) = super::spawn_media_resampling_worker(
            source_receiver,
            chunks,
            input_rate,
            output_rate,
            2,
            DecodedPcmFormat::F32,
            Some((1, input_frames as u64)),
        );

        let mut output_frames = 0_u64;
        loop {
            match receiver
                .recv()
                .expect("resampling worker should stay connected")
            {
                DecodeMessage::Pcm(chunk) => {
                    assert_eq!(chunk.sample_rate, output_rate);
                    assert_eq!(chunk.channels, 2);
                    assert_eq!(chunk.format, DecodedPcmFormat::F32);
                    assert_eq!(chunk.bytes.len(), chunk.frames * 2 * 4);
                    output_frames += chunk.frames as u64;
                }
                DecodeMessage::End { frames_decoded, .. } => {
                    assert_eq!(frames_decoded, output_rate as u64);
                    assert_eq!(output_frames, frames_decoded);
                    break;
                }
                DecodeMessage::Error(error) => panic!("resampler worker failed: {error}"),
                DecodeMessage::Info(_) => panic!("resampler must not repeat decoder metadata"),
            }
        }
        worker
            .join()
            .expect("resampler worker should not panic")
            .unwrap();
    }

    #[test]
    fn integer_output_applies_tpdf_dither_and_clamps() {
        let mut rng = DitherRng(0x1234_5678_9abc_def0);
        let bytes = encode_from_f64(
            &[0.0, 0.5, -0.5, 1.0, -1.0, f64::NAN],
            DecodedPcmFormat::S32,
            &mut rng,
        )
        .unwrap();
        let samples: Vec<i32> = bytes
            .chunks_exact(4)
            .map(|sample| i32::from_le_bytes(sample.try_into().unwrap()))
            .collect();
        assert_eq!(samples[3], i32::MAX);
        assert_eq!(samples[4], i32::MIN);
        assert_eq!(samples[5].abs(), 0);
    }
}
