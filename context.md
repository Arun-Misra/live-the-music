# LiveTheMusic — Codex Context

**Snapshot date:** 2026-10-17  
**Purpose:** Fast handoff for Codex or another coding agent. Read this first; consult the existing project documents only when the task needs more detail.

## 1. Project in one minute

LiveTheMusic is a new, Windows-first desktop music player being built separately from the existing LastWave application. The intended app stack is **Tauri 2 + React + TypeScript for the UI, with a native Rust application/audio/extraction core**. The first engineering priority is reliable, source-format-first local FLAC playback, including stereo 24-bit/192 kHz.

The current code is a **standalone Rust/WASAPI audio proof of concept (POC)**, not the full desktop application. There is not yet a completed Tauri/React product shell or a finished YouTube extraction pipeline.

The old application is a **read-only behavioral reference**. Do not modify it, copy its source wholesale, or introduce Kotlin/JVM as a runtime dependency for the new app.

## 2. Workspace and hard boundaries

- Git project root: `desktop-next/`.
- Rust audio POC: `desktop-next/audio-poc/`.
- The connected Nicer workspace root is the parent `desktop`; therefore Nicer file paths are relative to that root and begin with `desktop-next/`.
- Keep all new implementation files and project changes inside `desktop-next/` unless the user explicitly authorizes otherwise.
- Use the Nicer MCP file read/search/write operations for source and document work. Do not run shell commands just to read file contents.
- Use commands for builds, tests, execution, and Git operations.
- Do not create routine `.bak` backups. Git commits are the checkpoints.
- Inspect Git status before changing anything; stage only the files intended for the change. Avoid destructive Git operations such as reset, clean, broad revert, or unapproved deletion.
- Preserve source-format fidelity: do not silently resample, downmix, remap channels, reduce bit depth, or fall back from exclusive to shared mode.
- Do not change Windows/system volume from the app.
- Do not claim “bit-perfect” output from format negotiation or successful playback alone.
- Do not fetch/install dependencies or access the network unless the user authorizes it. Symphonia 0.6.1 and its Cargo dependencies have already been fetched and locked with authorization.
- The user has explicitly requested that existing Markdown planning documents be treated as **reference material**, not rewritten on every task. Read the relevant document when confused or when the work depends on its details; do not spend time updating multiple docs for routine implementation. Update docs only when asked or when a substantial decision/state change makes a reference materially misleading. This `context.md` is the requested handoff file.

## 3. Current implementation

All implementation described here is under desktop-next/audio-poc/.

### CLI

Run from desktop-next/audio-poc/:

    cargo run --locked -- list
    cargo run --locked -- play "Realtek"
    cargo run --locked -- lifecycle "Realtek"
    cargo run --locked -- flac "path\to\track.flac" "Realtek"
    cargo run --locked -- flac-lifecycle "path\to\track.flac" "Realtek"
    cargo run --locked -- decode-check "path\to\track.m4a"
    cargo run --locked -- media "path\to\track.m4a" "Realtek"
    cargo run --locked -- media-lifecycle "path\to\track.ogg" "Realtek"
    cargo run --locked -- media-stress "path\to\track.ogg" "Realtek" 3
    cargo fmt -- --check
    cargo check --locked
    cargo test --locked

- list: enumerate active output devices.
- play: shared-mode 48 kHz stereo float32 diagnostic sequence (left-only 440 Hz, right-only 880 Hz, both, silence, low-level impulse).
- lifecycle: shared-mode pause/resume without reset, then stop/reset/restart.
- flac: native FLAC decode and exact source sample-rate/integer-depth WASAPI exclusive event-driven output.
- flac-lifecycle: FLAC playback plus one pause/resume transition.
- decode-check: decode a supported local media file and report source metadata, decoded PCM format, frames and packets without opening an output device.
- media: generic Symphonia decode pipeline plus stereo AAC/Opus decoded-PCM playback through exclusive WASAPI.
- media-lifecycle: media playback plus one pause/resume transition.
- media-stress: repeats complete media output sessions, default 3 iterations, permitted range 1–10. It is useful for repeated start/stop and endpoint reinitialization checks.

### Decoder and audio output

