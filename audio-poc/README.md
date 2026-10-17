# LiveTheMusic standalone audio POC

This crate is the first implementation step for LiveTheMusic. It is intentionally separate from Tauri and the old desktop app. FLAC is the first product playback format; WAV support is not a product requirement.

## Commands

Run these from the `audio-poc` directory:

```powershell
cargo run --locked -- list
cargo run --locked -- play
cargo run --locked -- play "Realtek"
cargo run --locked -- lifecycle "Realtek"
cargo run --locked -- lifecycle-stress "Realtek" 10
cargo run --locked -- media-shared "path\to\audio.m4a" "AB13X"
cargo run --locked -- media-shared-stress "path\to\audio.m4a" "AB13X" 10
cargo run --locked -- flac "path\to\track.flac" "Realtek"
cargo test --locked
cargo fmt -- --check
```

- `list` enumerates active render endpoints, their friendly names/IDs/states, and the current default endpoint. Every command that initializes WASAPI also registers WASAPI endpoint notifications for add/remove/state/default changes and emits JSON-line events. Active sessions stay pinned to the chosen endpoint; an unavailable endpoint produces explicit stop/restart guidance rather than silently switching output.
- `play` opens the shared-mode, event-driven 48 kHz stereo float32 diagnostic stream. The mix format is reported separately and is not presented as a verified hardware/DAC format.
- Passing a device-name substring or exact endpoint ID selects that endpoint. If it does not match, the program fails instead of silently switching to the default.
- The 10-second `play` diagnostic consists of 2-second sections: left-only 440 Hz, right-only 880 Hz, both, silence, and a low-level impulse.
- `lifecycle` runs two short tone stages on the selected endpoint, stopping and resetting between them. Errors remain visible. `lifecycle-stress` repeats this cycle 1–20 times (default 10).
- `flac <path> [device]` is the new native FLAC playback path. It uses Symphonia provisionally, decodes on a worker thread, passes PCM through a bounded queue, and requests the exact source sample rate and integer bit depth in WASAPI exclusive mode.
- The initial FLAC path supports stereo 16-, 24-, and 32-bit integer samples. It deliberately refuses unsupported bit depths or channel layouts rather than silently downmixing or converting.
- A stereo 24-bit / 192 kHz FLAC first requests packed 24-bit integer PCM at 192000 Hz. If the Windows default endpoint rejects exclusive output with an unsupported-format or exclusive-mode error, the `flac` default route retries in shared mode and reports the float32 conversion. When a device is explicitly selected, the `flac` command remains strict and reports the rejection instead of falling back.
- Exclusive event-driven output gathers frames across FLAC chunks and writes exactly one complete endpoint buffer per event. End-of-stream waits for the known duration of the final packet because `GetCurrentPadding` is not useful in this mode.
- `media <path> [device]` tries exclusive output first. When no device is specified and the Windows default endpoint rejects the exclusive format, it retries through shared-mode float32 output and emits a `default_output_shared_fallback` event. Explicitly selected endpoints remain strict. Shared-mode conversion is reported and is not bit-perfect. `media-shared <path> [device]` remains the explicit shared-mode option; `media-shared-lifecycle` adds a pause/resume check, and `media-shared-stress` repeats complete sessions (1–10 iterations).

The old WAV parser and fixture remain only as diagnostic/test artifacts; there is no WAV playback command in the CLI.

## Previously verified

- The WASAPI crate `wasapi 0.26.0` compiled and passed its earlier checks.
- Fourteen tests passed before the FLAC decoder integration edits.
- The 10-second diagnostic ran on `Speakers (Realtek(R) Audio)`; the user confirmed the stages work audibly, including left/right routing.
- The stop/reset/restart lifecycle smoke test completed on Realtek.
- The prior local WAV path ran at the API level through shared-mode 48 kHz float32 output. That path is not the product playback architecture and does not establish bit-perfect playback.

## Pending verification

