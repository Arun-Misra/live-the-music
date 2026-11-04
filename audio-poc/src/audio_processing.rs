//! High-quality fixed-ratio sample-rate conversion for decoded PCM streams.
//!
//! Native-rate playback should bypass this module. Instantiate this processor only
//! when WASAPI negotiation selects a different output sample rate.

use std::{collections::VecDeque, io};

use rubato::{audioadapter_buffers::direct::InterleavedSlice, Fft, FixedSync, Resampler};

const RESAMPLER_CHUNK_HINT: usize = 1024;
const MAX_FLUSH_BLOCKS: usize = 4096;

pub(crate) struct FixedRateResampler {
    resampler: Fft<f64>,
    input_rate: u32,
    output_rate: u32,
    channels: usize,
    pending_input: VecDeque<f64>,
    pending_output: VecDeque<f64>,
    input_frames_received: u64,
    output_frames_emitted: u64,
    raw_output_frames: u64,
    initial_delay_remaining: usize,
    finished: bool,
    target_output_frames: Option<u64>,
}

impl FixedRateResampler {
    pub(crate) fn new(
        input_rate: u32,
        output_rate: u32,
        channels: usize,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        if input_rate == 0 || output_rate == 0 || channels == 0 {
            return Err(
                io::Error::other("resampler requires non-zero rates and channel count").into(),
            );
        }
        if input_rate == output_rate {
            return Err(io::Error::other("equal sample rates must bypass resampling").into());
        }
        if channels > 8 {
            return Err(io::Error::other(format!(
                "unsupported resampler channel count: {channels}"
            ))
            .into());
        }

        let resampler = Fft::<f64>::new(
            input_rate as usize,
            output_rate as usize,
            RESAMPLER_CHUNK_HINT,
            channels,
            FixedSync::Both,
        )?;
        let initial_delay_remaining = resampler.output_delay();

        Ok(Self {
            resampler,
            input_rate,
            output_rate,
            channels,
            pending_input: VecDeque::new(),
            pending_output: VecDeque::new(),
            input_frames_received: 0,
            output_frames_emitted: 0,
            raw_output_frames: 0,
            initial_delay_remaining,
            finished: false,
            target_output_frames: None,
        })
    }

    pub(crate) fn push_interleaved(
        &mut self,
        samples: &[f64],
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.finished {
            return Err(io::Error::other("cannot append samples after resampler finish").into());
        }
        if samples.len() % self.channels != 0 {
            return Err(io::Error::other("resampler input is not frame-aligned").into());
        }
        self.input_frames_received = self
            .input_frames_received
            .checked_add((samples.len() / self.channels) as u64)
            .ok_or_else(|| io::Error::other("resampler input frame counter overflow"))?;
        self.pending_input.extend(samples.iter().copied());

        while self.pending_input.len() / self.channels >= self.resampler.input_frames_next() {
            self.process_next_block(false)?;
        }
        Ok(())
    }

    /// Return up to max_frames output frames, interleaved. Before EOF, output is
    /// capped to the exact duration represented by input already received.
    pub(crate) fn pop_interleaved(&mut self, max_frames: usize) -> Vec<f64> {
        let allowed_total = if let Some(target) = self.target_output_frames {
            target
        } else {
            (u128::from(self.input_frames_received) * u128::from(self.output_rate)
                / u128::from(self.input_rate)) as u64
        };
        let remaining_allowed = allowed_total.saturating_sub(self.output_frames_emitted) as usize;
        let available = self.pending_output.len() / self.channels;
        let frames = max_frames.min(remaining_allowed).min(available);
        let samples = frames * self.channels;
        let result = self.pending_output.drain(..samples).collect();
        self.output_frames_emitted += frames as u64;
        result
    }

