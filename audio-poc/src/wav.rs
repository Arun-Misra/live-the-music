use std::io;

use crate::signal::{CHANNELS, SAMPLE_RATE};

const MAX_WAV_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Encoding {
    PcmInteger,
    IeeeFloat,
}

#[derive(Debug)]
pub struct WavFile<'a> {
    bytes: &'a [u8],
    data_offset: usize,
    data_len: usize,
    channels: usize,
    sample_rate: u32,
    bits_per_sample: u16,
    block_align: usize,
    encoding: Encoding,
}

impl<'a> WavFile<'a> {
    pub fn parse(bytes: &'a [u8]) -> io::Result<Self> {
        if bytes.len() as u64 > MAX_WAV_BYTES {
            return Err(invalid("WAV file exceeds the 256 MiB safety limit"));
        }
        if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return Err(invalid("not a little-endian RIFF/WAVE file"));
        }

        let declared_riff_len = read_u32(bytes, 4)? as usize;
        let riff_end = declared_riff_len
            .checked_add(8)
            .ok_or_else(|| invalid("RIFF length overflow"))?;
        if riff_end > bytes.len() || riff_end < 12 {
            return Err(invalid("RIFF size extends beyond the file"));
        }

        let mut format: Option<(Encoding, usize, u32, u16, usize)> = None;
        let mut data: Option<(usize, usize)> = None;
        let mut cursor = 12_usize;

        while cursor.checked_add(8).is_some_and(|end| end <= riff_end) {
            let chunk_id = &bytes[cursor..cursor + 4];
            let chunk_len = read_u32(bytes, cursor + 4)? as usize;
            let chunk_start = cursor + 8;
            let chunk_end = chunk_start
                .checked_add(chunk_len)
                .ok_or_else(|| invalid("WAV chunk length overflow"))?;
            if chunk_end > riff_end {
                return Err(invalid("WAV chunk extends beyond the RIFF boundary"));
            }

            if chunk_id == b"fmt " {
                if format.is_some() {
                    return Err(invalid("multiple fmt chunks are not supported"));
                }
                format = Some(parse_format(&bytes[chunk_start..chunk_end])?);
            } else if chunk_id == b"data" {
                if data.is_some() {
                    return Err(invalid("multiple data chunks are not supported"));
                }
                data = Some((chunk_start, chunk_len));
            }

            cursor = chunk_end
                .checked_add(chunk_len & 1)
                .ok_or_else(|| invalid("WAV chunk padding overflow"))?;
            if cursor > riff_end {
                return Err(invalid(
                    "WAV chunk padding extends beyond the RIFF boundary",
                ));
            }
        }

        let (encoding, channels, sample_rate, bits_per_sample, block_align) =
            format.ok_or_else(|| invalid("missing fmt chunk"))?;
        let (data_offset, data_len) = data.ok_or_else(|| invalid("missing data chunk"))?;

        if !(1..=2).contains(&channels) {
            return Err(invalid("only mono and stereo WAV files are supported"));
        }
        if sample_rate == 0 {
            return Err(invalid("sample rate must be greater than zero"));
        }
        let bytes_per_sample = usize::from(bits_per_sample / 8);
        let expected_align = channels
            .checked_mul(bytes_per_sample)
            .ok_or_else(|| invalid("WAV block alignment overflow"))?;
        if block_align != expected_align {
            return Err(invalid(
                "WAV block alignment does not match its sample format",
            ));
        }
        if data_len == 0 {
            return Err(invalid("WAV data chunk is empty"));
        }
        if data_len % block_align != 0 {
            return Err(invalid("WAV data chunk ends with a partial sample frame"));
        }

