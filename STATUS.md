# LiveTheMusic — Current Status

**Last updated:** 2026-10-16 (native FLAC playback implementation started)
**Overall status:** The earlier WASAPI diagnostic and short lifecycle smoke test passed on Realtek. A native FLAC decoder/output path has now been added to the source, using Symphonia provisionally and a bounded decoder-worker queue. It requests exact-format WASAPI exclusive output to preserve the FLAC sample rate and integer sample depth. The new FLAC code is **not yet compiled or hardware-tested** because Symphonia is not cached and no dependency fetch has been authorized.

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
- [x] The earlier POC passed `cargo check --locked`, `cargo fmt -- --check`, and 14 unit tests before the FLAC integration edits.
- [x] The prior WAV fixture played through the shared 48 kHz float32 stream at the API level. This was diagnostic-only and is not the product playback design.
- [x] Added Symphonia 0.6.1 as a provisional dependency and created a native FLAC decode worker that queues typed S16/S24/S32 packets.
- [x] Added an exact-format WASAPI exclusive playback path with no app-side resampling, downmixing, or bit-depth conversion, plus padding-based drain logic.
- [x] Reviewed all 11 Markdown files under `desktop-next/` before starting this milestone and updated the audio/decoder documents to reflect the FLAC-first requirement.

## Current audio design

- Decode FLAC in a worker thread and pass bounded PCM packets to the output thread.
- Preserve source sample rate and integer PCM depth. Stereo 24-bit / 192 kHz should request packed 24-bit integer PCM at 192000 Hz.
- Negotiate the exact format in WASAPI exclusive mode. If the endpoint refuses it, fail clearly; do not silently fall back to 48 kHz shared-mode float.
- Do not change system volume. Do not claim bit-perfect output until a suitable digital comparison validates the end-to-end path.
- Symphonia's API/decoder behavior, FLAC fixture handling, packed S24 bytes, exact WASAPI initialization, and actual audio output remain unverified.

## Environment and dependency status

- Rust/Cargo 1.99.1, stable MSVC toolchain, and x86_64-pc-windows-msvc target are available.
- `wasapi 0.26.0` and its dependencies were fetched previously after explicit authorization.
- `cargo check --offline` now stops at `no matching package named symphonia found`; Symphonia is not cached.
- No online dependency fetch has been attempted for Symphonia. Request explicit authorization before fetching it and its transitive dependencies.
- The previous Windows format probe reported Realtek exclusive-mode PCM support at 24-bit / 192 kHz, but this is only capability-probe evidence, not proof that the Rust stream initializes or outputs bit-perfect audio.
- The USB DAC did not appear in the last endpoint enumeration and remains untested.

## Next steps

1. Obtain authorization to fetch Symphonia and its transitive Cargo dependencies.
2. Run formatting/build checks and resolve API/type errors.
3. Generate a synthetic stereo 24-bit / 192 kHz FLAC fixture with distinct left/right test tones; do not use copyrighted music as a fixture.
4. Verify the decoder preserves sample count, sample rate, channel order, bit depth, and packed S24 sample values.
5. Run exact-format WASAPI exclusive playback on Realtek and verify the actual initialization/output; do not infer success from a format probe.
6. Test short files, malformed/truncated FLAC, decoder errors, buffer starvation, stop/worker cancellation, and padding-based end-of-stream drain.
7. Repeat on the USB DAC when available, then continue the POC acceptance matrix. Do not scaffold the full UI until the audio POC is substantially validated.

## Safety and Git

- Work only under `desktop-next/`; the existing application remains untouched.
- Use MCP read/search/write operations for source changes. Use Git checkpoints for meaningful tested milestones; do not create routine backup copies.
- The nested `desktop-next/` repository was clean before this FLAC work began. Do not operate on the parent repository's unrelated changes.
