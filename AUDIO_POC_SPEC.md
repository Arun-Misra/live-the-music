# LiveTheMusic — Standalone Audio POC Specification

**Status:** WASAPI signal/lifecycle POC passed on Realtek; Symphonia FLAC decode and exact-format 24-bit/192 kHz playback command pass; physical audibility and digital verification remain pending
**Date:** 2026-10-16  
**Scope:** Windows-only audio backend experiment. This is not the application, Tauri shell, or native extraction pipeline. It now includes the first local FLAC decode-to-WASAPI experiment; the full decoder pipeline remains unverified.

## Objective

Prove that the Rust WASAPI backend can open, report, write to, stop, flush, drain and close real Windows output devices with observable errors and correct stereo routing. Then prove native FLAC decoding and exact source-format output, including 24-bit / 192 kHz, before integrating network extraction or the full UI.

The POC should be disposable or reusable as a test harness. It must not modify the existing application.

## Non-goals

- No Tauri/React UI.
- No YouTube extraction, InnerTube requests, player-script execution or account sessions.
- No FFmpeg integration or stream URL playback.
- No DSP, EQ, volume normalization, resampling or dithering.
- No claim of bit-perfect output until a digital comparison test passes.
- FLAC is the first local playback format. The WAV parser/fixture is a legacy diagnostic artifact, not the product playback target.
- The source-native mode must preserve sample rate and integer sample format; exact-format exclusive output failure is reported, never silently converted.
- No custom C/WASAPI fallback unless a tested crate limitation is demonstrated and separately approved.

## Proposed structure

Create only after the Rust toolchain is ready:

- audio-poc/Cargo.toml — minimal dependency list. Current docs.rs identifies wasapi 0.26.0 as the leading candidate, but some indexed method pages show older version metadata; verify the exact crate archive/API and compile it before pinning.
- audio-poc/src/main.rs — CLI arguments, device/mode selection and test orchestration.
- audio-poc/src/output.rs — WASAPI adapter, initialization and stream lifecycle.
- audio-poc/src/signal.rs — deterministic WASAPI diagnostic signal generator.
- audio-poc/src/flac.rs — native FLAC decode worker and bounded PCM message queue.
- audio-poc/src/flac_playback.rs — exact-format exclusive WASAPI playback, full-buffer event writes, and final-buffer-duration drain.
- audio-poc/src/diagnostics.rs — structured log/event output with no sensitive values.
- audio-poc/tests/ — pure tests for signal layout, frame arithmetic and mode/config parsing.

Keep the first implementation small. Do not create placeholder modules that have no executable purpose.

## Backend candidate and API checks

The first candidate is the Rust wasapi crate (docs.rs currently identifies 0.26.0). Its documented API includes AudioClient, StreamMode with shared/exclusive and event/poll variants, AudioClientProperties/StreamOption::Raw, device enumeration/notifications, buffer queries and stream lifecycle methods. Because some indexed docs pages show older version metadata, verify the exact published crate source and method signatures before pinning the dependency. If any required method is missing, document the gap and compare alternatives; do not immediately add custom native code.

## CLI behavior

The harness should support:
- Listing output endpoints and their stable IDs/friendly names.
- Selecting an endpoint explicitly, with default endpoint as an option.
- Selecting shared or exclusive mode.
- Selecting event-driven or polling mode only when the chosen crate supports that combination.
- Requesting raw stream properties independently of shared/exclusive mode; default is off.
- Selecting a test signal: silence, left-only, right-only, stereo-distinct tones, or short impulse.
- Selecting a bounded duration and output sample rate/format from an explicit supported set.
- Printing a summary and returning non-zero on a real initialization/write/drain failure.

CLI spelling is an implementation detail; keep behavior stable and documented.

## Signal fixtures

Use deterministic generated PCM with explicit channel layout:
- Left-only: 440 Hz left, exact digital silence right.
- Right-only: exact digital silence left, 880 Hz right.
- Stereo-distinct: 440 Hz left and 880 Hz right.
- Silence: exact zero samples in both channels.
- Impulse: bounded impulse at a documented frame index, followed by silence.

Start with 48 kHz stereo S16 to reduce the number of variables. Add S24/float only where the selected backend exposes a reliable stream-format contract. Keep generated samples and frame counts unit-tested without requiring an audio device.

## Required run matrix

For every supported endpoint, record each valid combination separately:

| Dimension | Cases |
|---|---|
| Endpoint | Built-in Realtek analog output; external USB DAC; any other explicitly selected test endpoint |
| Share mode | Shared; exclusive if supported |
| Buffer timing | Event-driven; polling, where exposed by the crate |
| Raw properties | Off; requested on shared mode if supported |
| Signal | Left-only; right-only; stereo-distinct; silence; impulse |
| Lifecycle | Open/start/write/drain/stop/close; stop/flush/restart; repeated open/close |
| Failure/recovery | Unsupported format; unavailable device; endpoint change/removal where safely testable; cancellation/timeout |

