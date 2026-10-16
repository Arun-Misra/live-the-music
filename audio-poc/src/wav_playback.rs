use std::{
    error::Error,
    fs::File,
    io::{self, Read},
    path::Path,
    thread,
    time::{Duration, Instant},
};

use crate::{
    open_shared_float_stream,
    signal::{CHANNELS, SAMPLE_RATE},
    wav::WavFile,
};
use wasapi::Device;

const MAX_INPUT_BYTES: u64 = 256 * 1024 * 1024;

pub fn play(path: &Path, device: Device) -> Result<(), Box<dyn Error>> {
    let metadata = std::fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(io::Error::other("WAV path is not a regular file").into());
    }
    if metadata.len() > MAX_INPUT_BYTES {
        return Err(io::Error::other("WAV file exceeds the 256 MiB safety limit").into());
    }

    let mut file = File::open(path)?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.by_ref()
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_INPUT_BYTES {
        return Err(io::Error::other(
            "WAV file grew beyond the 256 MiB safety limit while reading",
        )
        .into());
    }

    let wav = WavFile::parse(&bytes)?;
    let output_frames = wav.output_frame_count();
    println!("Input WAV: {}", path.display());
    println!(
        "Source format: {} Hz, {} channel(s), {}-bit; {} source frames",
        wav.source_sample_rate(),
        wav.source_channels(),
        wav.source_bits_per_sample(),
        wav.source_frame_count()
    );
    println!(
        "Output format: {SAMPLE_RATE} Hz, {CHANNELS} channels, float32; {output_frames} output frames"
    );
    println!("Resampling: linear interpolation when needed; mono is duplicated to stereo.");

    let (audio_client, render_client, event) = open_shared_float_stream(&device)?;
    let started = Instant::now();
    let mut frame_cursor = 0_u64;
    let playback_result: Result<(), Box<dyn Error>> = (|| {
        let initial_space = audio_client.get_available_space_in_frames()? as usize;
        if initial_space == 0 {
            return Err(io::Error::other("WASAPI reported no initial render-buffer space").into());
        }

        let first_count = initial_space.min(output_frames as usize);
        let first_pcm = make_output_pcm(&wav, frame_cursor, first_count);
        render_client.write_to_device(first_count, &first_pcm, None)?;
        frame_cursor += first_count as u64;

        audio_client.start_stream()?;
        println!("WAV playback started. Keep volume low for the first test.");

        while frame_cursor < output_frames {
            event.wait_for_event(1000).map_err(|error| {
                io::Error::other(format!(
                    "WASAPI event wait failed during WAV playback: {error:?}"
                ))
            })?;

            let available = audio_client.get_available_space_in_frames()? as usize;
            if available == 0 {
                continue;
            }
            let remaining = (output_frames - frame_cursor) as usize;
            let frames_to_write = available.min(remaining);
            let pcm = make_output_pcm(&wav, frame_cursor, frames_to_write);
            render_client.write_to_device(frames_to_write, &pcm, None)?;
            frame_cursor += frames_to_write as u64;
        }

        // Let the final buffer drain before stopping the stream.
        thread::sleep(Duration::from_millis(150));
        Ok(())
    })();

    let stop_result = audio_client.stop_stream();
    playback_result?;
    stop_result.map_err(|error| {
        io::Error::other(format!("WASAPI stop failed after WAV playback: {error:?}"))
    })?;

    println!(
        "WAV playback completed: {:.2}s wall time.",
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

fn make_output_pcm(wav: &WavFile<'_>, first_frame: u64, count: usize) -> Vec<u8> {
    let mut output = Vec::with_capacity(count * CHANNELS * std::mem::size_of::<f32>());
    for offset in 0..count {
        let [left, right] = wav.output_frame(first_frame + offset as u64);
        output.extend_from_slice(&left.to_le_bytes());
        output.extend_from_slice(&right.to_le_bytes());
    }
    output
}
