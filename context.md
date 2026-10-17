# LiveTheMusic — Codex Context

**Snapshot date:** 2026-10-17 (add-on matching, persistent cache, DASH full materialization, and direct-URL YouTube fallback are wired; live end-to-end playback remains unverified)
**Purpose:** Fast handoff for Codex or another coding agent. Read this first; consult the project documents only when a task needs more detail.

## 1. Project in one minute

LiveTheMusic is a Windows-first Tauri 2 + React + TypeScript desktop player with a native Rust core, developed separately from the existing LastWave application. The tested WASAPI + Symphonia pipeline in `audio-poc/` is now connected through `crates/audio-engine/`, `crates/player-core/`, and Tauri for local-file playback. The desktop currently supports asynchronous play, pause, resume, and stop requests with real native lifecycle events. WASAPI `AudioClock` position reporting is now wired through the render loops, audio-engine events, playback coordinator, and Settings UI; it reports the device clock rather than wall-clock time or queued decoder frames. A metadata probe now reads codec, sample rate, channel count, bit depth, and track frame count without decoding the full file; duration is passed into the authoritative playback snapshot and the footer reflects native elapsed/total time. Probe tests cover 2-second and 5-ms FLAC fixtures. The Windows native file picker is wired through Tauri. A recursive local-library scan command now discovers supported audio files, probes each file, skips unreadable entries, caps results at 2,000 tracks and depth 32, and reports scan counts; the Your library screen displays scanned files and can start real native playback from a selected result. Artist/album tags are not yet parsed, so filenames are used for titles and “Local file” is the truthful artist placeholder. A new `crates/livethemusic-extractor/` module now has a native Windows WinHTTP InnerTube search path, bounded request timeouts/response size, query validation, generation-based stale-request cancellation, Songs-filtered search with unfiltered fallback, typed internal errors, and fixture-driven parsing for title/artist/album/duration/thumbnail/video ID. Tauri exposes search/cancel commands and the desktop search box invokes them; YouTube search results attempt add-on-first matching/playback and then native direct-URL YouTube fallback; signature-ciphered YouTube formats remain unsupported. The parser is covered by fixtures, but no live YouTube request has been made and actual search success remains unverified. Signature-ciphered YouTube stream resolution, native queue-driven next/previous, output-device settings, and embedded tags remain pending.