- Common decoder foundation: Symphonia 0.6.1, with AAC, ALAC, FLAC, MP3, MP4, Ogg and Vorbis features enabled, plus the symphonia-adapter-libopus adapter. E-AC-3 is not enabled; keep an adapter boundary for future support.
- media_decoder.rs runs decoding on a worker thread and emits source metadata plus interleaved PCM chunks over a bounded queue. It validates chunk sizes, tracks frame/packet counts, verifies FLAC STREAMINFO MD5, and reports cancellation/errors through the message channel.
- The generic decoder deliberately rejects stereo 32-bit FLAC before calling Symphonia. Symphonia 0.6.1 has a confirmed 33-bit stereo side-channel bug that can panic in debug builds or corrupt output in release builds. Keep this guard until an authorized dependency update or patch is fixed and regression-tested.
- AAC-LC in MP4 and Opus in Ogg decode to F32 PCM. Tests assert their sample rates, frame counts, nonzero left/right channels and non-identical channel samples.
- The source-format-preserving FLAC path supports stereo integer S16/S24. Symphonia emits left-aligned S32 for sub-32-bit FLAC; the code checks unused low bits and repacks S16/S24 without float conversion or rounding.
- FLAC output requests exact source sample rate, integer depth and channel count through WASAPI exclusive event-driven output. No shared-mode fallback, resampling, downmix, channel remapping or bit-depth conversion is performed on this path.
- Generic AAC/Opus playback prefers exact float32 exclusive output. On the current Realtek endpoint, WASAPI rejects exclusive float32 with 0x88890008; the app explicitly converts decoded F32 to packed signed S24 at the same sample rate and channel count. It does not fall back to shared mode or resample. The conversion sanitizes non-finite values, clamps and rounds; no dither is currently applied. This is decoded output from lossy formats, not source-bit-perfect audio.
- The media output negotiation only attempts the S24 fallback for a reported alternative format or the explicit unsupported-format HRESULT. Unexpected format-probe errors now fail rather than silently switching representation.
- Both playback paths use exclusive event-driven writes of complete endpoint buffers, collecting decoded frames across chunks and zero-filling the unused tail of the final buffer. The final packet is drained for its known duration.
- Realtek may return AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED for some 44.1 kHz streams. The implementation obtains the aligned frame count, releases the failed client, computes an aligned period, creates a fresh client and retries.

### Useful source files

- audio-poc/src/main.rs — CLI dispatch, device selection, shared-mode diagnostic and lifecycle tests.
- audio-poc/src/signal.rs — generated diagnostic PCM and signal unit tests.
- audio-poc/src/flac.rs — FLAC probing/decoding, bounded worker, source-format validation, PCM packing, MD5 checks and decoder tests.
- audio-poc/src/codec_registry.rs — one Symphonia registry, including the Opus adapter.
- audio-poc/src/decoder_check.rs — command-line decoder-only validation.
- audio-poc/src/media_decoder.rs — generic bounded decoded-PCM chunk pipeline and AAC/Opus/FLAC regression tests.
- audio-poc/src/flac_playback.rs — exact-format FLAC WASAPI output, aligned-buffer retry and shared exclusive-format negotiation helpers.
- audio-poc/src/media_playback.rs — generic stereo F32 PCM output, explicit S24 fallback conversion, pause/resume and output lifecycle.
- audio-poc/src/wav.rs — retained legacy WAV parser/resampling tests; not the intended product playback path. Its unused-method test warning is pre-existing and not a current priority.
- audio-poc/test-assets/ — FLAC format fixtures and short AAC/Opus fixtures.

## 4. Verified results

Snapshot date: 2026-10-17. The last committed implementation before the current stress-validation milestone was 1535e0d Verify decoded stereo channel separation. Check Git status before relying on the working-tree state.

Validation for the current stress-validation milestone:
- cargo fmt -- --check: passed.
- cargo check --locked: passed.
- cargo test --locked: 39 passed, 0 failed.
- git diff --check: passed.
- The only test-build warning is the existing unused WavFile::source_sample_rate method.

Hardware checks on Speakers (Realtek(R) Audio):
- Exact-format FLAC playback has completed for S16/44.1 kHz and S24/44.1, 48, 96 and 192 kHz. Do not infer hardware playback at 88.2/176.4 kHz from decoder tests alone.
- The S24/192 kHz FLAC lifecycle test passed after the media output helper was generalized: exact 192 kHz/24-bit/stereo was accepted, pause/resume completed, all 384,000 source frames were queued, STREAMINFO MD5 verification passed and no decoder-starvation observations were recorded.
- AAC-LC/MP4 playback completed at 44.1 kHz stereo, using explicit F32-to-packed-S24 conversion because the endpoint rejects exclusive float32.
- Opus/Ogg playback completed at 48 kHz stereo with the same explicit output conversion.
- The media-lifecycle Opus test completed pause/resume, queued all 48,000 decoded frames and observed zero decoder starvation.
- The media-stress command passed three consecutive AAC sessions and three consecutive Opus sessions on Realtek, with clean endpoint initialization/shutdown and zero observed decoder starvation in each run.
- Float32-to-S24 fallback is now limited to a reported alternative format or the explicit unsupported-format HRESULT; unexpected format-probe errors fail instead of triggering a representation change.
- Decoder unit tests assert left and right channels both contain signal and are not identical for AAC and Opus fixtures. This is a PCM-data check, not physical speaker-routing confirmation.
- The shared-mode diagnostic's left/right routing was previously confirmed audible by the user on Realtek. That does not independently confirm that the new FLAC/AAC/Opus output is physically audible.
- The USB DAC endpoint (AB13X) was not available in the last endpoint enumeration and remains untested.
- No end-to-end digital loopback comparison has been completed. Do not claim bit-perfect output.

