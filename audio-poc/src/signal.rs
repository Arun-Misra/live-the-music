use std::mem::size_of;

pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: usize = 2;
pub const SEGMENT_SECONDS: u64 = 2;
pub const TOTAL_SECONDS: u64 = 10;
const AMPLITUDE: f32 = 0.10;

pub fn make_pcm(frame_count: usize, first_frame: u64) -> Vec<u8> {
    let mut output = Vec::with_capacity(frame_count * CHANNELS * size_of::<f32>());
    for offset in 0..frame_count {
        let [left, right] = diagnostic_frame(first_frame + offset as u64);
        output.extend_from_slice(&left.to_le_bytes());
        output.extend_from_slice(&right.to_le_bytes());
    }
    output
}

pub fn diagnostic_frame(frame_index: u64) -> [f32; 2] {
    let frames_per_segment = SAMPLE_RATE as u64 * SEGMENT_SECONDS;
    let segment = frame_index / frames_per_segment;
    let left_sine = (std::f64::consts::TAU * 440.0 * frame_index as f64 / SAMPLE_RATE as f64).sin()
        as f32
        * AMPLITUDE;
    let right_sine = (std::f64::consts::TAU * 880.0 * frame_index as f64 / SAMPLE_RATE as f64).sin()
        as f32
        * AMPLITUDE;

    match segment {
        0 => [left_sine, 0.0],
        1 => [0.0, right_sine],
        2 => [left_sine, right_sine],
        3 => [0.0, 0.0],
        4 if frame_index == frames_per_segment * 4 => [0.05, 0.05],
        4 => [0.0, 0.0],
        _ => [0.0, 0.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_only_section_never_writes_right_channel() {
        let frames_per_segment = SAMPLE_RATE as u64 * SEGMENT_SECONDS;
        for frame in [1234, 5678, SAMPLE_RATE as u64 + 1234] {
            let sample = diagnostic_frame(frame);
            assert_ne!(sample[0], 0.0);
            assert_eq!(sample[1], 0.0);
        }
        assert_eq!(diagnostic_frame(frames_per_segment + 1234)[0], 0.0);
    }

    #[test]
    fn right_only_section_never_writes_left_channel() {
        let frame = SAMPLE_RATE as u64 * SEGMENT_SECONDS + 1234;
        let sample = diagnostic_frame(frame);
        assert_eq!(sample[0], 0.0);
        assert_ne!(sample[1], 0.0);
    }

    #[test]
    fn stereo_section_has_independent_nonzero_channels() {
        let frame = SAMPLE_RATE as u64 * SEGMENT_SECONDS * 2 + 1234;
        let sample = diagnostic_frame(frame);
        assert_ne!(sample[0], 0.0);
        assert_ne!(sample[1], 0.0);
    }

    #[test]
    fn silence_section_is_exact_zero() {
        let frame = SAMPLE_RATE as u64 * SEGMENT_SECONDS * 3 + 1234;
        assert_eq!(diagnostic_frame(frame), [0.0, 0.0]);
    }

    #[test]
    fn impulse_is_low_level_and_only_at_section_start() {
        let start = SAMPLE_RATE as u64 * SEGMENT_SECONDS * 4;
        assert_eq!(diagnostic_frame(start), [0.05, 0.05]);
        assert_eq!(diagnostic_frame(start + 1), [0.0, 0.0]);
    }

    #[test]
    fn pcm_is_interleaved_float32_stereo_and_frame_aligned() {
        let pcm = make_pcm(64, 0);
        assert_eq!(pcm.len(), 64 * 2 * size_of::<f32>());
        assert_eq!(pcm.len() % (CHANNELS * size_of::<f32>()), 0);
    }
}
