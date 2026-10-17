use std::{error::Error, io, mem::size_of};

use wasapi::{AudioClient, Device};

use windows::Win32::Media::Audio::{
    WAVE_FORMAT_DIRECT_QUERY, WAVE_FORMAT_PCM, WAVE_FORMAT_QUERY, WAVEFORMATEX, WAVEOUTCAPSW,
    waveOutGetDevCapsW, waveOutGetNumDevs, waveOutOpen,
};

use crate::diagnostics;

pub(crate) fn print_endpoint_formats(device: &Device) -> Result<(), Box<dyn Error>> {
    let name = device.get_friendlyname()?;
    let id = device.get_id()?;
    let state = device.get_state()?;
    let client: AudioClient = device.get_iaudioclient()?;
    let shared_mix_format = client.get_mixformat()?;
    let selected_shared_device_format = device.get_device_format()?;

    println!("Endpoint: {name}");
    println!("Endpoint ID: {id}");
    println!("Endpoint state: {state:?}");
    println!("Windows shared-mode mix format: {shared_mix_format:?}");
    println!(
        "PKEY_AudioEngine_DeviceFormat (user-selected shared-mode device format): {selected_shared_device_format:?}"
    );
    println!(
        "Note: the endpoint property describes shared-mode engine format; it is not an exclusive-mode capability list."
    );

    diagnostics::emit_event(
        "endpoint_format_inspection",
        &[
            ("endpoint_name", name),
            ("endpoint_id", id),
            ("endpoint_state", format!("{state:?}")),
            ("shared_mix_format", format!("{shared_mix_format:?}")),
            (
                "selected_shared_device_format",
                format!("{selected_shared_device_format:?}"),
            ),
            (
                "property_semantics",
                "PKEY_AudioEngine_DeviceFormat describes the user-selected shared-mode format; it does not establish exclusive-mode support".to_string(),
            ),
        ],
    );
    Ok(())
}

/// Probe legacy WinMM wave-output format acceptance. These device IDs are from
/// waveOut, not WASAPI endpoint IDs, so do not infer a one-to-one device mapping.
pub(crate) fn probe_waveout_formats(filter: Option<&str>) -> Result<(), Box<dyn Error>> {
    let count = unsafe { waveOutGetNumDevs() };
    println!(
        "Legacy WinMM waveOut format queries (WAVE_FORMAT_QUERY and WAVE_FORMAT_DIRECT_QUERY; no stream opened)"
    );
    println!("Legacy waveOut devices reported: {count}");
    println!(
        "Important: waveOut device indices are not WASAPI endpoint IDs, and a positive result does not prove native WASAPI or bit-perfect support."
    );

    let mut matched = 0_u32;
    for index in 0..count {
        let mut caps = WAVEOUTCAPSW::default();
        let result = unsafe {
            waveOutGetDevCapsW(index as usize, &mut caps, size_of::<WAVEOUTCAPSW>() as u32)
        };
        if result != 0 {
            println!("waveOut device #{index}: capability query failed with MMRESULT {result}");
            continue;
        }

        let name_units = caps.szPname;
        let end = name_units
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(name_units.len());
        let name = String::from_utf16_lossy(&name_units[..end]);
        if filter.is_some_and(|value| !name.to_lowercase().contains(&value.to_lowercase())) {
            continue;
        }
        matched += 1;
        probe_one_waveout_device(index, &name)?;
    }

    if let Some(filter) = filter {
        if matched == 0
            && !filter.eq_ignore_ascii_case("mapper")
            && !filter.eq_ignore_ascii_case("default")
        {
            return Err(io::Error::other(format!(
                "no legacy waveOut device name matched '{filter}'; this filter is separate from the WASAPI endpoint selector"
            )).into());
        }
    }

    if filter.is_none()
        || filter.is_some_and(|value| {
            "default mapper".contains(&value.to_lowercase())
                || value.eq_ignore_ascii_case("wave mapper")
        })
    {
        probe_one_waveout_device(u32::MAX, "Default Wave Mapper")?;
    }
    Ok(())
}

fn probe_one_waveout_device(device_id: u32, name: &str) -> Result<(), Box<dyn Error>> {
    println!();
    println!("waveOut device {device_id}: {name}");
    println!("Rate (Hz) | PCM depth | WAVE_FORMAT_QUERY | WAVE_FORMAT_DIRECT_QUERY");
    println!("----------|-----------|-------------------|-------------------------");

    for sample_rate in [44_100_u32, 48_000, 88_200, 96_000, 176_400, 192_000] {
        for bits in [16_u16, 24_u16, 32_u16] {
            let channels = 2_u16;
            let bytes_per_sample = u32::from(bits / 8);
            let block_align = channels * (bits / 8);
            let format = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: channels,
                nSamplesPerSec: sample_rate,
                nAvgBytesPerSec: sample_rate * u32::from(block_align),
                nBlockAlign: block_align,
                wBitsPerSample: bits,
                cbSize: 0,
            };
            let query_result =
                unsafe { waveOutOpen(None, device_id, &format, None, None, WAVE_FORMAT_QUERY) };
            let direct_result = unsafe {
                waveOutOpen(
                    None,
                    device_id,
                    &format,
                    None,
                    None,
                    WAVE_FORMAT_DIRECT_QUERY,
                )
            };
            let query_label = if query_result == 0 {
                "accepted"
            } else {
                "rejected"
            };
            let direct_label = if direct_result == 0 {
                "accepted"
            } else {
                "rejected"
            };
            println!(
                "{sample_rate:>9} | {bits:>9} | {query_label} ({query_result}) | {direct_label} ({direct_result})"
            );
            for (query_mode, result) in [
                ("wave_format_query", query_result),
                ("wave_format_direct_query", direct_result),
            ] {
                diagnostics::emit_event(
                    "waveout_format_probe",
                    &[
                        ("legacy_device_id", device_id.to_string()),
                        ("legacy_device_name", name.to_string()),
                        ("api", "waveOutOpen".to_string()),
                        ("query_mode", query_mode.to_string()),
                        ("query_only", "true".to_string()),
                        ("sample_rate_hz", sample_rate.to_string()),
                        ("channels", channels.to_string()),
                        ("sample_format", format!("signed_integer_pcm_{bits}")),
                        ("block_align_bytes", block_align.to_string()),
                        ("bytes_per_sample", bytes_per_sample.to_string()),
                        (
                            "result",
                            if result == 0 {
                                "accepted".to_string()
                            } else {
                                "rejected".to_string()
                            },
                        ),
                        ("mmresult", result.to_string()),
                        (
                            "interpretation",
                            if query_mode == "wave_format_query" {
                                "WinMM query may allow format conversion; not WASAPI exclusive negotiation or proof of bit-perfect output".to_string()
                            } else {
                                "DIRECT query bypasses ACM conversion where supported; still not WASAPI exclusive negotiation or proof of bit-perfect output".to_string()
                            },
                        ),
                    ],
                );
            }
        }
    }
    Ok(())
}