The optional lossless add-on is now started as a native Rust implementation in `crates/livethemusic-extractor/src/addon.rs` and `addon_client.rs`. It has typed manifest/search/stream DTOs matching the legacy wire names (`tracks`, `artworkURL`, floating-point duration/sample rate), quality and intent enums, bounded JSON parsing (search accepts both a direct track array and the wrapped `{tracks: [...]} shape), HTTP(S) URL validation, canonical HMAC-SHA256 signing, token extraction only from `/a/{token}` paths, and a Windows WinHTTP client for `/manifest.json`, `/search`, and `/stream/{id}` with timeouts, a 4 MiB response cap, and generation-based cancellation. The optional signing key is threaded in-memory through connection checks, search, stream resolution, and media fetches. HMAC headers are added to `/a/{token}` API/media requests only when a user-provided key exists; with no key, requests remain unsigned and do not fail just because the URL has an `/a/{token}` path. Unscoped add-on paths and CDN media remain unsigned. Connection health mirrors the legacy behavior: check the manifest first, then deliberately probe search with query `test` at the `lossless` tier if the manifest request fails, and report connected if that search probe succeeds. The public committed legacy fallback secret is not copied into the native app. Tauri exposes `check_lossless_addon`, `search_lossless_addon`, and `resolve_lossless_addon_stream`; typed frontend API wrappers are in `src/lib/desktop.ts`. The Settings screen now accepts the add-on endpoint, offers a connection check and quality/Atmos preferences, and does not ask for a signing secret; add-on requests work unsigned by default, and the endpoint URL alone is saved in browser storage. Add-on search results merge into the visible Search list. Selecting an add-on result calls a native Tauri playback command: it resolves one stream, applies the legacy-compatible signed headers to `/a/{token}` media URLs, downloads progressive HTTP(S) media directly to a temporary staging file on Tauri's blocking pool (2 GiB per-file cap), probes the downloaded file with Symphonia, then starts the existing native WASAPI audio engine. Live endpoint inspection (2026-10-17) found the backend's stream metadata can disagree with the actual media: an AURORA “Cure For Me” search result declared FLAC / 44.1 kHz / 16-bit, but the hi_res stream response pointed to a CDN .mp4 returning video/mp4 and an MP4 ftypisom header; lossless pointed to a .mp3 returning audio/mpeg and an ID3 header while still declaring FLAC. Playback now probes the downloaded media and rejects known codec-family mismatches with an explicit error instead of playing mislabeled content. Codec-based decoder routing remains in place for correctly declared formats whose URL extension is misleading. The live check exercised manifest/search/stream metadata and small HTTP Range probes only; no full media file was downloaded and no audio was played. The native search parser now has a regression fixture for the direct-array response observed from the live endpoint. The audio render thread never performs network I/O. Add-on playback now uses a legacy-compatible query ladder, conservative title/artist/duration/album matching, a language-ambiguity gate, Atmos/stereo candidate preference, cache lookup before exactly one metered `/stream` call per uncached song (quality selection maps to the initial stream tier; no quota-consuming retry ladder), a 4 GiB/30-day cache with access-time refresh and eviction, known-decoy rejection, and bounded six-way download of explicit `SegmentTemplate` + `SegmentTimeline` DASH segments into a sealed local file. This is full-file materialization, not true progressive playback: the native backend currently accepts a local path, so the old loopback growing-prefix playback behavior is not ported. A native YouTube fallback now attempts direct audio URLs from InnerTube Android VR, embedded TV, and WEB Remix clients and caches verified media, but it deliberately cannot decipher `signatureCipher` URLs yet. UI search, playback-fallback search, and audio-stream resolution now have separate cancellation domains, so editing the search box cannot cancel a selected track's fallback lookup. Live endpoint end-to-end audio remains unverified; prior inspection showed the backend can mislabel actual media codecs.

The existing POC remains the source of truth for decoder/output behavior. Preserve its bounded queues, exact-format FLAC safeguards, explicit shared-mode paths, endpoint pinning/notifications, and S32 FLAC rejection. Sample catalogue tracks are still illustrative and must not be presented as playable media.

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
- The first UI pass provides navigation, search, a library list, likes, settings, and a bottom player layout. Browser-preview controls only change preview state and explicitly state that no audio is emitted. On the desktop runtime, a search query of at least two characters invokes the native YouTube Music search command with debounce and stale-result suppression; results show metadata only until stream resolution is implemented.
- Tauri now reports `integrationStage: native_audio_backend`, `audioEngine: wasapi_symphonia_local_file_backend`, and `playbackAvailable: true` for local files. `get_player_snapshot` returns authoritative state from `crates/player-core`. The Settings panel retains a direct file-path playback diagnostic with native file browsing and play/pause/resume/stop. The Your library screen can recursively scan a manually entered folder path, show real probed local files with codec/rate/bit-depth/duration, search them, and start native playback from a real library result. Scanner limits are 2,000 playable tracks and directory depth 32. Unreadable supported files are skipped. Embedded tags, persistent library roots, folder-picker UX, and queue-driven playback are not implemented yet; the sample catalogue remains explicitly illustrative.
- `package.json`, `package-lock.json`, Vite, TypeScript, Tauri configuration, minimal `core:default` capability, Rust entry points, `Cargo.toml`, `Cargo.lock`, and a minimal Windows `icons/icon.ico` are present. The user explicitly authorized dependency installation on 2026-10-17; 72 npm packages and the Tauri Rust dependency graph were installed/fetched and lockfiles are committed. `npm run build`, `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml`, and `npm run tauri -- build` pass. The release executable was launched and remained running with window title `LiveTheMusic`. Generated `node_modules/`, `dist/`, `target/`, Tauri `gen/`, and TypeScript build-info files are ignored.
- `crates/player-core/` defines `PlaybackState`, `PlaybackSnapshot`, `TrackMetadata`, `PlaybackError`, and a transition-validating `PlaybackCoordinator` with session generation/stale-session rejection. Nine unit tests pass, including native event mapping and stopped-session cleanup.
- Native position updates originate from `wasapi::AudioClient::get_audioclock()` and `AudioClock::get_position()/get_frequency()`, are emitted about every 250 ms while the render loop runs, and freeze naturally when the WASAPI stream is paused. Clock initialization/read failures produce structured diagnostics and do not abort audio playback. The Settings card shows elapsed/total time when duration is known, and the bottom player progress indicator follows the native snapshot. Duration comes from Symphonia track metadata (`Track.num_frames` and the audio sample rate) without decoding the full file. The seek bar is not interactive yet; seek support remains pending. The Settings local-file card includes a Windows-native file picker (`pick_local_file`) implemented with the already-locked `windows` crate and `GetOpenFileNameW`; no new package was fetched. The library screen now invokes `scan_local_library`, whose recursive scan uses the existing metadata probe and a bounded result count. Tests verify extension filtering and real 192 kHz / 24-bit / stereo / 2-second fixture metadata through the scanner.
- `crates/livethemusic-extractor/` owns InnerTube search parsing, the Windows WinHTTP transport, and the optional lossless add-on protocol/client. The anonymous WEB_REMIX client fetches its public API key, client version, and visitorData from the music homepage with fallback constants, uses request headers matching the music origin, tries a Songs filter then an unfiltered fallback, enforces native timeouts and a 4 MiB response cap, and returns typed internal stage/code errors. The generation token invalidates stale work between native request stages; because WinHTTP calls are synchronous, cancellation during a blocked call completes after the configured timeout. The API request has not been live-tested, and stream URL resolution/decryption is not implemented.
- Key UI files: `apps/desktop/src/App.tsx`, `src/styles.css`, `src/lib/desktop.ts`, `src/lib/demo.ts`; native status/search/snapshot commands: `apps/desktop/src-tauri/src/lib.rs`.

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

Previous add-on milestones in the nested `desktop-next/` repository: `3733e2e Add native lossless add-on client and Tauri API`, `e70d01f Add native lossless add-on protocol primitives`. The prior audio milestone was `9494f0c Check endpoint notifications during playback`. Earlier milestones include `964fbec Add native audio device monitoring`, `0b967a2 Report output buffer starvation details`, `25a20ab Make default output playback resilient`, `b4b5551 Make WASAPI channel layouts explicit`, and the preceding lifecycle/format-inspection commits.

The audio POC now exposes `audio-poc/src/lib.rs` as a reusable library facade. The audio-engine adapter runs it on a dedicated worker, receives actual Started/Paused/Resumed events from the render loops, and maps natural completion, cancellation, and errors into session-tagged engine events. WASAPI pause/resume is applied on the render thread; stop uses the POC cancellation path. The standalone CLI still compiles its own module tree and uses no-op UI observers. Position events are deliberately not fabricated: position reporting and seek are not implemented yet.

Latest integration validation: the extractor/add-on crate passes 16 tests and formatting checks; Tauri `cargo check --offline` and frontend `npm run build` pass after adding the add-on API. Audio POC library tests pass (42), existing CLI tests pass (57), audio-engine tests pass (5, including async missing-file failure without WASAPI), and player-core tests pass (9). Rust formatting checks, standard Tauri `cargo check --offline`, full `npm run tauri -- build`, frontend `npm run build`, and `git diff --check` pass. Added `.cargo/config.toml` to select the supported NMake CMake generator because this machine's CMake version does not recognize the installed Visual Studio 2026 generator name. The POC retains one pre-existing warning for unused `WavFile::source_sample_rate`. No hardware playback was started as part of this integration turn, so the new desktop pause/resume/stop path still needs a controlled manual playback check. The 30-minute soak remains incomplete and intentionally deferred.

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

1. Validate add-on end-to-end playback against the configured live endpoint, including cache hits, progressive and DASH variants, codec mismatch, quality-ceiling handling, and failure/cancellation cases. The current native path fully materializes media to a sealed local file; true loopback progressive playback remains unported.
2. Implement native YouTube Music stream resolution and descriptor selection using fixture-driven tests; keep network/extraction out of the audio output loop and do not add a JVM/extractor daemon or fetch dependencies without authorization.
3. Add typed provider/fallback behavior so add-on failures fall back to YouTube without interrupting ordinary playback.
4. Manually test native add-on search/stream resolution and YouTube search against configured live services when ready; no live endpoint has been tested yet. Verify empty results, timeout, upstream HTTP errors, and cancellation/stale-result handling.
5. Perform a controlled desktop test for local-file start, pause, resume, seek, stop, volume/mute, previous/next, natural completion, auto-advance, and error display. The code is wired, but actual device playback/seek/volume behavior has not been manually verified in the desktop UI yet.
6. Add output-device/audio-mode settings and test endpoint removal/state/default-change behavior under a controlled hardware scenario; no deliberate hot-unplug test has yet been run. Later add embedded tags and persistent library roots.

### Current player transport implementation

- Local-file play/pause/resume/stop remain connected to the native WASAPI playback session and authoritative snapshot.
- Seek restarts the native decoder at a Symphonia time target, cancels the prior render session, translates the new WASAPI clock back to media time, clamps to known duration, and ignores stale clock ticks while the coordinator is in Seeking.
- The footer progress track is now an interactive seek slider.
- Previous/next and end-of-track auto-advance work from the local playback queue; when that queue is empty, the scanned local library is used as the playback list. Queue state is still React-owned, not yet a Rust-authoritative queue.
- Volume/mute use per-app software gain in the native PCM output path. They do not change Windows system volume. At 100%, PCM bytes are left untouched; lower settings modify samples, so output is no longer bit-identical to source PCM.
- Shuffle chooses a different queued/library track for next/previous; repeat cycles off, queue, and current-track modes. Keyboard transport shortcuts are intentionally not implemented.
- Decoder seek tests, software-gain tests, player-core tests, Tauri tests, and the frontend production build passed after these changes. Hardware/UI verification is still required.

Keep 32-bit FLAC deferred. Do not claim bit-perfect output or report playback position until those behaviors are actually measured and implemented.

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