Known decoder limitation:
- A genuine stereo S32/48 kHz FLAC fixture reproduced a Symphonia 0.6.1 decoder panic (bit_width <= u32::BITS) with a stereo side-channel frame. The current generic and FLAC-specific paths reject this input before decoding. Upstream investigation previously identified Symphonia issue #585 / PR #587; verify status only when external research/dependency access is authorized.

## 5. Git history and working protocol

Recent implementation commits in desktop-next/audio-poc/:

- 1535e0d — Verify decoded stereo channel separation
- 72715fb — Add exclusive AAC and Opus playback
- 31ee69f — Stream generic decoded PCM chunks
- 051c1b6 — Test AAC and Opus decoding
- ce2c9b9 — Add a general Symphonia decode check
- 81860d6 — Register Symphonia Opus decoder
- d451912 — Enable Symphonia codec support
- 5f0e343 — Guard unsafe 32 bit stereo FLAC decoding

For a meaningful implementation change:
1. Check git status --short --branch first.
2. Read relevant source and, only if useful, the specific reference documents listed below.
3. Make the smallest focused change using MCP file writes.
4. Run cargo fmt -- --check, cargo check --locked, cargo test --locked and git diff --check as appropriate.
5. Run targeted device tests only when safe and useful. Never raise system volume or claim physical audibility without user confirmation.
6. Stage only intended files and commit a meaningful tested milestone. Commit messages should be natural, use double quotes in the Git command, and avoid dashes/underscores in subjects. Do not commit every tiny intermediate edit.
7. Do not touch unrelated parent-repository changes, modify the old app, fetch/install dependencies, or use destructive Git commands without explicit authorization.

## 6. What to do next

Priority order:

1. Continue lifecycle stress work for AAC/Opus: repeated session starts/stops, cancellation, decoder errors and longer fixtures. Confirm the new stress command has clean completion and that its changes are committed.
2. Keep the Symphonia 0.6.1 stereo S32 FLAC guard. Resolve the 33-bit side-channel bug only after authorized upstream/dependency research or a local patch, and add decorrelated S32 stereo regression coverage plus FFmpeg sample comparison before restoring S32.
3. Confirm physical output and left/right routing for the new FLAC and generic media paths on Realtek. Successful WASAPI writes and decoded PCM assertions are not proof of physical audibility.
4. Test unsupported endpoint formats, decoder starvation/error paths, device removal/recovery and longer-duration playback. Repeat on the USB DAC (AB13X) when available.
5. Define a suitable end-to-end digital comparison method before making any bit-perfect claim.
6. Once the audio POC is solid, return to the native Rust extraction pipeline and then the Tauri/React shell according to the agreed plan.

Do not jump to the full UI or extraction implementation just because it is planned; keep the audio milestone evidence-based.

## 7. Reference document map

Read `context.md` first. These are the existing reference documents; do not routinely rewrite them.

| Document | Use it for |
|---|---|
| `README.md` | Project overview, hard constraints and current high-level state. Some counts/status may lag this context snapshot. |
| `PLAN.md` | Full phased delivery plan, target architecture and definition of done. |
| `TODO.md` | Detailed task board and unresolved implementation/feature questions. Useful for broader roadmap; individual entries may be stale. |
| `ARCHITECTURE.md` | Component boundaries, playback flow, state model, security and audio-format semantics. |
| `DECISIONS.md` | Architecture Decision Records (ADRs), accepted/provisional choices and why alternatives were rejected. |
| `TESTING.md` | Broader acceptance strategy and test expectations. |
| `FEATURE_INVENTORY.md` | Audit of existing app features and behaviors to preserve, defer or redesign. |
| `TECH_RESEARCH.md` | Research notes and technical evidence for dependencies, WASAPI and extraction choices. |
| `AUDIO_POC_SPEC.md` | Audio proof-of-concept requirements and acceptance gates. |
| `STATUS.md` | Historical progress snapshot. It can lag current code/test results; verify against the code and fresh commands. |
| `audio-poc/README.md` | POC-specific CLI usage, fixtures, tested behavior and remaining audio checks. |

### Which sources are authoritative?

- **Current implementation:** source files under `audio-poc/src/`.
- **Current test truth:** most recent run of `cargo test --locked`.
- **Current formatting/build truth:** latest `cargo fmt -- --check` and `cargo check --locked`.
- **Current worktree truth:** `git status --short --branch`.
- **Why a decision was made:** `DECISIONS.md` and `ARCHITECTURE.md`.
- **Long-term roadmap and existing-app behavior:** `PLAN.md`, `TODO.md`, `FEATURE_INVENTORY.md`, and `TECH_RESEARCH.md`.
- If a reference document conflicts with current code or a fresh test, inspect the source and reproduce the behavior; do not blindly assume an old status count is current.