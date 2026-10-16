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

All of this is under `desktop-next/audio-poc/`.

### CLI

Run from `desktop-next/audio-poc/`:

```powershell
cargo run --locked -- list
cargo run --locked -- play "Realtek"
cargo run --locked -- lifecycle "Realtek"
cargo run --locked -- flac "path\to\track.flac" "Realtek"
cargo run --locked -- flac-lifecycle "path\to\track.flac" "Realtek"
cargo fmt -- --check
cargo check --locked
cargo test --locked
```

- `list`: enumerate active output devices.
- `play`: shared-mode 48 kHz stereo float32 diagnostic sequence (left-only 440 Hz, right-only 880 Hz, both, silence, low-level impulse).
- `lifecycle`: exercises shared-mode pause/resume without reset, then stop/reset/restart.
- `flac`: decode FLAC natively and request the exact source sample rate and integer PCM depth through WASAPI exclusive event-driven output.
- `flac-lifecycle`: runs FLAC playback and additionally exercises one pause/resume transition.

Use a short synthetic fixture for lifecycle checks. The 2-second 192 kHz fixture is useful for full-format playback; the 5 ms fixture is useful for quick starts/stops.

### Decoder and audio output

- Native FLAC decoder: **Symphonia 0.6.1**, locked in Cargo.lock; no FFmpeg subprocess in the FLAC runtime path.
- The decoder runs on a worker thread and sends PCM over a bounded queue.
- Runtime playback currently accepts stereo integer S16/S24 only. S32 packing helpers remain unit-tested, but 32-bit stereo FLAC is deliberately rejected before decode: Symphonia 0.6.1 has a confirmed 33-bit stereo side-channel bug that can panic in debug builds or corrupt audio in release builds. Re-enable S32 only after the decoder is patched and regression-tested.
- Symphonia's FLAC decoder emits left-aligned S32 samples for sub-32-bit source data. The code checks the unused low bits, then repacks source S16/S24 values into little-endian bytes without float conversion or rounding.
- Decoder MD5 verification is enabled. Invalid STREAMINFO MD5 is rejected, and truncated input produces a decoder error.
- Output requests exact-format WASAPI exclusive, event-driven PCM. There is no shared-mode fallback or app-side resampling/downmix/bit-depth conversion in this path.
- Exclusive event-driven writes must submit a **complete endpoint buffer**. The player gathers decoded frames across decoder chunks and writes one full packet per event. At EOF, it fills only the unused tail of the final packet with zeroes.
- Realtek may return `AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED` for some 44.1 kHz streams. The implementation obtains the aligned frame count, releases the failed audio client, computes an aligned period, creates a fresh client, and retries.
- The final queued packet is drained by waiting its known duration. Do not replace this with a `GetCurrentPadding`-based drain for exclusive event mode.

### Useful source files

- `audio-poc/src/main.rs` — CLI dispatch, device selection, shared-mode diagnostic and lifecycle test.
- `audio-poc/src/signal.rs` — generated diagnostic PCM and signal unit tests.
- `audio-poc/src/flac.rs` — FLAC probing/decoding, bounded worker, source-format validation, PCM packing, MD5 checks and decoder tests.
- `audio-poc/src/flac_playback.rs` — exact-format exclusive WASAPI initialization, aligned-buffer retry, full-buffer event writes, EOF drain and FLAC lifecycle path.
- `audio-poc/src/wav.rs` — retained legacy WAV parser/resampling tests and diagnostic history. **Not the intended product playback path.** It currently emits an unused-method warning in tests; do not spend time cleaning it up unless it is relevant to a task.
- `audio-poc/test-assets/` — synthetic FLAC fixtures for format, sample-rate, short-file, stereo and malformed-input tests.

## 4. Verified results as of this snapshot

Latest implementation commit: `07e9588 Guard-unsafe-32-bit-stereo-FLAC-decoding`. The working tree was clean immediately after that commit.