Do not force invalid combinations. Mark them unsupported with the actual error rather than silently substituting a different mode.

## Diagnostics contract

Each run should emit a structured record containing:
- POC revision and crate version.
- OS/build and selected endpoint identity.
- Requested share mode, timing mode, raw-property request/result.
- Requested and actual stream format, channels, buffer frames and timing details where the API exposes them.
- Start/write/stop/flush/drain/close result and duration.
- Underrun/no-progress counts and native HRESULT/error codes when available.
- Signal identifier and duration.

Never emit raw media URLs, headers, cookies, tokens, credentials or arbitrary process command lines. The POC has no need for such values.

Do not label a value as a hardware/DAC capability when it is only a requested stream format or Windows mix format. Record 'not exposed' when the API does not report a value.

## Pass criteria

The POC passes its first gate only when:
1. It builds with the pinned toolchain and dependency version.
2. It can enumerate and select an endpoint without silently changing endpoints.
3. It opens and closes shared mode reliably.
4. It opens exclusive mode only where the endpoint accepts the requested format.
5. It reports actual stream format/buffer information when exposed, and labels unknown values honestly.
6. Generated left/right/stereo signals have the intended interleaved sample layout by unit test and are audibly routed to the expected physical channels.
7. Stop/flush/restart does not hang or emit stale signal data.
8. Failures in initialization, buffer acquisition/write, drain or shutdown remain visible and are not reclassified as success.
9. Repeated lifecycle tests and a 30-minute run complete without a hang, persistent silence, or unbounded memory growth.
10. The same key tests are repeated on the built-in output and external USB DAC when available.
11. The test report records the exact endpoint, mode, format, crate version, OS build and outcome.

The WhatsApp screen-share comparison is a separate compatibility observation, not a criterion for the basic WASAPI POC to be declared correct. Capture and local output must be compared under a documented setup.

## Stop conditions

- Rust stable/MSVC and the x86_64-pc-windows-msvc target are installed. A workspace-shell check on 2026-10-16 confirmed `rustc` and `cargo` resolve by name and run successfully. If the toolchain is later absent, do not install without explicit approval.
- If the candidate crate lacks a required operation, record the gap and compare alternatives before writing native fallback code.
- If a test hangs, preserve logs and stop; do not repeatedly run unbounded tests.
- Do not change Windows system volume, default device, enhancements, or global audio settings automatically.
- Do not claim bit-perfect output from this POC.

## Reference documentation

- https://docs.rs/wasapi/latest/wasapi/
- https://docs.rs/wasapi/latest/wasapi/struct.AudioClient.html
- https://docs.rs/wasapi/latest/wasapi/enum.StreamMode.html
- https://docs.rs/wasapi/latest/wasapi/struct.AudioClientProperties.html
- https://github.com/HEnquist/wasapi-rs

## FLAC-specific acceptance addendum

- [x] Decode the generated stereo 24-bit/192 kHz FLAC through Symphonia without resampling; verify 384000 frames, distinct channels, packed 6-byte stereo frames, and STREAMINFO MD5.
- [x] Decode stereo S16/44.1 kHz (4410 frames) and S24/44.1 kHz (4410), 48 kHz (4800), 96 kHz (9600), and 192 kHz (384000) fixtures; verify source rate/width, packed frame size, stereo samples, and STREAMINFO MD5.
- Preserve 24-bit samples as packed S24 PCM and retain 192000 Hz for 24/192 files.
- [x] Realtek accepted the exact 192000 Hz / packed 24-bit integer / stereo format, initialized an event-driven exclusive stream with a 1920-frame buffer, and completed the full-buffer write/playback run with zero decoder-starvation observations. Physical audibility and digital bit-perfect verification remain pending.
- Use a bounded producer/consumer queue; decoder/file I/O stays off the WASAPI output loop.
- [x] Exclusive event-driven mode requires exactly one full endpoint-buffer packet per event. Gather decoded frames across chunk boundaries, write one full packet, and wait one packet duration at end-of-stream; `GetCurrentPadding` is not useful for draining this mode.
- Symphonia 0.6.1 and its Cargo dependencies are fetched and locked. `cargo check --locked` passes; `cargo test --locked` passes 26 tests. All three regular fixture STREAMINFO MD5 checks pass. The 5 ms / 24-bit / 192 kHz fixture also decodes and completes Realtek playback with the final event-buffer tail zero-filled; a truncated FLAC fixture is rejected with a surfaced decoder error. Decoder-worker cancellation, mono-layout rejection without conversion, and two consecutive short-file playback starts/stops also pass. Exact-format Realtek playback also completes for S16/44.1 kHz and packed S24/44.1, 48, and 96 kHz. The 44.1 kHz path handles `AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED` by retrying with the aligned buffer duration and a fresh audio client. A genuine 32-bit FLAC fixture remains outstanding.
