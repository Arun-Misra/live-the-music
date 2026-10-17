# LiveTheMusic — Codex Context

**Snapshot date:** 2026-10-17  
**Purpose:** Fast handoff for Codex or another coding agent. Read this first; consult the project documents only when a task needs more detail.

## 1. Project in one minute

LiveTheMusic is a new Windows-first desktop music player built separately from the existing LastWave application. Intended stack: **Tauri 2 + React + TypeScript UI, native Rust core**. The implementation now has two parallel workstreams: a standalone Rust/WASAPI audio POC and the first Tauri 2 + React + TypeScript shell under `apps/desktop/`. The initial reusable Rust playback-state crate is now in `crates/player-core`, exposed through a read-only Tauri snapshot command. The native YouTube extraction pipeline and real decoder/WASAPI playback integration are not built yet.

The audio POC currently supports native FLAC playback and generic Symphonia AAC/Opus decode-to-output experiments. The shell is being built in parallel with audio hardening. Keep it isolated from the POC until reusable core contracts are ready; real playback integration and production readiness remain gated on audio acceptance.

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

### Tauri + React shell (`apps/desktop/`)

- `apps/desktop/` is the separate Vite/React/TypeScript frontend and Tauri 2 Rust shell. It is intentionally separate from `audio-poc/`.
- The first UI pass provides navigation, search over clearly illustrative sample tracks, a library list, likes, settings, and a bottom player layout. Browser-preview controls only change preview state and explicitly state that no audio is emitted.
- The Tauri command `get_desktop_status` reports `integrationStage: player_core_scaffold`, `audioEngine: standalone_poc`, and `playbackAvailable: false`. `get_player_snapshot` returns the read-only state from `crates/player-core`. The desktop UI disables the main play control until the real core is integrated; do not represent sample data as real library results or playback.
- `package.json`, `package-lock.json`, Vite, TypeScript, Tauri configuration, minimal `core:default` capability, Rust entry points, `Cargo.toml`, `Cargo.lock`, and a minimal Windows `icons/icon.ico` are present. The user explicitly authorized dependency installation on 2026-10-17; 72 npm packages and the Tauri Rust dependency graph were installed/fetched and lockfiles are committed. `npm run build`, `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml`, and `npm run tauri -- build` pass. The release executable was launched and remained running with window title `LiveTheMusic`. Generated `node_modules/`, `dist/`, `target/`, Tauri `gen/`, and TypeScript build-info files are ignored.
- `crates/player-core/` defines `PlaybackState`, `PlaybackSnapshot`, `TrackMetadata`, `PlaybackError`, and a transition-validating `PlaybackCoordinator` with session generation/stale-session rejection. Six unit tests pass. It is the state-contract foundation, not the audio engine.
- Key UI files: `apps/desktop/src/App.tsx`, `src/styles.css`, `src/lib/desktop.ts`, `src/lib/demo.ts`; native status/snapshot commands: `apps/desktop/src-tauri/src/lib.rs`.

### Standalone audio POC

All audio code described below is under `desktop-next/audio-poc/`.

### CLI commands

Run from `desktop-next/audio-poc/`:

```powershell
cargo run --locked -- list
cargo run --locked -- probe "Realtek"
cargo run --locked -- play "Realtek"
cargo run --locked -- lifecycle "Realtek"
cargo run --locked -- flac "path\\to\\track.flac" "Realtek"
cargo run --locked -- flac-shared "path\\to\\track.flac" AB13X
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
- `flac-shared`: explicit fallback for stereo S16/S24 FLAC when exclusive mode is unavailable. Converts signed integer PCM to float32 and enables Windows shared-mode mixer conversion at the source sample rate; it never runs automatically and is not source-native or bit-perfect.
- `flac-lifecycle`: FLAC playback plus pause/resume.
- `flac-stress`: repeats full FLAC sessions with pause/resume, 1–10 iterations.
- `flac-soak`: repeats full FLAC sessions for 1–30 minutes, reopening the output stream each time. This is a **repeated-session soak**, not a continuous-stream soak.
- `flac-continuous-soak`: decodes a FLAC fixture once, verifies its STREAMINFO MD5 when available, caps cached decoded PCM at 64 MiB, then loops the decoded chunks through one continuously open exclusive WASAPI stream for 1–30 minutes (default 1). This validates continuous output-client stability; because decoding is completed before playback, it does not measure concurrent decoder throughput. A one-minute hardware soak passed on Realtek; the attempted 30-minute soak is incomplete.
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
- On the tested Realtek endpoint, exclusive F32 is rejected with HRESULT `0x88890008`. Generic AAC/Opus playback first attempts exclusive output; if the Windows default endpoint rejects the format or denies exclusive mode, the default-route command retries in shared mode with Windows autoconversion explicitly reported. Explicitly selected endpoints remain strict; `media-shared` and `flac-shared` are explicit shared-mode choices, and shared conversion is not bit-perfect.
- Structured JSON-lines diagnostics include command errors, playback completion/failure, cancellation/failure stage, cleanup failures, known native HRESULT explanations, and starvation metrics. `0x8889000E` is classified as `exclusive_mode_unavailable` (the format candidate was not evaluated); `0x88890008` is described as unsupported format. FLAC and generic-media render loops emit explicit WASAPI event-wait and full-buffer write failure events. A dedicated monitor uses the pinned `wasapi 0.26.0` `DeviceEnumerator::register_notification_callback` API (Windows IMMNotificationClient) to report endpoint add/remove/state changes and default-device changes. Callback work is limited to updating endpoint state and queueing an event; structured logging runs on a worker thread. Selected endpoints remain pinned: no automatic device switch/rebind occurs. Active render loops check notification state after each WASAPI event (normally within about one event wait, at most roughly one second); the existing five-second endpoint-state polling remains as a fallback for missed notifications. Recovery candidate scans still run on endpoint invalidation errors.
- Windows Ctrl+C/Ctrl+Break is intercepted into a cancellation flag. Both FLAC and generic media metadata waits and prebuffer/decoder-chunk waits poll cancellation at intervals of at most 25 ms, while preserving the original overall timeout. Render loops also check cancellation after event waits. The user explicitly said not to spend time on manual Ctrl+C playback validation; prioritize the connected USB DAC and remaining POC acceptance work.

### Useful source files

- `audio-poc/src/main.rs`: CLI, endpoint selection, commands, Ctrl+C handler, notification monitor startup and selected-endpoint recovery checks.
- `audio-poc/src/device_notifications.rs`: native WASAPI endpoint notification registration, JSON-line event reporting, and a thread-safe latest-state tracker.
- `audio-poc/src/flac.rs`: bounded FLAC decoder worker, PCM packing, MD5 verification.
- `audio-poc/src/flac_playback.rs`: exact-format FLAC output, explicit shared-mode float32 fallback, event-buffer handling, aligned-buffer retry, lifecycle tests.
- `audio-poc/src/codec_registry.rs`: Symphonia registry and Opus adapter.
- `audio-poc/src/media_decoder.rs`: generic bounded decoded-PCM pipeline.
- `audio-poc/src/media_playback.rs`: generic AAC/Opus output and explicit F32-to-S24 fallback.
- `audio-poc/src/decoder_check.rs`: decode-only CLI validation.
- `audio-poc/src/diagnostics.rs`: error categories and JSON-lines events.
- `audio-poc/src/signal.rs`: generated diagnostic PCM.
- `audio-poc/src/wav.rs`: legacy parser/resampling tests only; not product playback. Its unused-method warning is pre-existing and not a priority.

## 4. Current Git and verification state

Most recent audio implementation commit before this UI milestone: `9494f0c Check endpoint notifications during playback`. Earlier milestones include `964fbec Add native audio device monitoring`, `0b967a2 Report output buffer starvation details`, `25a20ab Make default output playback resilient`, `b4b5551 Make WASAPI channel layouts explicit`, and the preceding lifecycle/format-inspection commits.

The audio POC remains unchanged by the UI scaffold. It includes native WASAPI endpoint notifications, per-render-event notification checks, explicit no-silent-rebind behavior, and deterministic decoder producer-cancellation coverage. Keep audio and UI work isolated; commit this UI milestone with its relevant roadmap/context updates.

Audio validation after the latest audio commit: `cargo fmt -- --check`, `cargo check --offline`, and `cargo test --offline` pass (57 passed, 0 failed). After the user authorized dependencies, the frontend production build (`npm run build`), Tauri Rust compile (`cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml`), and full Windows release build (`npm run tauri -- build`) all passed. The follow-up `crates/player-core` change also passes its six unit tests, the frontend typecheck/build, the Tauri Rust compile, and another full Windows release build. The resulting `livethemusic-desktop.exe` was launched successfully and remained running with window title `LiveTheMusic`. `git diff --check` passed after the final rebuild. The rebuilt release executable was relaunched and remained running during the smoke check (window title `LiveTheMusic`). The 30-minute soak remains incomplete and is intentionally deferred until the user asks. The only audio POC compiler warning remains the pre-existing unused `WavFile::source_sample_rate` method.

### Hardware evidence

- Tested endpoint: `Speakers (Realtek(R) Audio)`.
- Realtek accepted exact-format FLAC playback for S16/44.1 kHz and S24/44.1, 48, 96, and 192 kHz.
- User confirmed playback audibly worked for their 24-bit/48 kHz and 24-bit/96 kHz FLAC music files.
- A synthetic S24/192 kHz FLAC lifecycle run passed pause/resume, STREAMINFO MD5 verification, and queued 384,000 frames with zero observed decoder starvation.
- Exact-format probe results at 88.2/176.4 kHz are not proof of actual initialized playback at those rates.
- AAC-LC/MP4 at 44.1 kHz and Opus/Ogg at 48 kHz completed playback on Realtek using explicit F32-to-S24 conversion. Three-session stress runs for AAC and Opus passed previously.
- A 10-session FLAC lifecycle stress run passed previously with zero starvation observations.
- Connected USB DAC: `Speakers (AB13X USB Audio)`, ID `{0.0.0.00000000}.{c694ed78-242f-4612-bb22-f51ff1d5693f}`. Its shared-mode mix format is 48 kHz, stereo, float32. The 10-second shared-mode left/right/stereo/silence/impulse diagnostic completed successfully, and the shared-mode pause/resume/stop/reset/restart lifecycle test passed.
- The USB DAC's exclusive-format probe returned HRESULT `0x8889000E` on its first candidate. This means exclusive mode is not allowed by the endpoint/current system configuration, so the format candidates were not evaluated. The native source-format FLAC path correctly refuses fallback; do not claim the DAC supports or rejects specific integer PCM rates/depths. The generic shared-mode signal path works. Do not change Windows audio settings without explicit authorization.
- Added and tested `flac-shared` as an explicit fallback. On AB13X USB Audio, the checked-in S24/192 kHz stereo fixture completed through shared-mode float32 output with Windows autoconversion enabled: 384,000 source frames queued, STREAMINFO MD5 passed, zero decoder-starvation observations, and buffer size 4,470 frames. This proves the shared-mode pipeline initialized and completed; it does not prove physical audibility or bit-perfect output.
- A one-minute continuous S24/192 kHz FLAC soak on Realtek completed successfully: one exclusive WASAPI stream remained open for ~60.1 seconds, buffer size 1,920 frames, STREAMINFO MD5 passed, and zero decoder-starvation observations were recorded.
- A 30-minute soak was attempted, but the command-execution wrapper timed out before a result could be captured. The still-running test process was stopped to avoid leaving audio running unattended. **The 30-minute test is incomplete and must not be marked passed.**
- No end-to-end digital loopback comparison has been completed. Do not claim bit-perfect output.

## 5. Working protocol

1. Check Git status and recent history before editing.
2. Read only relevant source and reference docs.
3. Make focused code changes using MCP file writes.
4. Run `cargo fmt -- --check`, `cargo check --locked`, `cargo test --locked`, and `git diff --check` as appropriate.
5. Run targeted hardware tests only when safe and useful. Do not leave audio running unattended or change system volume.
6. Review diffs and stage only intended files. Commit meaningful tested milestones. Git commit messages must be natural, use double quotes in the Git command, and avoid dashes/underscores in subjects.
7. Preserve unrelated parent-repository changes; never edit the original app or fetch/install dependencies without authorization.

## 6. Next work, in priority order

1. Expand cancellation/lifecycle race coverage around pause/resume/stop/reset and output-client cleanup; the deterministic decoder-buffering cancellation test now passes, but broader playback races remain open.
2. Re-run shared-mode playback on the AB13X USB DAC when it is present again; it was not in the active render-endpoint list during the latest check.
3. Exercise native device removal/state/default-change handling under a controlled hardware scenario. The callback registration and reporting work, but physical hot-unplug/default-switch behavior has not yet been deliberately tested.
4. Close the audio POC acceptance gate with evidence: accurate initialized format/buffer reporting, routing, device-failure handling, stability, and limitations. Do not run the deferred 30-minute soak or other extended long-term validation until the user asks. Manual Ctrl+C playback validation is not a priority per the user.
5. Continue the Tauri/React shell and visual states in parallel. Do not connect real playback controls/events until the audio-core boundary is extracted and tested.
6. Continue playback position/buffering/seek-staleness work and then native Rust extraction as planned; keep the 30-minute soak and other extended validation deferred until the user asks.

Keep 32-bit FLAC deferred as requested. The UI shell has now started; do not conflate this scaffold with completed audio integration or a shippable app.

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