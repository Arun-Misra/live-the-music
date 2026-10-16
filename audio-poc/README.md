# LiveTheMusic standalone audio POC

This crate is the first implementation step for LiveTheMusic. It is intentionally separate from Tauri and the old desktop app.

## Commands

```powershell
cargo run -- list
cargo run -- play
cargo run -- play "Realtek"
cargo test
```

- `list` enumerates active render endpoints, their friendly names/IDs/states, and the current default endpoint.
- `play` opens a shared-mode, event-driven WASAPI stream at a requested 48 kHz, stereo, float32 format and prints the endpoint mix format separately. The mix format is **not** presented as the negotiated application stream format.
- Passing a device-name substring selects that endpoint. If it does not match, the program fails instead of silently switching to the default.
- The 10-second diagnostic consists of 2-second sections: left-only 440 Hz, right-only 880 Hz, both, silence, and a low-level impulse.
- The audio output is deliberately low amplitude (0.10 for tones; 0.05 for the impulse). Keep system volume low during the first test.

## Current limitations

This is the first POC slice, not a production audio engine. It currently covers shared-mode event-driven output and basic endpoint selection. Exclusive-mode probing/playback, explicit stream-format verification, stable device notifications, pause/resume/flush lifecycle tests, local WAV/PCM input, bounded producer/consumer buffering, device-loss recovery, and long-duration stability remain future POC tasks.

No code in the existing desktop app is changed by this crate.
