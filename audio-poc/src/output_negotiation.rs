//! Exact-format WASAPI output negotiation for decoded media.

use std::{error::Error, io};

use wasapi::{AudioClient, AudioRenderClient, Device, WaveFormat};

use crate::flac_playback::{open_exclusive_media_stream, MediaPcmOutputFormat};

pub(crate) struct NegotiatedMediaOutput {
    pub(crate) audio_client: AudioClient,
    pub(crate) render_client: AudioRenderClient,
    pub(crate) event: wasapi::Handle,
    pub(crate) format: WaveFormat,
    pub(crate) output_format: MediaPcmOutputFormat,
    pub(crate) sample_rate: u32,
}

/// Prefer the source rate, then the closest conventional rates. Each candidate is
/// accepted only after an exact WASAPI exclusive-format probe and successful init.
pub(crate) fn open_best_exclusive_media_stream(
    device: &Device,
    source_rate: u32,
    channels: usize,
    force_s24_integer_output: bool,
) -> Result<NegotiatedMediaOutput, Box<dyn Error>> {
    let mut candidates = vec![
        source_rate,
        192_000,
        176_400,
        96_000,
        88_200,
        48_000,
        44_100,
        32_000,
        24_000,
        22_050,
        16_000,
        11_025,
        8_000,
    ];
    candidates.sort_by_key(|rate| {
        if *rate == source_rate {
            (0_u8, 0_u32)
        } else if *rate > source_rate {
            (1_u8, *rate - source_rate)
        } else {
            (2_u8, source_rate - *rate)
        }
    });
    candidates.dedup();

    let mut failures = Vec::new();
    for candidate_rate in candidates {
        match open_exclusive_media_stream(
            device,
            candidate_rate,
            channels,
            force_s24_integer_output,
        ) {
            Ok((audio_client, render_client, event, format, output_format)) => {
                let negotiated_rate = format.get_samplespersec();
                if negotiated_rate != candidate_rate {
                    return Err(io::Error::other(format!(
                        "WASAPI initialized {negotiated_rate} Hz after an exact {candidate_rate} Hz request"
                    )).into());
                }
                return Ok(NegotiatedMediaOutput {
                    audio_client,
                    render_client,
                    event,
                    format,
                    output_format,
                    sample_rate: negotiated_rate,
                });
            }
            Err(error) => {
                let message = error.to_string();
                if message.contains("0x8889000E")
                    || message.contains("exclusive mode is not allowed")
                {
                    failures.push(format!("{candidate_rate} Hz: {message}"));
                    break;
                }
                failures.push(format!("{candidate_rate} Hz: {message}"));
            }
        }
    }

    Err(io::Error::other(format!(
        "no exact exclusive output format was accepted for {source_rate} Hz source audio; attempted rates: {}",
        failures.join(" | ")
    )).into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn rate_candidates_are_source_first_and_closest_afterward() {
        let source_rate = 44_100;
        let mut candidates: Vec<u32> = vec![
            source_rate,
            192_000,
            176_400,
            96_000,
            88_200,
            48_000,
            44_100,
            32_000,
            24_000,
            22_050,
            16_000,
            11_025,
            8_000,
        ];
        candidates.sort_by_key(|rate| {
            if *rate == source_rate {
                (0_u8, 0_u32)
            } else if *rate > source_rate {
                (1_u8, *rate - source_rate)
            } else {
                (2_u8, source_rate - *rate)
            }
        });
        candidates.dedup();
        assert_eq!(candidates[0], 44_100);
        assert_eq!(candidates[1], 48_000);
        assert_eq!(candidates[2], 88_200);
    }

    #[test]
    fn fallback_prefers_preserving_source_bandwidth_before_downsampling() {
        let source_rate = 12_000;
        let mut candidates: Vec<u32> = vec![
            source_rate,
            192_000,
            176_400,
            96_000,
            88_200,
            48_000,
            44_100,
            32_000,
            24_000,
            22_050,
            16_000,
            11_025,
            8_000,
        ];
        candidates.sort_by_key(|rate| {
            if *rate == source_rate {
                (0_u8, 0_u32)
            } else if *rate > source_rate {
                (1_u8, *rate - source_rate)
            } else {
                (2_u8, source_rate - *rate)
            }
        });
        candidates.dedup();
        assert_eq!(candidates[0], 12_000);
        assert_eq!(candidates[1], 16_000);
        assert_eq!(candidates[2], 22_050);
        assert!(
            candidates.iter().position(|rate| *rate == 11_025).unwrap()
                > candidates.iter().position(|rate| *rate == 22_050).unwrap()
        );
    }
}