        Ok(Self {
            bytes,
            data_offset,
            data_len,
            channels,
            sample_rate,
            bits_per_sample,
            block_align,
            encoding,
        })
    }

    pub fn source_sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn source_channels(&self) -> usize {
        self.channels
    }

    pub fn source_bits_per_sample(&self) -> u16 {
        self.bits_per_sample
    }

    pub fn source_frame_count(&self) -> usize {
        self.data_len / self.block_align
    }

    pub fn output_frame_count(&self) -> u64 {
        let source_frames = self.source_frame_count() as u128;
        let scaled = source_frames * u128::from(SAMPLE_RATE);
        scaled.div_ceil(u128::from(self.sample_rate)) as u64
    }

    /// Convert a destination frame to stereo float32, linearly resampling to the
    /// WASAPI POC's fixed output rate and duplicating mono into both channels.
    pub fn output_frame(&self, output_frame: u64) -> [f32; CHANNELS] {
        let source_position =
            output_frame as f64 * f64::from(self.sample_rate) / f64::from(SAMPLE_RATE);
        let source_floor = source_position.floor() as usize;
        let last_source_frame = self.source_frame_count().saturating_sub(1);
        let first = source_floor.min(last_source_frame);
        let second = (first + 1).min(last_source_frame);
        let fraction = (source_position - source_floor as f64).clamp(0.0, 1.0) as f32;

        let a = self.read_stereo_frame(first);
        let b = self.read_stereo_frame(second);
        [
            clean_sample(a[0] + (b[0] - a[0]) * fraction),
            clean_sample(a[1] + (b[1] - a[1]) * fraction),
        ]
    }

    fn read_stereo_frame(&self, frame: usize) -> [f32; CHANNELS] {
        let start = self.data_offset + frame * self.block_align;
        let bytes_per_sample = usize::from(self.bits_per_sample / 8);
        let left = decode_sample(
            &self.bytes[start..start + bytes_per_sample],
            self.encoding,
            self.bits_per_sample,
        );
        let right = if self.channels == 2 {
            let right_start = start + bytes_per_sample;
            decode_sample(
                &self.bytes[right_start..right_start + bytes_per_sample],
                self.encoding,
                self.bits_per_sample,
            )
        } else {
            left
        };
        [left, right]
    }
}

fn parse_format(chunk: &[u8]) -> io::Result<(Encoding, usize, u32, u16, usize)> {
    if chunk.len() < 16 {
        return Err(invalid("fmt chunk is shorter than the 16-byte base format"));
    }

    let original_tag = read_u16(chunk, 0)?;
    let channels = usize::from(read_u16(chunk, 2)?);
    let sample_rate = read_u32(chunk, 4)?;
    let byte_rate = read_u32(chunk, 8)?;
    let block_align = usize::from(read_u16(chunk, 12)?);
    let bits_per_sample = read_u16(chunk, 14)?;

    let tag = if original_tag == 0xfffe {
        if chunk.len() < 40 || read_u16(chunk, 16)? < 22 {
            return Err(invalid("WAVE_FORMAT_EXTENSIBLE fmt chunk is incomplete"));
        }
        let valid_bits = read_u16(chunk, 18)?;
        if valid_bits != bits_per_sample {
            return Err(invalid(
                "WAVE_FORMAT_EXTENSIBLE valid bits must match container bits in this POC",
            ));
        }
        let subtype = read_u32(chunk, 24)?;
        if subtype != 1 && subtype != 3 {
            return Err(invalid("unsupported extensible WAV subformat"));
        }
        let canonical_tail = [
            0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
        ];
        if chunk[28..40] != canonical_tail {
            return Err(invalid("unsupported extensible WAV subformat GUID"));
        }
        subtype as u16
    } else {
        original_tag
    };

    let encoding = match tag {
        1 => Encoding::PcmInteger,
        3 => Encoding::IeeeFloat,
        _ => {
            return Err(invalid(
                "only PCM integer and IEEE float WAV formats are supported",
            ));
        }
    };

    let expected_byte_rate = u64::from(sample_rate) * block_align as u64;
    if expected_byte_rate != u64::from(byte_rate) {
        return Err(invalid(
            "WAV byte rate does not match sample rate and block alignment",
        ));
    }

    let supported_bits = match encoding {
        Encoding::PcmInteger => matches!(bits_per_sample, 8 | 16 | 24 | 32),
        Encoding::IeeeFloat => matches!(bits_per_sample, 32 | 64),
    };
    if !supported_bits {
        return Err(invalid(format!(
            "unsupported {bits_per_sample}-bit WAV sample format"
        )));
    }

    Ok((
        encoding,
        channels,
        sample_rate,
        bits_per_sample,
        block_align,
    ))
}

fn decode_sample(bytes: &[u8], encoding: Encoding, bits: u16) -> f32 {
    let value = match encoding {
        Encoding::PcmInteger => match bits {
            8 => (f32::from(bytes[0]) - 128.0) / 128.0,
            16 => i16::from_le_bytes([bytes[0], bytes[1]]) as f32 / 32768.0,
            24 => {
                let raw =
                    i32::from(bytes[0]) | (i32::from(bytes[1]) << 8) | (i32::from(bytes[2]) << 16);
                let signed = if raw & 0x0080_0000 != 0 {
                    raw | !0x00ff_ffff
                } else {
                    raw
                };
                signed as f32 / 8_388_608.0
            }
            32 => {
                i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f32
                    / 2_147_483_648.0
            }
            _ => 0.0,
        },
        Encoding::IeeeFloat => match bits {
            32 => f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            64 => f64::from_le_bytes([
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
            ]) as f32,
            _ => 0.0,
        },
    };
    clean_sample(value)
}

