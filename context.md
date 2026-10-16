# LiveTheMusic — Codex Context

**Snapshot date:** 2026-10-17  
**Purpose:** Fast handoff for Codex or another coding agent. Read this first; consult the project documents only when a task needs more detail.

## 1. Project in one minute

LiveTheMusic is a new Windows-first desktop music player built separately from the existing LastWave application. Intended stack: **Tauri 2 + React + TypeScript UI, native Rust core**. The current implementation is a standalone Rust/WASAPI audio POC, not the full app. The product UI and native YouTube extraction pipeline are not built yet.

The audio POC currently supports native FLAC playback and generic Symphonia AAC/Opus decode-to-output experiments. The immediate goal remains reliable audio and lifecycle behavior before starting the full UI.

## 2. Workspace and hard boundaries

- Git project root: `desktop-next/`.
- Rust audio POC: `desktop-next/audio-poc/`.
- Nicer workspace paths are relative to the parent `desktop` workspace, so paths start with `desktop-next/`.
- Keep implementation inside `desktop-next/`; the original app is a read-only behavioral reference.
- Use Nicer MCP file read/search/write tools for source and document work. Do not run shell commands just to read file contents.
- Commands are appropriate for builds, tests, execution, and Git operations.
- Do not create routine `.bak` backups. Git commits are the checkpoints.
- Inspect Git status before changes, stage only intended files, and preserve unrelated parent-repository changes. Avoid destructive Git operations.
- Do not fetch/install dependencies or access the network unless explicitly authorized. Symphonia 0.6.1 and its Cargo dependencies have already been fetched and locked with authorization.
- Treat existing Markdown roadmap files as reference material; do not rewrite them for routine implementation. Update `context.md` when the user asks or when the handoff state materially changes.
- Preserve source format: no silent resampling, downmix, channel remapping, bit-depth reduction, or shared-mode fallback on the FLAC source-native path.
- Do not change Windows/system volume.
- Do not claim bit-perfect output without end-to-end digital comparison.
- The user explicitly said not to spend time on the Symphonia 32-bit stereo FLAC bug right now. Keep the existing S32 stereo guard and leave 32-bit FLAC deferred.

## 3. Current implementation

All code described below is under `desktop-next/audio-poc/`.

### CLI commands

Run from `desktop-next/audio-poc/`:

```powershell
cargo run --locked -- list
cargo run --locked -- probe "Realtek"
cargo run --locked -- play "Realtek"
cargo run --locked -- lifecycle "Realtek"
cargo run --locked -- flac "path\\to\\track.flac" "Realtek"
cargo run --locked -- flac-lifecycle "path\\to\\track.flac" "Realtek"
cargo run --locked -- flac-stress "path\\to\\track.flac" "Realtek" 3
cargo run --locked -- flac-soak "path\\to\\track.flac" "Realtek" 30
cargo run --locked -- flac-continuous-soak "test-assets\\stereo-192k-s24.flac" "Realtek" 1
cargo run --locked -- decode-check "path\\to\\track.m4a"
cargo run --locked -- media "path\\to\\track.m4a" "Realtek"
cargo run --locked -- media-lifecycle "path\\to\\track.ogg" "Realtek"
cargo run --locked -- media-stress "path\\to\\track.ogg" "Realtek" 3
cargo fmt -- --check
cargo check --locked
cargo test --locked
```

- `list`: enumerate active render endpoints and the default.
- `probe`: test exclusive S16/S24 stereo format candidates; probe success is not stream initialization.
- `play`: shared-mode 48 kHz stereo float32 diagnostic sequence (left-only, right-only, both, silence, impulse).
- `lifecycle`: shared-mode lifecycle/pause/resume diagnostic.
- `flac`: source-format-first FLAC decode and exact-format exclusive event-driven WASAPI output.
- `flac-lifecycle`: FLAC playback plus pause/resume.
- `flac-stress`: repeats full FLAC sessions with pause/resume, 1–10 iterations.
- `flac-soak`: repeats full FLAC sessions for 1–30 minutes, reopening the output stream each time. This is a **repeated-session soak**, not a continuous-stream soak.
- `flac-continuous-soak`: decodes a FLAC fixture once, verifies its STREAMINFO MD5 when available, caps cached decoded PCM at 64 MiB, then loops the decoded chunks through one continuously open exclusive WASAPI stream for 1–30 minutes (default 1). This validates continuous output-client stability; because decoding is completed before playback, it does not measure concurrent decoder throughput. Hardware soak has not yet been run.
- `decode-check`: decode supported media and report metadata without opening an output device.
- `media`: generic Symphonia stereo PCM playback for supported AAC/Opus inputs, preferring F32 exclusive output and explicitly converting F32 to packed S24 only when the endpoint rejects F32.
- `media-lifecycle` and `media-stress`: lifecycle and repeated-session checks for generic media.

