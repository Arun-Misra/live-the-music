use std::{error::Error, io, path::Path, time::Duration};

use crate::media_decoder::{DecodeMessage, receive_message, spawn_decoder};

pub(crate) fn run(path: &Path) -> Result<(), Box<dyn Error>> {
    let (receiver, worker) = spawn_decoder(path.to_path_buf());
    let mut source_info = None;
    let packets_decoded;
    let mut frames_decoded = 0_u64;
    let mut output_format = None;
    let mut output_rate = None;
    let mut output_channels = None;

    loop {
        let message = receive_message(&receiver, Duration::from_secs(10))?
            .ok_or_else(|| io::Error::other("timed out while decoding media"))?;
        match message {
            DecodeMessage::Info(info) => {
                println!("Input: {}", path.display());
                println!("Detected codec: {}", info.codec);
                println!("Declared sample rate: {:?} Hz", info.source_sample_rate);
                println!("Declared bit depth: {:?} bits", info.source_bits_per_sample);
                println!("Declared channels: {:?}", info.source_channels);
                source_info = Some(info);
            }
            DecodeMessage::Pcm(chunk) => {
                let bytes_per_sample = match chunk.format {
                    crate::media_decoder::DecodedPcmFormat::U8 => 1,
                    crate::media_decoder::DecodedPcmFormat::S16 => 2,
                    crate::media_decoder::DecodedPcmFormat::S24 => 3,
                    crate::media_decoder::DecodedPcmFormat::S32
                    | crate::media_decoder::DecodedPcmFormat::F32 => 4,
                    crate::media_decoder::DecodedPcmFormat::F64 => 8,
                };
                let expected_bytes = chunk
                    .frames
                    .checked_mul(chunk.channels)
                    .and_then(|samples| samples.checked_mul(bytes_per_sample))
                    .ok_or_else(|| io::Error::other("decoded PCM byte count overflow"))?;
                if chunk.bytes.len() != expected_bytes {
                    drop(receiver);
                    let _ = worker.join();
                    return Err(io::Error::other(format!(
                        "decoder delivered {} PCM bytes; expected {expected_bytes}",
                        chunk.bytes.len()
                    ))
                    .into());
                }
                frames_decoded = frames_decoded
                    .checked_add(chunk.frames as u64)
                    .ok_or_else(|| io::Error::other("decoded frame count overflow"))?;
                output_format = Some(chunk.format.label());
                output_rate = Some(chunk.sample_rate);
                output_channels = Some(chunk.channels);
            }
            DecodeMessage::End {
                packets_decoded: packets,
                frames_decoded: frames,
            } => {
                packets_decoded = packets;
                if frames != frames_decoded {
                    drop(receiver);
                    let _ = worker.join();
                    return Err(io::Error::other(format!(
                        "decoder reported {frames} frames but delivered {frames_decoded} PCM frames"
                    ))
                    .into());
                }
                break;
            }
            DecodeMessage::Error(error) => {
                drop(receiver);
                let _ = worker.join();
                return Err(io::Error::other(error).into());
            }
        }
    }

    let worker_result = worker
        .join()
        .map_err(|_| io::Error::other("decoder worker panicked"))?;
    worker_result.map_err(io::Error::other)?;
    if source_info.is_none() || frames_decoded == 0 {
        return Err(io::Error::other("decoder completed without producing audio PCM").into());
    }

    println!("Decode result: success");
    println!("Decoded packets: {packets_decoded}");
    println!("Decoded frames: {frames_decoded}");
    println!(
        "Decoded PCM representation: {}",
        output_format.unwrap_or("unknown")
    );
    println!("Decoded sample rate: {:?} Hz", output_rate);
    println!("Decoded channels: {:?}", output_channels);
    println!("This command validates decoding only; it does not perform output-device playback.");
    Ok(())
}
