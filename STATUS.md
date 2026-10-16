# LiveTheMusic — Current Status

**Last updated:** 2026-10-17 (source-format FLAC playback passes at 44.1, 96 and 192 kHz on Realtek)
**Overall status:** The earlier WASAPI diagnostic and short lifecycle smoke test passed on Realtek. Symphonia 0.6.1 and its dependencies are fetched and locked. The native FLAC decoder/output path compiles, and all 26 tests pass, covering S16/44.1 kHz, S24/44.1 kHz, S24/48 kHz, S24/96 kHz, S24/192 kHz, short-file handling, truncated-file errors, mono-layout rejection, decoder-worker cancellation, and aligned-buffer duration calculations. Exact-format Realtek exclusive initialization, full-buffer writes, and playback-command completion now pass; physical audibility and digital bit-perfect verification remain pending.

## Current objective

Build a separate Windows-first LiveTheMusic desktop player with Tauri 2 + React + TypeScript and a Rust application, extraction, decoder, and audio core. The existing desktop remains a read-only behavioral reference. Prioritize lossless FLAC playback, including stereo 24-bit / 192 kHz, before starting the full UI.

## Planning documents reviewed for this milestone

- `README.md` — project direction and isolation rules.
- `PLAN.md` and `TODO.md` — audio POC exit criteria and decoder pipeline tasks.
- `ARCHITECTURE.md` — source/decode/processing/device format separation and bounded queue boundaries.
- `DECISIONS.md` — ADR-010 bit-perfect claims, ADR-013 WASAPI candidate, ADR-015 error visibility, ADR-019 FLAC/source-format-first output.
- `TESTING.md` — device/format negotiation, lifecycle, digital verification and high-resolution acceptance.
- `FEATURE_INVENTORY.md` — existing app behavior and historical audio issues used only as regression context.
- `TECH_RESEARCH.md` — WASAPI API and Symphonia candidate research.
- `AUDIO_POC_SPEC.md` — standalone POC scope and pass criteria.
- `audio-poc/README.md` — command interface, prior test results and limitations.

## Completed and previously verified

- [x] Created the isolated `desktop-next/` project and reviewed the existing app read-only.
- [x] Created the standalone Rust/WASAPI POC and pinned `wasapi 0.26.0`.
- [x] The WASAPI diagnostic passed on `Speakers (Realtek(R) Audio)`; the user confirmed the left/right routing.
- [x] The short stop/reset/restart lifecycle smoke test passed on Realtek.
- [x] The earlier POC passed `cargo check --locked`, `cargo fmt -- --check`, and 14 unit tests before FLAC integration.
- [x] The prior WAV fixture played through the shared 48 kHz float32 stream at the API level. This was diagnostic-only and is not the product playback design.
- [x] Added Symphonia 0.6.1 as the native FLAC decoder and created a bounded decode worker. Symphonia's FLAC decoder emits left-aligned S32 samples; source 16/24-bit values are explicitly shifted back and packed as S16/S24 without dropping source precision.
- [x] Added exact-format WASAPI exclusive playback with no app-side resampling, downmixing, or bit-depth conversion. Exclusive event writes use one full endpoint-buffer packet per event, and final drain waits the known duration of the final packet.
- [x] Reviewed all 11 Markdown files under `desktop-next/` before starting this milestone and updated the audio/decoder documents to reflect the FLAC-first requirement.

## Current audio design

- Decode FLAC in a worker thread and pass bounded PCM packets to the output thread.
- Preserve source sample rate and integer PCM depth. Stereo 24-bit / 192 kHz should request packed 24-bit integer PCM at 192000 Hz.
- Negotiate the exact format in WASAPI exclusive mode. If the endpoint refuses it, fail clearly; do not silently fall back to 48 kHz shared-mode float.
- Do not change system volume. Do not claim bit-perfect output until a suitable digital comparison validates the end-to-end path.
- Symphonia's 24-bit/192 kHz fixture decode, frame count, stereo distinction, packed S24 byte count, and STREAMINFO MD5 verification pass. Exact-format WASAPI initialization and full-buffer writes succeed on Realtek for S16/44.1 kHz and packed S24 at 44.1, 48, 96, and 192 kHz. The 44.1 kHz path retries successfully after `AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED`; all three playback runs show zero decoder-starvation observations. Physical audibility and digital bit-perfect verification are not yet confirmed.

## Environment and dependency status

- Rust/Cargo 1.99.1, stable MSVC toolchain, and x86_64-pc-windows-msvc target are available.
- `wasapi 0.26.0` and its dependencies were fetched previously after explicit authorization.
- Symphonia 0.6.1 and its 11 resolved package additions have been fetched; `Cargo.lock` is updated. `cargo check --locked` passes and `cargo test --locked` passes 26 tests.

- The previous Windows format probe reported Realtek exclusive-mode PCM support at 24-bit / 192 kHz, but this is only capability-probe evidence, not proof that the Rust stream initializes or outputs bit-perfect audio.
- The USB DAC did not appear in the last endpoint enumeration and remains untested.

## Next steps

1. Confirm the generated left-440 Hz/right-880 Hz tones are physically audible on the selected Realtek output; record the result without claiming bit-perfect output.
2. Add a genuine 32-bit FLAC fixture from a compatible encoder/source and assert exact packed PCM sample values. The available FFmpeg encoder emitted 24-bit FLAC from S32 input, so that output is not valid 32-bit coverage.
3. Test unsupported bit-depth/device-format behavior, device-loss recovery, and broader buffer-starvation recovery. Mono FLAC rejection, worker cancellation, and two consecutive short-file playback starts/stops now pass.
4. Repeat on the USB DAC when available.
5. Complete the documented audio POC acceptance matrix before scaffolding the full UI.

## Safety and Git

- Work only under `desktop-next/`; the existing application remains untouched.
- Use MCP read/search/write operations for source changes. Use Git checkpoints for meaningful tested milestones; do not create routine backup copies.
- The nested `desktop-next/` repository was clean before this FLAC work began. Do not operate on the parent repository's unrelated changes.