### Decoder and output behavior

- Symphonia 0.6.1 registry supports AAC, ALAC, FLAC, MP3, MP4, Ogg, Vorbis; Opus adapter is included. E-AC-3 is not enabled.
- Decoder/file I/O runs on worker threads and PCM uses bounded channels.
- FLAC source-native path supports stereo S16/S24. Symphonia's decoder output is validated and packed without float conversion. Stereo S32 FLAC is deliberately rejected because of the confirmed upstream decoder bug.
- Exact FLAC output uses WASAPI exclusive event-driven mode. It refuses format substitution, resampling, downmix, remapping, or implicit bit-depth conversion.
- WASAPI exclusive event writes submit one complete endpoint buffer per event, gathering decoded frames across chunks and zero-filling only a final partial buffer. Final queued audio is drained for its known duration.
- Realtek can return `AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED`; code obtains the aligned frame count, releases the failed client, and retries using a fresh client and aligned duration.
- On the tested Realtek endpoint, exclusive F32 is rejected with HRESULT `0x88890008`. AAC/Opus playback explicitly converts decoded F32 to packed S24 at the same sample rate and channel count; it does not silently resample or fall back to shared mode.
- Structured JSON-lines diagnostics include command errors, playback completion/failure, cancellation/failure stage, native HRESULT when recognizable, and cleanup failures. Session-level starvation observations are reported; detailed device-change notifications and full buffer-error counters still need work.
- Windows Ctrl+C/Ctrl+Break is intercepted into a cancellation flag. Both FLAC and generic media metadata waits and prebuffer/decoder-chunk waits now poll cancellation at intervals of at most 25 ms, while preserving the original overall timeout. Render loops also check cancellation after event waits. This improves responsiveness during startup, but hardware Ctrl+C cleanup and all race paths still need manual validation.

### Useful source files

- `audio-poc/src/main.rs`: CLI, endpoint selection, commands, Ctrl+C handler.
- `audio-poc/src/flac.rs`: bounded FLAC decoder worker, PCM packing, MD5 verification.
- `audio-poc/src/flac_playback.rs`: exact-format FLAC output, event-buffer handling, aligned-buffer retry, lifecycle tests.
- `audio-poc/src/codec_registry.rs`: Symphonia registry and Opus adapter.
- `audio-poc/src/media_decoder.rs`: generic bounded decoded-PCM pipeline.
- `audio-poc/src/media_playback.rs`: generic AAC/Opus output and explicit F32-to-S24 fallback.
- `audio-poc/src/decoder_check.rs`: decode-only CLI validation.
- `audio-poc/src/diagnostics.rs`: error categories and JSON-lines events.
- `audio-poc/src/signal.rs`: generated diagnostic PCM.
- `audio-poc/src/wav.rs`: legacy parser/resampling tests only; not product playback. Its unused-method warning is pre-existing and not a priority.

## 4. Current Git and verification state

Latest known Git status before the continuous-soak implementation commit: changes in `audio-poc/src/flac.rs`, `audio-poc/src/flac_playback.rs`, `audio-poc/src/main.rs`, and this context file. They belong in one implementation commit.

Recent commits, newest first:
- `08c789c Make media startup cancellation responsive` (includes the refreshed context and generic media cancellation change)
- `632ceeb Make FLAC startup cancellation responsive`
- `8ee7f58 Add bounded FLAC session soak`
- `7725fb5 Report playback failures and cleanup errors`
- `8423806 Stop playback cleanly on Ctrl+C`
- `bc846b1 Include native HRESULT in failure events`
- `8f8bcdf Clean up decoder workers on metadata failure`
- `212bd13 Add structured media playback events`
- `019e4d1 Add structured audio diagnostics`
- `c7ec3cd Add repeated FLAC lifecycle stress test`
- `3316840 Add exact exclusive PCM format probe`

Latest validation for the continuous-soak implementation: `cargo fmt -- --check`, `cargo check --locked`, `cargo test --locked` (47 passed, 0 failed), `cargo run --locked -- --help`, and `git diff --check` passed. A new unit test decodes the checked-in S24/192 kHz fixture through the soak preflight path and confirms its expected frame count and size bound. The only warning remains the pre-existing unused `WavFile::source_sample_rate` method. The continuous soak has not been run against hardware yet; re-run tests after changes rather than relying on these counts.

### Hardware evidence