- `cargo fmt -- --check`: passed.
- `cargo test --locked`: **33 passed, 0 failed**.
- `cargo check --locked`: passed after the 32-bit FLAC guard.
- The test suite covers diagnostic signal generation, retained WAV parser tests, S16/S24 decoding and packing, S32 packing helpers, source-rate/frame/channel expectations, STREAMINFO MD5 success and mismatch, truncated FLAC, mono rejection, bounded-worker cancellation, the S32 safety guard, and WASAPI aligned-duration calculations.
- Synthetic FLAC fixtures cover S16/44.1 kHz and S24 at 44.1, 48, 88.2, 96, 176.4 and 192 kHz, plus a short 5 ms S24/192 kHz fixture. A genuine stereo S32/48 kHz FLAC fixture now exists (`test-assets/stereo-48k-s32.flac`, SHA-256 `2B8380DB378C5311D4299A3CAFD077433EB7BBEE357832A5C8EA5F7F2BEA116B`); its metadata was verified as 32-bit, but runtime decoding is intentionally rejected until the Symphonia bug is fixed.
- Exact-format playback commands have completed on `Speakers (Realtek(R) Audio)` for S16/44.1 kHz and S24/44.1, 48, 96 and 192 kHz, without observed decoder starvation. The 44.1 kHz formats use the aligned-buffer retry. (Do not infer hardware playback was tested at 88.2/176.4 kHz just because decoder tests cover those rates.)
- A 5 ms S24/192 kHz fixture has completed playback repeatedly, including two consecutive short-file sessions. The 2-second S24/192 kHz fixture also passed `flac-lifecycle`: pause/resume completed, all 384,000 source frames were queued, and no decoder-starvation observations were recorded. The 5 ms fixture is too short to trigger the pause/resume transition.
- The shared-mode diagnostic's left/right routing was previously confirmed audible by the user on Realtek. That confirmation is **not** the same as confirming that the new FLAC playback is physically audible.
- The new FLAC output has **not** been digitally compared end-to-end. Do not claim bit-perfect output.
- The USB DAC endpoint (AB13X) was not available in the latest endpoint enumeration and remains untested.
- A genuine 32-bit stereo fixture initially reproduced a Symphonia 0.6.1 decoder panic (`bit_width <= u32::BITS`) with a stereo side-channel frame. The current runtime guard rejects all 32-bit stereo FLAC before invoking that decoder, and a regression test verifies the actionable error instead of a worker panic. Upstream investigation: Symphonia issue #585 / PR #587; verify current upstream status before selecting an authorized dependency update or patch.
- Test output includes a non-fatal warning that `WavFile::source_sample_rate` is unused.

## 5. Git history and working protocol

Recent relevant commits include:

- `ad663d8` — Test pause and resume during native FLAC playback
- `a24163d` — Exercise WASAPI pause and resume lifecycle
- `0d597bc` — Reject FLAC streams with invalid MD5
- `46a81d7` — Test high-rate FLAC playback formats
- `2a43f21` — Test exact FLAC PCM packing
- `04b5e38` — Expand FLAC source-format coverage
- `31eaa58` — Retry unaligned exclusive WASAPI buffers
- `3bc64ce` — Reject unsupported mono FLAC input

For a meaningful implementation change:
1. Check `git status --short --branch` first.
2. Read the relevant source and, only if useful, the specific reference documents listed below.
3. Make the smallest focused change using MCP file writes.
4. Run `cargo fmt -- --check`, `cargo check --locked`, `cargo test --locked`, and `git diff --check` as appropriate.
5. Run a targeted device test only when it is safe and useful. Never raise system volume or claim physical audibility without user confirmation.
6. Stage only intended files and make a clear, human-readable Git commit for a meaningful tested milestone. Do not commit every tiny intermediate edit.

## 6. What to do next

Priority order:

1. **Resolve the Symphonia 0.6.1 32-bit stereo side-channel bug.** Keep the explicit S32 rejection in place until an authorized dependency update or patch fixes the 33-bit side-channel path. Add regression coverage for decorrelated 32-bit stereo frames and compare decoded samples against FFmpeg before restoring S32 playback.
2. **Confirm the new FLAC path is physically audible on Realtek**, including the expected left 440 Hz / right 880 Hz routing. Successful WASAPI writes are not proof of physical audibility.
3. Extend lifecycle validation beyond the successful 2-second pause/resume test: rapid transitions, stop/reset/restart, cancellation races, device removal/recovery, and longer-duration playback.
4. Test unsupported endpoint formats and decoder-starvation/error paths; repeat on the USB DAC (AB13X) when available.
5. Define a suitable end-to-end digital comparison method before making any bit-perfect claim.
6. Once the audio POC is solid, return to the native Rust extraction pipeline and then the Tauri/React shell according to the agreed plan.

Do not jump to a full UI or extraction implementation just because it is planned; keep the audio milestone evidence-based.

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