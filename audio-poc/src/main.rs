use std::{
    env,
    error::Error,
    io, process, thread,
    time::{Duration, Instant},
};

mod signal;

use signal::{CHANNELS, SAMPLE_RATE, SEGMENT_SECONDS, TOTAL_SECONDS, make_pcm};
use wasapi::{
    AudioClient, Device, DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat,
    initialize_mta,
};

fn main() {
    if let Err(error) = run() {
        eprintln!("ERROR: {error}");
        process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("list");

    // WASAPI is a COM API. Initialize COM on this thread and report failure.
    initialize_mta()
        .ok()
        .map_err(|e| io::Error::other(format!("COM MTA initialization failed: {e:?}")))?;

    let enumerator = DeviceEnumerator::new()?;

    match command {
        "list" => list_devices(&enumerator),
        "play" => {
            let filter = args.get(1).map(String::as_str);
            let device = choose_device(&enumerator, filter)?;
            play_diagnostic(device)
        }
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        other => {
            print_help();
            Err(io::Error::other(format!("unknown command: {other}")).into())
        }
    }
}

fn print_help() {
    println!("LiveTheMusic standalone WASAPI audio POC");
    println!("  cargo run -- list");
    println!("  cargo run -- play");
    println!("  cargo run -- play \"device name substring\"");
    println!();
    println!("The play diagnostic uses shared-mode WASAPI and a 48 kHz stereo float stream.");
    println!(
        "It plays 2-second sections: left 440 Hz, right 880 Hz, both, silence, low-level impulse."
    );
}

fn list_devices(enumerator: &DeviceEnumerator) -> Result<(), Box<dyn Error>> {
    let collection = enumerator.get_device_collection(&Direction::Render)?;
    let count = collection.get_nbr_devices()?;

    println!("Active render endpoints: {count}");
    for index in 0..count {
        let device = collection.get_device_at_index(index)?;
        let name = device.get_friendlyname()?;
        let id = device.get_id()?;
        let state = device.get_state()?;
        println!("[{index}] {name}");
        println!("    ID: {id}");
        println!("    State: {state:?}");
    }

    let default = enumerator.get_default_device(&Direction::Render)?;
    println!();
    println!("Default console render endpoint:");
    println!("    Name: {}", default.get_friendlyname()?);
    println!("    ID: {}", default.get_id()?);
    Ok(())
}

fn choose_device(
    enumerator: &DeviceEnumerator,
    filter: Option<&str>,
) -> Result<Device, Box<dyn Error>> {
    let Some(filter) = filter else {
        let device = enumerator.get_default_device(&Direction::Render)?;
        println!(
            "Using default console endpoint: {}",
            device.get_friendlyname()?
        );
        println!("Endpoint ID: {}", device.get_id()?);
        return Ok(device);
    };

    let collection = enumerator.get_device_collection(&Direction::Render)?;
    for index in 0..collection.get_nbr_devices()? {
        let device = collection.get_device_at_index(index)?;
        let name = device.get_friendlyname()?;
        let id = device.get_id()?;
        if name.to_lowercase().contains(&filter.to_lowercase()) || id.eq_ignore_ascii_case(filter) {
            println!("Using selected endpoint: {name}");
            println!("Endpoint ID: {id}");
            return Ok(device);
        }
    }

    Err(io::Error::other(format!(
        "no render endpoint name or ID matched '{filter}'; run `cargo run -- list` and choose explicitly"
    ))
    .into())
}

fn play_diagnostic(device: Device) -> Result<(), Box<dyn Error>> {
    let mut audio_client: AudioClient = device.get_iaudioclient()?;
    let mix_format = audio_client.get_mixformat()?;
    let desired_format = WaveFormat::new(
        32,
        32,
        &SampleType::Float,
        SAMPLE_RATE as usize,
        CHANNELS,
        None,
    );
    let block_align = desired_format.get_blockalign() as usize;
    let (default_period, minimum_period) = audio_client.get_device_period()?;

    println!("Device shared-mode mix format: {mix_format:?}");
    println!("Requested application stream format: {desired_format:?}");
    println!("Requested sample rate: {SAMPLE_RATE} Hz; channels: {CHANNELS}; format: float32");
    println!("Requested block alignment: {block_align} bytes per frame");
    println!("Device period: default={default_period} x 100ns, minimum={minimum_period} x 100ns");
    println!("Opening shared-mode event-driven stream; automatic conversion enabled.");

    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: default_period,
    };
    audio_client.initialize_client(&desired_format, &Direction::Render, &mode)?;

    let event = audio_client.set_get_eventhandle()?;
    let render_client = audio_client.get_audiorenderclient()?;
    let initial_frames = audio_client.get_available_space_in_frames()? as usize;
    let mut frame_cursor = 0_u64;

    if initial_frames > 0 {
        let pcm = make_pcm(initial_frames, frame_cursor);
        render_client.write_to_device(initial_frames, &pcm, None)?;
        frame_cursor += initial_frames as u64;
    }

    audio_client.start_stream()?;
    println!("Diagnostic started. Keep volume low; the impulse section includes a brief click.");

    let started = Instant::now();
    let total_frames = SAMPLE_RATE as u64 * TOTAL_SECONDS;
    let mut last_section = u64::MAX;

    while frame_cursor < total_frames {
        if let Err(error) = event.wait_for_event(1000) {
            let _ = audio_client.stop_stream();
            return Err(io::Error::other(format!("WASAPI event wait failed: {error:?}")).into());
        }

        let elapsed_section = (frame_cursor / SAMPLE_RATE as u64) / SEGMENT_SECONDS;
        if elapsed_section != last_section {
            last_section = elapsed_section;
            match elapsed_section {
                0 => println!("0–2s: LEFT only, 440 Hz"),
                1 => println!("2–4s: RIGHT only, 880 Hz"),
                2 => println!("4–6s: stereo, left 440 Hz + right 880 Hz"),
                3 => println!("6–8s: silence"),
                4 => println!("8–10s: low-level impulse at the start, then silence"),
                _ => {}
            }
        }

        let available = audio_client.get_available_space_in_frames()? as usize;
        if available == 0 {
            continue;
        }
        let remaining = (total_frames - frame_cursor) as usize;
        let frames_to_write = available.min(remaining);
        let pcm = make_pcm(frames_to_write, frame_cursor);
        render_client.write_to_device(frames_to_write, &pcm, None)?;
        frame_cursor += frames_to_write as u64;
    }

    // Let the last submitted frames drain briefly, then stop. Stop errors are not hidden.
    thread::sleep(Duration::from_millis(150));
    audio_client.stop_stream()?;
    println!(
        "Diagnostic completed in {:.2}s.",
        started.elapsed().as_secs_f64()
    );
    Ok(())
}
