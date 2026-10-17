use std::sync::atomic::{AtomicU32, Ordering};

static PLAYBACK_VOLUME_BITS: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

#[derive(Debug, Clone, Copy)]
pub(crate) enum OutputPcmFormat {
    SignedInteger(u32),
    Float32,
}

/// Set per-app software gain without changing the Windows endpoint/system volume.
#[allow(dead_code)] // The standalone CLI and the desktop library compile this module separately.
pub fn set_playback_volume_percent(percent: u8) {
    PLAYBACK_VOLUME_BITS.store(
        (f32::from(percent.min(100)) / 100.0).to_bits(),
        Ordering::Release,
    );
}

pub(crate) fn apply_playback_volume(bytes: &mut [u8], format: OutputPcmFormat) {
    let gain = f32::from_bits(PLAYBACK_VOLUME_BITS.load(Ordering::Acquire));
    apply_volume_with_gain(bytes, format, gain);
}

fn apply_volume_with_gain(bytes: &mut [u8], format: OutputPcmFormat, gain: f32) {
    if gain >= 1.0 {
        return;
    }
    if gain <= 0.0 {
        bytes.fill(0);
        return;
    }
    match format {
        OutputPcmFormat::Float32 => {
            for sample in bytes.chunks_exact_mut(4) {
                let decoded = f32::from_le_bytes(sample.try_into().expect("four-byte sample"));
                let value = if decoded.is_finite() {
                    decoded * gain
                } else {
                    0.0
                };
                sample.copy_from_slice(&value.to_le_bytes());
            }
        }
        OutputPcmFormat::SignedInteger(16) => {
            for sample in bytes.chunks_exact_mut(2) {
                let value = i16::from_le_bytes(sample.try_into().expect("two-byte sample"));
                let scaled = (f64::from(value) * f64::from(gain))
                    .round()
                    .clamp(i16::MIN as f64, i16::MAX as f64) as i16;
                sample.copy_from_slice(&scaled.to_le_bytes());
            }
        }
        OutputPcmFormat::SignedInteger(24) => {
            for sample in bytes.chunks_exact_mut(3) {
                let raw = i32::from(sample[0])
                    | (i32::from(sample[1]) << 8)
                    | (i32::from(sample[2]) << 16);
                let signed = if raw & 0x0080_0000 != 0 {
                    raw | !0x00ff_ffff
                } else {
                    raw
                };
                let scaled = (f64::from(signed) * f64::from(gain))
                    .round()
                    .clamp(-8_388_608.0, 8_388_607.0) as i32;
                sample.copy_from_slice(&scaled.to_le_bytes()[..3]);
            }
        }
        OutputPcmFormat::SignedInteger(32) => {
            for sample in bytes.chunks_exact_mut(4) {
                let value = i32::from_le_bytes(sample.try_into().expect("four-byte sample"));
                let scaled = (f64::from(value) * f64::from(gain))
                    .round()
                    .clamp(i32::MIN as f64, i32::MAX as f64) as i32;
                sample.copy_from_slice(&scaled.to_le_bytes());
            }
        }
        OutputPcmFormat::SignedInteger(bits) => {
            debug_assert!(false, "unsupported integer width: {bits}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{OutputPcmFormat, apply_volume_with_gain};

    #[test]
    fn software_gain_scales_signed_24_bit_samples_without_changing_frame_layout() {
        let mut bytes = [0x00, 0x00, 0x40, 0x00, 0x00, 0xc0];
        apply_volume_with_gain(&mut bytes, OutputPcmFormat::SignedInteger(24), 0.5);
        assert_eq!(bytes, [0x00, 0x00, 0x20, 0x00, 0x00, 0xe0]);
    }

    #[test]
    fn full_volume_preserves_the_pcm_bytes_exactly() {
        let mut bytes = [0x01, 0x02, 0x03, 0x04];
        apply_volume_with_gain(&mut bytes, OutputPcmFormat::SignedInteger(16), 1.0);
        assert_eq!(bytes, [0x01, 0x02, 0x03, 0x04]);
    }

    #[test]
    fn mute_outputs_exact_silence_for_float_pcm() {
        let mut bytes = 0.75_f32.to_le_bytes();
        apply_volume_with_gain(&mut bytes, OutputPcmFormat::Float32, 0.0);
        assert_eq!(f32::from_le_bytes(bytes), 0.0);
    }
}
