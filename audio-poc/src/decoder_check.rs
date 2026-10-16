use std::{error::Error, fs::File, io, path::Path};

use symphonia::{
    core::{
        audio::GenericAudioBufferRef,
        codecs::audio::AudioDecoderOptions,
        errors::Error as SymphoniaError,
        formats::{FormatOptions, TrackType, probe::Hint},
        io::MediaSourceStream,
        meta::MetadataOptions,
    },
    default::get_probe,
};

use crate::codec_registry::get_codec_registry;

pub(crate) fn run(path: &Path) -> Result<(), Box<dyn Error>> {
    let metadata = std::fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(io::Error::other("input path is not a regular file").into());
    }
    const MAX_INPUT_BYTES: u64 = 4 * 1024 * 1024 * 1024;
    if metadata.len() > MAX_INPUT_BYTES {
        return Err(io::Error::other(format!(
            "input file is {} bytes; limit is {MAX_INPUT_BYTES} bytes",
            metadata.len()
        ))
        .into());
    }

    let file = File::open(path)?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|value| value.to_str()) {
        hint.with_extension(extension);
    }

    let mut format_reader = get_probe().probe(
        &hint,
        source,
        FormatOptions::default(),
        MetadataOptions::default(),
    )?;
    let (track_id, codec_params) = {
        let track = format_reader
            .default_track(TrackType::Audio)
            .ok_or_else(|| io::Error::other("input has no default audio track"))?;
        let params = track
            .codec_params
            .as_ref()
            .ok_or_else(|| io::Error::other("audio track has no codec parameters"))?
            .audio()
            .ok_or_else(|| io::Error::other("selected track is not audio"))?
            .clone();
        (track.id, params)
    };

    println!("Input: {}", path.display());
    println!("Detected codec: {:?}", codec_params.codec);
    println!("Declared sample rate: {:?} Hz", codec_params.sample_rate);
    println!(
        "Declared bit depth: {:?} bits",
        codec_params.bits_per_sample
    );
    println!(
        "Declared channels: {:?}",
        codec_params
            .channels
            .as_ref()
            .map(|channels| channels.count())
    );

    let mut decoder = get_codec_registry()
        .make_audio_decoder(&codec_params, &AudioDecoderOptions::default())
        .map_err(|error| {
            io::Error::other(format!("no usable decoder for this audio track: {error}"))
        })?;

    let mut total_frames = 0_u64;
    let mut packets_decoded = 0_u64;
    let mut output_format = "no decoded frames";
    let mut output_rate = None;
    let mut output_channels = None;

    loop {
        let packet = match format_reader.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(error) => {
                return Err(io::Error::other(format!("container demux failed: {error}")).into());
            }
        };
        if packet.track_id != track_id {
            continue;
        }

        let decoded = decoder
            .decode(&packet)
            .map_err(|error| io::Error::other(format!("audio decode failed: {error}")))?;
        let frames = decoded.frames();
        if frames == 0 {
            continue;
        }
        total_frames = total_frames
            .checked_add(frames as u64)
            .ok_or_else(|| io::Error::other("decoded frame count overflow"))?;
        packets_decoded += 1;
        output_format = match &decoded {
            GenericAudioBufferRef::U8(_) => "U8",
            GenericAudioBufferRef::S16(_) => "S16",
            GenericAudioBufferRef::S24(_) => "S24",
            GenericAudioBufferRef::S32(_) => "S32",
            GenericAudioBufferRef::F32(_) => "F32",
            GenericAudioBufferRef::F64(_) => "F64",
            _ => "other Symphonia PCM format",
        };
        output_rate = Some(decoded.spec().rate());
        output_channels = Some(decoded.spec().channels().count());
    }

    let _finalize = decoder.finalize();
    if total_frames == 0 {
        return Err(
            io::Error::other("decoder completed without producing any audio frames").into(),
        );
    }

    println!("Decode result: success");
    println!("Decoded packets: {packets_decoded}");
    println!("Decoded frames: {total_frames}");
    println!("Decoded PCM representation: {output_format}");
    println!("Decoded sample rate: {:?} Hz", output_rate);
    println!("Decoded channels: {:?}", output_channels);
    println!("This command validates decoding only; it does not perform output-device playback.");
    Ok(())
}
#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn decodes_aac_lc_in_mp4_container() {
        super::run(Path::new("test-assets/stereo-aac.m4a"))
            .expect("Symphonia should decode the AAC-LC test fixture");
    }

    #[test]
    fn decodes_opus_in_ogg_container() {
        super::run(Path::new("test-assets/stereo-opus.ogg"))
            .expect("Symphonia with the libopus adapter should decode the Opus test fixture");
    }
}
