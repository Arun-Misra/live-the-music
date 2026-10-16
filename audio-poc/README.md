# LiveTheMusic standalone audio POC

This crate is the first implementation step for LiveTheMusic. It is intentionally separate from Tauri and the old desktop app.

## Commands

Run these from the `audio-poc` directory:

```powershell
cargo run --locked -- list
cargo run --locked -- play
cargo run --locked -- play "Realtek"
cargo run --locked -- lifecycle "Realtek"
cargo run --locked -- wav "test-assets/stereo-44100.wav" "Realtek"
cargo test --locked
cargo fmt -- --check
```

- `list` enumerates active render endpoints, their friendly names/IDs/states, and the current default endpoint.
- `play` opens a shared-mode, event-driven WASAPI stream at a requested 48 kHz, stereo, float32 format and prints the endpoint mix format separately. The mix format is **not** presented as a verified hardware/DAC format.
- Passing a device-name substring or exact endpoint ID selects that endpoint. If it does not match, the program fails instead of silently switching to the default.
- The 10-second `play` diagnostic consists of 2-second sections: left-only 440 Hz, right-only 880 Hz, both, silence, and a low-level impulse.
- `lifecycle` runs two short tone stages on the selected endpoint. It starts and writes the left-only tone, stops and resets the stream, then starts and writes the right-only tone and stops/resets again. Errors during stage writes or event waits trigger explicit stop/reset attempts and remain visible.
- `wav <path> [device]` plays a local, uncompressed RIFF/WAVE file through the same output path. Quote paths containing spaces.
- WAV support is deliberately narrow: mono/stereo PCM integer at 8/16/24/32 bits or IEEE float at 32/64 bits, with ordinary or supported WAVE_FORMAT_EXTENSIBLE subformats. Files are limited to 256 MiB, must have valid chunk boundaries and complete frames, and are read before playback begins.
- WAV samples are converted to stereo float32. Mono is duplicated to both channels, samples are sanitized/clamped, and sample rates are linearly resampled to the output POC's fixed 48 kHz. Linear interpolation is a correctness-first POC resampler, not the final high-quality resampling choice.
- The audio output is deliberately low amplitude in the test asset. Keep system volume low during testing.

## Verified so far

- The crate builds with the locked `wasapi 0.26.0` dependency.
- Fourteen unit tests pass across signal generation, PCM layout, WAV parsing, channel order, integer/float decoding, 44.1-to-48 kHz resampling, malformed files, and non-finite sample handling.
- The 10-second diagnostic ran on `Speakers (Realtek(R) Audio)`; the user confirmed the stages work audibly, including left/right routing.
- The stop/reset/restart lifecycle smoke test completed successfully on Realtek.
- The included `test-assets/stereo-44100.wav` is a two-second, low-level, 44.1 kHz stereo PCM16 fixture with distinct 440 Hz left and 880 Hz right tones.
- The local WAV path ran to completion on Realtek, reporting 88,200 source frames converted to 96,000 output frames at 48 kHz, with no reported WASAPI error.

## Current limitations

This is a proof of concept, not a production audio engine. Exclusive-mode probing/playback, explicit actual-stream-format verification, stable device notifications, pause/resume, bounded streaming file I/O (the current WAV parser retains a bounded file buffer), device-loss recovery, automated repeated open/close tests, and long-duration stability remain future work. The linear resampler is not suitable as the final high-quality resampling implementation. The USB DAC was not present in the most recent endpoint enumeration and remains untested.

No code in the existing desktop app is changed by this crate.
