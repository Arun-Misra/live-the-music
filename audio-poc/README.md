# LiveTheMusic standalone audio POC

This crate is the first implementation step for LiveTheMusic. It is intentionally separate from Tauri and the old desktop app.

## Commands

Run these from the `audio-poc` directory:

```powershell
cargo run --locked -- list
cargo run --locked -- play
cargo run --locked -- play "Realtek"
cargo run --locked -- lifecycle "Realtek"
cargo test --locked
cargo fmt -- --check
```

- `list` enumerates active render endpoints, their friendly names/IDs/states, and the current default endpoint.
- `play` opens a shared-mode, event-driven WASAPI stream at a requested 48 kHz, stereo, float32 format and prints the endpoint mix format separately. The mix format is **not** presented as a verified hardware/DAC format.
- Passing a device-name substring or exact endpoint ID selects that endpoint. If it does not match, the program fails instead of silently switching to the default.
- The 10-second `play` diagnostic consists of 2-second sections: left-only 440 Hz, right-only 880 Hz, both, silence, and a low-level impulse.
- `lifecycle` runs two short tone stages on the selected endpoint. It starts and writes the left-only tone, stops and resets the stream, then starts and writes the right-only tone and stops/resets again. Errors during stage writes or event waits trigger explicit stop/reset attempts and remain visible.
- The audio output is deliberately low amplitude (0.10 for tones; 0.05 for the impulse). Keep system volume low during testing.

## Verified so far

- The crate builds with the locked `wasapi 0.26.0` dependency.
- Six pure signal/layout unit tests pass.
- The 10-second diagnostic ran on `Speakers (Realtek(R) Audio)`.
- The user confirmed that the diagnostic stages work audibly, including the left/right channel test.
- The new stop/reset/restart lifecycle smoke test completed successfully on Realtek.

## Current limitations

This is a proof of concept, not a production audio engine. Exclusive-mode probing/playback, explicit actual-stream-format verification, stable device notifications, pause/resume, local WAV/PCM input, bounded producer/consumer buffering, device-loss recovery, automated repeated open/close tests, and long-duration stability remain future work. The USB DAC was not present in the most recent endpoint enumeration and remains untested.

No code in the existing desktop app is changed by this crate.