- Tested endpoint: `Speakers (Realtek(R) Audio)`.
- Realtek accepted exact-format FLAC playback for S16/44.1 kHz and S24/44.1, 48, 96, and 192 kHz.
- User confirmed playback audibly worked for their 24-bit/48 kHz and 24-bit/96 kHz FLAC music files.
- A synthetic S24/192 kHz FLAC lifecycle run passed pause/resume, STREAMINFO MD5 verification, and queued 384,000 frames with zero observed decoder starvation.
- Exact-format probe results at 88.2/176.4 kHz are not proof of actual initialized playback at those rates.
- AAC-LC/MP4 at 44.1 kHz and Opus/Ogg at 48 kHz completed playback on Realtek using explicit F32-to-S24 conversion. Three-session stress runs for AAC and Opus passed previously.
- A 10-session FLAC lifecycle stress run passed previously with zero starvation observations.
- USB DAC `Speakers (AB13X USB Audio)` was unavailable in the latest enumeration and remains untested.
- No end-to-end digital loopback comparison has been completed. Do not claim bit-perfect output.
- No 30-minute soak has been run yet. Existing `flac-soak` reopens the stream between sessions. The new `flac-continuous-soak` keeps one output client open but has not yet been run against hardware.

## 5. Working protocol

1. Check Git status and recent history before editing.
2. Read only relevant source and reference docs.
3. Make focused code changes using MCP file writes.
4. Run `cargo fmt -- --check`, `cargo check --locked`, `cargo test --locked`, and `git diff --check` as appropriate.
5. Run targeted hardware tests only when safe and useful. Do not leave audio running unattended or change system volume.
6. Review diffs and stage only intended files. Commit meaningful tested milestones. Git commit messages must be natural, use double quotes in the Git command, and avoid dashes/underscores in subjects.
7. Preserve unrelated parent-repository changes; never edit the original app or fetch/install dependencies without authorization.

## 6. Next work, in priority order

1. Manually validate Ctrl+C during FLAC startup/prebuffering and during active playback; confirm the decoder worker is joined and the endpoint is stopped. The waits now poll cancellation, but real hardware cancellation still needs evidence.
2. Improve observability for WASAPI event/buffer failures and endpoint/device changes. Inspect the installed `wasapi 0.26.0` API locally; do not assume device-notification support or add dependencies.
3. Expand rapid pause/resume/stop/cancellation testing and failure-path coverage.
4. Run `flac-continuous-soak` first for 1 minute on Realtek with the checked-in S24/192 kHz fixture, inspect progress/final JSON events and starvation counts, then run the required longer soak only after the short run behaves correctly. The command keeps one stream open and uses checksum-verified, cached decoded fixture PCM; it does not test concurrent decoding.
5. Run the long-duration test on Realtek, and repeat key tests on the USB DAC when it becomes available.
6. Close the audio POC acceptance gate with evidence: accurate initialized format/buffer reporting, routing, cancellation/shutdown, device-failure handling, long-duration stability, and limitations.
7. Only after the POC gate passes, continue playback position/buffering/seek-staleness work, then native Rust extraction, then the Tauri/React shell.

Keep 32-bit FLAC deferred as requested. Do not begin the full UI yet.

## 7. Reference document map

Read `context.md` first. Existing Markdown plans are reference material and should not be routinely rewritten.

| Document | Use |
|---|---|
| `README.md` | Project overview and high-level state |
| `PLAN.md` | Full phases, architecture direction, and exit criteria |
| `TODO.md` | Detailed task board and open decisions |
| `ARCHITECTURE.md` | Component boundaries, playback flow, lifecycle, signal-path semantics |
| `DECISIONS.md` | Accepted/provisional decisions and rationale |
| `TESTING.md` | Unit, integration, hardware, soak, and acceptance test strategy |
| `FEATURE_INVENTORY.md` | Existing-app behavior to preserve, defer, or redesign |
| `TECH_RESEARCH.md` | Technical evidence and dependency research |
| `AUDIO_POC_SPEC.md` | Audio POC requirements and acceptance gate |
| `STATUS.md` | Historical snapshot; may lag current code |
| `audio-poc/README.md` | POC-specific CLI, fixtures, verified behavior, pending tests |

### Source-of-truth order

- Implementation: current source under `audio-poc/src/`.
- Test/build truth: latest successful test/build commands.
- Worktree truth: `git status --short --branch`.
- Decision rationale: `DECISIONS.md` and `ARCHITECTURE.md`.
- Roadmap: `PLAN.md`, `TODO.md`, `AUDIO_POC_SPEC.md`, and `TESTING.md`.
- If docs conflict with source or fresh tests, investigate and reproduce rather than trusting stale counts.