fn clean_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn read_u16(bytes: &[u8], offset: usize) -> io::Result<u16> {
    let raw = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| invalid("unexpected end of WAV while reading a 16-bit field"))?;
    Ok(u16::from_le_bytes([raw[0], raw[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> io::Result<u32> {
    let raw = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| invalid("unexpected end of WAV while reading a 32-bit field"))?;
    Ok(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(format_tag: u16, channels: u16, sample_rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
        let block_align = channels * (bits / 8);
        let byte_rate = sample_rate * u32::from(block_align);
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&format_tag.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&byte_rate.to_le_bytes());
        bytes.extend_from_slice(&block_align.to_le_bytes());
        bytes.extend_from_slice(&bits.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
        bytes.extend_from_slice(data);
        if data.len() % 2 != 0 {
            bytes.push(0);
        }
        let riff_len = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&riff_len.to_le_bytes());
        bytes
    }

    #[test]
    fn parses_stereo_pcm16_and_preserves_channel_order() {
        let bytes = wav(
            1,
            2,
            SAMPLE_RATE,
            16,
            &[0x00, 0x40, 0x00, 0xc0, 0x00, 0xc0, 0x00, 0x40],
        );
        let parsed = WavFile::parse(&bytes).unwrap();
        assert_eq!(parsed.source_channels(), 2);
        assert_eq!(parsed.source_bits_per_sample(), 16);
        assert_eq!(parsed.output_frame_count(), 2);
        assert_eq!(parsed.output_frame(0), [0.5, -0.5]);
        assert_eq!(parsed.output_frame(1), [-0.5, 0.5]);
    }

    #[test]
    fn duplicates_mono_samples_into_stereo() {
        let bytes = wav(1, 1, SAMPLE_RATE, 8, &[0, 128, 255]);
        let parsed = WavFile::parse(&bytes).unwrap();
        assert_eq!(parsed.output_frame(0), [-1.0, -1.0]);
        assert_eq!(parsed.output_frame(1), [0.0, 0.0]);
        assert_eq!(parsed.output_frame(2), [127.0 / 128.0, 127.0 / 128.0]);
    }

    #[test]
    fn converts_signed_pcm24_and_clamps_float_samples() {
        let bytes = wav(1, 1, SAMPLE_RATE, 24, &[0x00, 0x00, 0x80, 0xff, 0xff, 0x7f]);
        let parsed = WavFile::parse(&bytes).unwrap();
        assert_eq!(parsed.output_frame(0), [-1.0, -1.0]);
        assert_eq!(parsed.output_frame(1), [8_388_607.0 / 8_388_608.0; 2]);

        let float_bytes = wav(3, 1, SAMPLE_RATE, 32, &[0x00, 0x00, 0xc0, 0x3f]);
        let parsed_float = WavFile::parse(&float_bytes).unwrap();
        assert_eq!(parsed_float.output_frame(0), [1.0, 1.0]);
    }

    #[test]
    fn linearly_resamples_44100_hz_to_48000_hz() {
        let bytes = wav(
            1,
            1,
            44_100,
            16,
            &[0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0xc0],
        );
        let parsed = WavFile::parse(&bytes).unwrap();
        assert_eq!(parsed.output_frame_count(), 5);
        assert_eq!(parsed.output_frame(0), [0.0, 0.0]);
        assert!(parsed.output_frame(1)[0] > 0.0);
    }

    #[test]
    fn rejects_partial_frames_and_unknown_encodings() {
        let partial = wav(1, 2, SAMPLE_RATE, 16, &[0, 0, 0]);
        assert!(WavFile::parse(&partial).is_err());
        let unknown = wav(6, 1, SAMPLE_RATE, 8, &[128]);
        assert!(WavFile::parse(&unknown).is_err());
    }

    #[test]
    fn supports_pcm32_and_float64() {
        let pcm32 = wav(1, 1, SAMPLE_RATE, 32, &[0x00, 0x00, 0x00, 0x40]);
        assert_eq!(WavFile::parse(&pcm32).unwrap().output_frame(0), [0.5, 0.5]);

        let float64 = wav(3, 1, SAMPLE_RATE, 64, &0.25_f64.to_le_bytes());
        assert_eq!(
            WavFile::parse(&float64).unwrap().output_frame(0),
            [0.25, 0.25]
        );
    }

    #[test]
    fn non_finite_float_samples_are_silenced() {
        let bytes = wav(3, 1, SAMPLE_RATE, 32, &f32::NAN.to_le_bytes());
        assert_eq!(WavFile::parse(&bytes).unwrap().output_frame(0), [0.0, 0.0]);
    }

    #[test]
    fn rejects_riff_sizes_that_exceed_the_file() {
        let mut bytes = wav(1, 1, SAMPLE_RATE, 8, &[128]);
        bytes[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(WavFile::parse(&bytes).is_err());
    }
}