    /// Flush the filter with zero padding, remove its startup delay, and cap the
    /// stream to the mathematically expected output frame count.
    pub(crate) fn finish(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.finished {
            return Ok(());
        }

        let target = ((u128::from(self.input_frames_received) * u128::from(self.output_rate)
            + u128::from(self.input_rate) / 2)
            / u128::from(self.input_rate)) as u64;
        self.target_output_frames = Some(target);

        if !self.pending_input.is_empty() {
            self.process_next_block(true)?;
        }

        let required_raw_frames = target + self.resampler.output_delay() as u64;
        let mut flush_blocks = 0usize;
        while self.raw_output_frames < required_raw_frames {
            if flush_blocks >= MAX_FLUSH_BLOCKS {
                return Err(io::Error::other("resampler failed to flush its output delay").into());
            }
            self.process_next_block(true)?;
            flush_blocks += 1;
        }

        let remaining_target = target.saturating_sub(self.output_frames_emitted) as usize;
        self.pending_output
            .truncate(remaining_target * self.channels);
        self.finished = true;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn is_finished_and_drained(&self) -> bool {
        self.finished && self.pending_output.is_empty()
    }

    #[cfg(test)]
    pub(crate) fn input_frames_received(&self) -> u64 {
        self.input_frames_received
    }

    pub(crate) fn output_frames_emitted(&self) -> u64 {
        self.output_frames_emitted
    }

    fn process_next_block(
        &mut self,
        pad_missing_input: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let input_frames = self.resampler.input_frames_next();
        let output_frames = self.resampler.output_frames_next();
        let required_samples = input_frames * self.channels;

        if self.pending_input.len() < required_samples && !pad_missing_input {
            return Err(
                io::Error::other("resampler block requested before enough input arrived").into(),
            );
        }

        let mut input = Vec::with_capacity(required_samples);
        let available_samples = self.pending_input.len().min(required_samples);
        input.extend(self.pending_input.drain(..available_samples));
        input.resize(required_samples, 0.0);

        let mut output = vec![0.0_f64; output_frames * self.channels];
        let input_adapter = InterleavedSlice::new(&input, self.channels, input_frames)?;
        let mut output_adapter =
            InterleavedSlice::new_mut(&mut output, self.channels, output_frames)?;
        let (consumed, produced) =
            self.resampler
                .process_into_buffer(&input_adapter, &mut output_adapter, None)?;

        if consumed != input_frames || produced > output_frames {
            return Err(io::Error::other(format!(
                "resampler returned unexpected block sizes: consumed={consumed}/{input_frames}, produced={produced}/{output_frames}"
            )).into());
        }

        self.raw_output_frames += produced as u64;
        let discard = self.initial_delay_remaining.min(produced);
        self.initial_delay_remaining -= discard;
        self.pending_output.extend(
            output
                .into_iter()
                .skip(discard * self.channels)
                .take((produced - discard) * self.channels),
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::FixedRateResampler;

    fn make_stereo_sine(rate: u32, frames: usize, frequency: f64) -> Vec<f64> {
        (0..frames)
            .flat_map(|frame| {
                let sample =
                    (std::f64::consts::TAU * frequency * frame as f64 / rate as f64).sin() * 0.5;
                [sample, -sample]
            })
            .collect()
    }

    #[test]
    fn resamples_44100_to_48000_without_changing_pitch_or_channel_polarity() {
        let input_rate = 44_100;
        let output_rate = 48_000;
        let input_frames = input_rate as usize;
        let input = make_stereo_sine(input_rate, input_frames, 1_000.0);
        let mut processor = FixedRateResampler::new(input_rate, output_rate, 2).unwrap();

        for chunk in input.chunks(173 * 2) {
            processor.push_interleaved(chunk).unwrap();
        }
        processor.finish().unwrap();

        let output = processor.pop_interleaved(usize::MAX);
        assert_eq!(output.len(), output_rate as usize * 2);
        for frame in output.chunks_exact(2) {
            assert!((frame[0] + frame[1]).abs() < 1e-10);
        }

        let rms = (output
            .iter()
            .step_by(2)
            .map(|sample| sample * sample)
            .sum::<f64>()
            / output_rate as f64)
            .sqrt();
        assert!(
            (rms - 0.5 / 2.0_f64.sqrt()).abs() < 0.02,
            "unexpected RMS: {rms}"
        );
        assert_eq!(processor.input_frames_received(), input_frames as u64);
        assert_eq!(processor.output_frames_emitted(), output_rate as u64);
        assert!(processor.is_finished_and_drained());
    }

    #[test]
    fn downsampling_192000_to_48000_produces_exact_duration() {
        let input_rate = 192_000;
        let output_rate = 48_000;
        let input_frames = 192_000;
        let input = make_stereo_sine(input_rate, input_frames, 1_000.0);
        let mut processor = FixedRateResampler::new(input_rate, output_rate, 2).unwrap();

        for chunk in input.chunks(997 * 2) {
            processor.push_interleaved(chunk).unwrap();
        }
        processor.finish().unwrap();

        let output = processor.pop_interleaved(usize::MAX);
        assert_eq!(output.len(), output_rate as usize * 2);
        assert!(output.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn downsampling_suppresses_tones_above_the_output_nyquist_limit() {
        let input_rate = 96_000;
        let output_rate = 48_000;
        let input_frames = input_rate as usize;
        let input = make_stereo_sine(input_rate, input_frames, 30_000.0);
        let mut processor = FixedRateResampler::new(input_rate, output_rate, 2).unwrap();

        for chunk in input.chunks(911 * 2) {
            processor.push_interleaved(chunk).unwrap();
        }
        processor.finish().unwrap();

        let output = processor.pop_interleaved(usize::MAX);
        assert_eq!(output.len(), output_rate as usize * 2);
        let interior = &output[2_000 * 2..(output_rate as usize - 2_000) * 2];
        let rms = (interior
            .iter()
            .step_by(2)
            .map(|sample| sample * sample)
            .sum::<f64>()
            / (output_rate as usize - 4_000) as f64)
            .sqrt();
        assert!(
            rms < 0.01,
            "out-of-band tone aliased into output: RMS={rms}"
        );
    }

    #[test]
    fn rejects_misaligned_input_and_post_finish_writes() {
        let mut processor = FixedRateResampler::new(44_100, 48_000, 2).unwrap();
        assert!(processor.push_interleaved(&[0.0]).is_err());
        processor.finish().unwrap();
        assert!(processor.push_interleaved(&[0.0, 0.0]).is_err());
    }

    #[test]
    fn equal_rates_must_bypass_the_resampler() {
        assert!(FixedRateResampler::new(48_000, 48_000, 2).is_err());
    }
}