- Symphonia 0.6.1 and its transitive Cargo dependencies are fetched and recorded in Cargo.lock. Latest offline validation: `cargo fmt -- --check`, `cargo check --offline`, and `cargo test --offline` pass; 57 tests passed, 0 failed. The only warning is the pre-existing unused `WavFile::source_sample_rate` method. The notification registration was exercised on the current Windows host, and shared AAC lifecycle playback completed on the current default endpoint.

- Generated fixture `test-assets/stereo-192k-s24.flac` contains two seconds of synthetic stereo tones (440 Hz left, 880 Hz right), with 192000 Hz and 24-bit raw samples verified by ffprobe. SHA-256: `964aca184fa1f5eec1db9faf99ef38ccd62e996ce2dbbb2560ab8e33fc8280d2`. Rust decoded all 384000 frames, preserved distinct channels, packed 6-byte stereo S24 frames, and passed STREAMINFO MD5 verification.
- `test-assets/stereo-44k-s16.flac` is a 0.1-second 44.1 kHz stereo S16 fixture (4410 frames), SHA-256 `40b9f3e961b6274503715f0958672bd0d2e3660bf553d1a893bc801ee89f717e`.
- `test-assets/stereo-44k-s24.flac` is a 0.1-second 44.1 kHz stereo S24 fixture (4410 frames), SHA-256 `12eb0dd3588bf68253f73064b792746da276fd439b0a21d9d1882fe5d58f64b1`.
- `test-assets/stereo-48k-s24.flac` is a 0.1-second 48 kHz stereo S24 fixture (4800 frames), SHA-256 `a10bc2f9de45cb078d4709ef4594678a68083080fed0c04bfa170dfeb98bec54`.
- `test-assets/stereo-96k-s24.flac` is a 0.1-second 96 kHz stereo S24 fixture (9600 frames), SHA-256 `c9a192c721055ca6c1cef71d2caf6411a5ab7d7dff67f5cb459727636e0011c0`. All four regular S16/S24 fixtures decode with exact source rate/width, expected frame counts, stereo samples, and verified STREAMINFO MD5. Realtek exact-format playback also completes for all five tested S16/S24 formats.
- `test-assets/stereo-192k-s24-short.flac` is a 5 ms, 192 kHz stereo S24 fixture (960 frames), SHA-256 `6551896f34ebd63c6f132c43020ee838133d5af6715cf273234e1bc74fd6d034`. It decodes and completes Realtek playback by filling the unused tail of the 1920-frame event buffer with zeroes.
- `test-assets/mono-44k-s16.flac` is a 0.1-second mono S16 file at 44.1 kHz, SHA-256 `089ac253922652344d1f7908b7e6f0a33232133e1394e50f0d5b9b73f37c649a`. The decoder rejects it with the explicit stereo-only error before playback begins.
- Symphonia's FLAC decoder emits left-aligned S32 samples even for 24-bit FLAC; the POC checks that the low padding bits are zero, then shifts and packs three little-endian bytes per sample. The fixture test verifies packing size and decoder MD5. Realtek accepts and initializes exact exclusive S16/44.1 kHz, packed S24/44.1 kHz, S24/48 kHz, S24/96 kHz, and S24/192 kHz formats; full-buffer writes and playback commands complete with zero decoder-starvation observations. The 44.1 kHz path requires a buffer-alignment retry using a fresh audio client. Physical audibility and digital bit-perfect verification remain pending.
- A 32-bit FLAC fixture is still pending. FFmpeg's available FLAC encoder emitted 24-bit FLAC even when given S32 input; do not count that output as 32-bit coverage.
- Short-file playback, truncated-FLAC error reporting, mono-layout rejection, and decoder-worker cancellation now pass. Two consecutive short-file exclusive playback runs also complete successfully. Test unsupported formats, device-loss recovery, and broader decoder failures.
- The USB DAC remains untested.

No code in the existing desktop app is changed by this crate.