# LiveTheMusic standalone audio POC

This crate is the first implementation step for LiveTheMusic. It is intentionally separate from Tauri and the old desktop app. FLAC is the first product playback format; WAV support is not a product requirement.

## Commands

Run these from the `audio-poc` directory:

```powershell
cargo run --locked -- list
cargo run --locked -- play
cargo run --locked -- play "Realtek"
cargo run --locked -- lifecycle "Realtek"
cargo run --locked -- flac "path\to\track.flac" "Realtek"
cargo test --locked
cargo fmt -- --check
```

- `list` enumerates active render endpoints, their friendly names/IDs/states, and the current default endpoint.
- `play` opens the shared-mode, event-driven 48 kHz stereo float32 diagnostic stream. The mix format is reported separately and is not presented as a verified hardware/DAC format.
- Passing a device-name substring or exact endpoint ID selects that endpoint. If it does not match, the program fails instead of silently switching to the default.
- The 10-second `play` diagnostic consists of 2-second sections: left-only 440 Hz, right-only 880 Hz, both, silence, and a low-level impulse.
- `lifecycle` runs two short tone stages on the selected endpoint, stopping and resetting between them. Errors remain visible.
- `flac <path> [device]` is the new native FLAC playback path. It uses Symphonia provisionally, decodes on a worker thread, passes PCM through a bounded queue, and requests the exact source sample rate and integer bit depth in WASAPI exclusive mode.
- The initial FLAC path supports stereo 16-, 24-, and 32-bit integer samples. It deliberately refuses unsupported bit depths or channel layouts rather than silently downmixing or converting.
- A stereo 24-bit / 192 kHz FLAC should request packed 24-bit integer PCM at 192000 Hz. If the endpoint refuses the exact format, playback must report an error; it must not silently switch to the diagnostic's 48 kHz float32 stream.
- End-of-stream drain uses WASAPI padding queries with a bounded timeout rather than a fixed sleep.
- The old WAV parser and fixture remain only as diagnostic/test artifacts; there is no WAV playback command in the CLI.

## Previously verified

- The WASAPI crate `wasapi 0.26.0` compiled and passed its earlier checks.
- Fourteen tests passed before the FLAC decoder integration edits.
- The 10-second diagnostic ran on `Speakers (Realtek(R) Audio)`; the user confirmed the stages work audibly, including left/right routing.
- The stop/reset/restart lifecycle smoke test completed on Realtek.
- The prior local WAV path ran at the API level through shared-mode 48 kHz float32 output. That path is not the product playback architecture and does not establish bit-perfect playback.

## Pending verification

- Symphonia 0.6.1 is not cached. Offline Cargo resolution fails because the dependency is missing. Do not fetch it until explicitly authorized.
- The FLAC code has not yet been compiled or tested against the exact Symphonia API.
- Generated fixture `test-assets/stereo-192k-s24.flac` contains two seconds of synthetic stereo tones (440 Hz left, 880 Hz right), with 192000 Hz and 24-bit raw samples verified by ffprobe. SHA-256: `964aca184fa1f5eec1db9faf99ef38ccd62e996ce2dbbb2560ab8e33fc8280d2`. It has not yet been decoded or played by the Rust code.
- Packed S24 sample representation and exact WASAPI exclusive initialization must be verified before any bit-perfect claim.
- Test malformed/truncated FLAC, short files, decoder errors, worker cancellation, end-of-stream drain, and repeat start/stop.
- The USB DAC remains untested.

No code in the existing desktop app is changed by this crate.
