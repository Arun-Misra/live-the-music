# LiveTheMusic — Task Board

This file is the actionable task list. Keep task states current; do not mark a task complete without evidence.

**Legend:** [ ] Not started · [~] In progress · [x] Complete · [!] Blocked / decision needed

## Milestone 0 — Planning baseline

- [x] Create isolated desktop-next/ directory.
- [x] Write project README and architecture direction.
- [x] Write phased project plan, exit criteria and risk register.
- [x] Write task board, architecture document, decisions log and testing plan.
- [x] Verify core planning documents exist and read successfully.
- [x] Rename the new app identity to LiveTheMusic and add reusable PowerShell rename tooling backed by `branding.json`.
- [x] Preserve pre-inventory versions of FEATURE_INVENTORY.md, TODO.md, DECISIONS.md and STATUS.md.
- [ ] Verify file-level workspace changes and confirm no old-app files were modified by this planning work.

## Milestone 1 — Read-only feature and dependency inventory

- [x] Map current desktop entry point and initial window/app construction.
- [x] Map search suggestions and search → merge → metadata flow.
- [x] Identify current extraction layers: optional lossless add-on, direct InnerTube search/player, InnerTubeX cipher processing, NewPipeExtractor fallback.
- [x] Map the source-level stream resolution → FFmpeg decode → PCM buffering → WASAPI/Java Sound output path.
- [x] Inventory core playback controls, queue operations, shuffle/repeat and radio/recommendation behavior.
- [x] Inventory settings schema, JSON persistence, cache directory and account/session fields.
- [x] Record current home/library/liked/history, artwork, downloads and Last.fm capabilities at source level.
- [x] Record known audio failures as regression scenarios without assigning root cause.
- [~] Complete deeper checks for native WASAPI endpoint/error reporting, Last.fm love UI wiring, and any persistence beyond settings/pending history.
- [ ] Review feature classifications and approve the actual MVP scope.
- [ ] Verify file-level workspace changes and confirm this phase made no changes to the existing app.

## Milestone 2 — Technology and licensing validation

- [ ] Verify current Tauri 2 / Rust / React / TypeScript setup and Windows build prerequisites.
- [ ] Compare candidate Rust WASAPI crates for maintenance, API coverage, shared/exclusive modes, event callbacks, device notifications and error visibility.
- [ ] Choose minimum supported Windows version and document it.
- [ ] Decide whether a maintained WASAPI crate is sufficient or a small audited native fallback is justified by a demonstrated gap.
- [x] Select Symphonia provisionally for native FLAC decoding; validate the exact 0.6.1 API, decoder behavior, license, and deployment after dependency fetch is authorized.
- [ ] Decide future codec coverage beyond FLAC; do not add a runtime FFmpeg subprocess to the initial FLAC path.
- [ ] Document required codecs, sample formats, channel layouts and sample rates from actual source requirements.
- [ ] Define an explicit, separately tested conversion fallback for devices that cannot accept source-native PCM. The initial FLAC path must fail clearly rather than silently resample or narrow bit depth.
- [ ] Inventory current extraction behavior as a reference: direct InnerTube, player-script deciphering, fallback paths, add-on, headers, account/session and browser-backed features.
- [ ] Compare Rust HTTP/async client options and define timeout/retry/cancellation policy.
- [ ] Compare JavaScript runtime options for player-script execution (QuickJS-based crates vs V8/deno_core); measure size/startup and test real player scripts before choosing.
- [ ] Define local playback history versus pending YouTube play-log persistence versus remote YouTube history writing; keep them as separate responsibilities.
- [ ] Reimplement the optional YouTube History Writer as an opt-in account/browser adapter, after confirming whether a browser-backed step is still required. It must never block audio playback.
- [ ] Decide whether browser-based history/shelf integration belongs in MVP or remains deferred.
- [ ] Define typed Rust traits for providers, stream resolution, script transformation and error categories.
- [ ] Define fixture format and tests for player responses, script parsing, signature/n-parameter transforms, expiry and provider fallback.
- [ ] Decide secret storage for cookies, OAuth tokens, add-on secret and Last.fm credentials.
- [ ] Choose persistence strategy only after MVP approval.
- [ ] Record dependency licenses and distribution decisions in DECISIONS.md.

## Milestone 3 — Audio proof of concept

- [x] Scaffold the standalone Rust audio POC independent of Tauri; fetched/locked wasapi 0.26.0, compiled and ran the harness.
- [x] Add structured diagnostic logging and documented error taxonomy; playback errors include categories/native HRESULT explanations and output reports are JSON-line events.
- [x] Implement active render-device enumeration and explicit selection by endpoint ID or friendly-name substring; enumerated active endpoints and selected Realtek explicitly.
- [x] Probe format candidates separately from actual initialization; `probe`, `device-format`, and `waveout-probe` explicitly distinguish WASAPI negotiation, Windows shared-mode properties, and legacy WinMM query results.
- [x] Implement shared-mode, event-driven stream initialization and shutdown; 10-second Realtek diagnostic completed without a reported WASAPI error.
- [x] Fixed exclusive event-buffer semantics: WASAPI requires one full endpoint-buffer packet per event, so decoded FLAC frames are gathered across decoder chunks and written in one full-buffer call. Realtek accepted and played the synthetic 24-bit/192 kHz fixture through command completion; physical audibility and digital bit-perfect verification remain pending.
- [x] Report source/decoded/output formats, initialized WASAPI format, buffer frames, endpoint identity, mode, conversion path and bit-perfect verification status for FLAC and generic media playback.
- [x] Match the reference WASAPI channel-layout contract for mono/stereo by explicitly setting Windows speaker masks (center for mono; front-left + front-right for stereo). Realtek accepted all 12 exclusive S16/S24 stereo format probes and the S24/192 kHz FLAC lifecycle fixture initialized with `dwChannelMask: 3`; no resampling or channel remapping was introduced.
- [x] Keep ordinary playback usable on the Windows default endpoint: if its exclusive stream rejects the requested format or denies exclusive mode, the default-route command retries in shared mode with an explicit output/conversion report; explicitly selected endpoints retain strict exclusive behavior. Verified on the current SteelSeries Sonar - Media default endpoint for AAC and S24/192 FLAC fixtures.
- [x] Implement and run the 10-second left-only, right-only, stereo, silence and low-level impulse sequence; all six PCM unit tests pass and the user confirmed the diagnostic stages work audibly.
- [x] Verify generated frame alignment/channel interleaving through unit tests and confirm audible left/right routing on the tested Realtek endpoint.
- [x] Keep the original bounded WAV parser/fixture as diagnostic history only; WAV is not the product playback target. The earlier WAV run was API-level only.
- [x] Implement bounded PCM buffering and define producer/consumer ownership: FLAC/media decoding runs on a worker with a bounded channel, separate from the event-driven output loop.
- [x] Exercise pause/resume/stop/reset/restart semantics; ten shared-mode lifecycle stress iterations passed on both Realtek and the AB13X USB DAC.
- [~] Implement clean shutdown and device-loss detection: signal diagnostic always attempts to stop after completion/error/cancellation; lifecycle cleanup reports stop/reset failures; playback loops poll endpoint state and fail clearly when inactive. WASAPI endpoint-invalidation HRESULTs classify as endpoint-unavailable and trigger a scan of active recovery candidates. Native WASAPI endpoint callbacks report add/remove/state/default changes; render loops check notified endpoint state after each WASAPI event and fail with explicit stop/restart guidance when the selected endpoint becomes unavailable. Active sessions are never silently rebound. Automatic reopen/rebind remains deferred until a session coordinator can own the lifecycle.
- [~] Instrument decoder-starvation observations, buffer/timeouts, endpoint-state failures, HRESULT categories, and cleanup errors. Active FLAC/AAC/Opus output loops emit structured starvation events with requested/source/missing frames and estimated missing duration; native device-change events are now emitted. Hardware-level underrun confirmation remains open.
- [~] Run repeated pause/resume/stop/reset/restart cycles on both endpoints and cover bounded decoder cancellation/deadline behavior in tests. A deterministic zero-capacity decoder handoff test now verifies that dropping the consumer releases a producer blocked during buffering; broader playback cancellation race coverage remains open.
- [~] Run long-duration stability on built-in output: one-minute continuous S24/192 kHz Realtek soak passed; the 30-minute run remains incomplete because the command wrapper timed out.
- [~] Run shared-mode diagnostics and ten lifecycle stress iterations on the AB13X USB DAC; shared S16/44.1 and S24/192 FLAC playback completed. Continuous long-duration USB soak and exclusive-mode capability remain unverified.
- [ ] Document results, limitations and exact test setup.
- [ ] Pass the audio POC exit criteria before connecting real playback to the desktop shell or declaring production readiness.
- [x] Start the native FLAC playback implementation with Symphonia as the provisional decoder candidate.
- [x] Obtain authorization and fetch Symphonia 0.6.1 plus its transitive Cargo dependencies; Cargo.lock is updated.
- [x] Compile native FLAC decoder and pass all 26 tests, covering 16-bit/44.1 kHz, 24-bit/44.1 kHz, 24-bit/48 kHz, 24-bit/96 kHz, 24-bit/192 kHz, short-file playback, truncated-FLAC error reporting, mono-layout rejection, decoder-worker cancellation, and aligned-buffer duration calculations.
- [x] Add synthetic S16/44.1 kHz and S24/44.1, 48, 96, and 192 kHz FLAC fixtures; validate decoded width, source rate, frame count, stereo samples, and STREAMINFO MD5. Exact-format Realtek playback passes for all five tested formats.
- [ ] Add a genuine 32-bit FLAC fixture from a compatible encoder/source; FFmpeg's available FLAC encoder produced 24-bit output even when given S32 input.
- [x] Verify the decoder emits packed little-endian S24 frames; the exact 192000 Hz / packed 24-bit stereo exclusive format is accepted and the playback command completes without conversion.
- [x] Verify a 5 ms / 192 kHz / 24-bit FLAC decodes to 960 frames and completes playback by zero-filling only the unused tail of the required 1920-frame exclusive event buffer. The playback command completes with zero starvation observations.
- [x] Verify a truncated FLAC produces a decoder error instead of a false end-of-stream success.
- [x] Verify the decoder worker exits with an error when its bounded receiver is dropped during decode. Run the 5 ms / 24-bit / 192 kHz exclusive playback command twice consecutively; both starts and stops complete successfully.
- [x] Verify mono FLAC is rejected with an explicit stereo-only error; no downmix or channel duplication is applied implicitly.
- [x] Handle `AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED` by reading the aligned frame count, releasing the failed audio client, and retrying with a fresh client and aligned event-buffer duration. Realtek playback now completes for exact S16/44.1 kHz and S24/44.1, 48, 96, and 192 kHz source formats.
- [ ] Test unsupported bit depths/device formats and device-loss recovery.

## Milestone 4 — Decode and playback pipeline

- [ ] Document the complete source-to-device signal path.
- [ ] Implement local file/fixture input to decoder.
- [ ] Keep network and decoder blocking work away from the WASAPI output loop.
- [x] Add explicit, separately selectable shared-mode float32 output for generic decoded media; Windows mixer autoconversion is disclosed and exclusive playback never falls back automatically. AAC and Opus fixtures completed on Realtek and AB13X; ten-session AAC and ten-session Opus stress runs passed on AB13X with zero decoder-starvation observations.
- [~] Retain WAV parser tests only as diagnostic history; product decoder tests now target native FLAC S16/S24/S32 output and exact WASAPI format negotiation.
- [x] Add WAV unit tests for 44.1-to-48 kHz resampling, mono duplication, stereo channel order and frame alignment.
- [x] Add WAV parser rejection tests for partial frames, unsupported encoding, oversized/invalid RIFF boundaries and non-finite float samples.
- [ ] Define seek behavior and prevent stale audio from a previous session.
- [x] The product FLAC path uses full-buffer writes for exclusive event-driven mode. Since `GetCurrentPadding` is not useful for this mode, the final queued packet is drained by waiting its known duration; the old WAV playback source is not part of the CLI.
- [ ] Expose buffering state, playback position and output format.
- [~] Generated a low-level 44.1 kHz stereo fixture with distinct left/right tones and ran it through Realtek successfully at the API level; user listening confirmation and higher-quality resampling verification remain.
- [ ] Document exactly what is and is not verified as bit-perfect; the legacy WAV diagnostic path resamples to 48 kHz float32, while physical audibility and digital output comparison for the new FLAC path remain unverified.

## Milestone 5 — Native Rust extraction pipeline

- [ ] Build the native Rust HTTP/InnerTube client with timeouts, cancellation and typed upstream errors.
- [ ] Add fixture-driven parsing tests for search/player/browse responses.
- [ ] Implement provider traits and explicit fallback ordering.
- [ ] Research and test player-script discovery and signature/n-parameter transformation.
- [ ] Compare JS runtimes on real player scripts; select only after compatibility and size/startup tests.
- [ ] Implement stream resolution and secure handling of required headers/URL expiry.
- [ ] Add bounded player-script/response caches with invalidation.
- [ ] Implement request IDs, cancellation, stale-result rejection and typed errors.
- [x] Read-only inventory of `AddonClient.kt`, `AddonModels.kt`, `LosslessResolver.kt` and `MediaCache.kt`: manifest/search/stream endpoints, HMAC request signing, match scoring, Atmos/spatial flags, quality ladder, DASH/progressive path, cache and retry behavior.
- [ ] Implement the optional lossless add-on as a native Rust provider with typed manifest/search/stream models, HMAC signing compatibility, quality/matching logic, timeout/cancellation, safe progressive/cache behavior, secret redaction and graceful fallback; keep ordinary YouTube playback independent of it.
- [ ] Preserve the existing add-on quality options where supported: Dolby Atmos, 24/192, 24/96, 24/48, 24/44.1, 16/44.1, MP3 320, data saver and YouTube-only.
- [ ] Keep the add-on signing credential in secure credential storage rather than ordinary settings JSON where feasible; do not copy the legacy committed default secret into new source.
- [ ] Scope authenticated cookies/OAuth, PO-token/BotGuard, and browser-backed features separately.
- [ ] Redact cookies, tokens, signed URLs and request headers from logs.
- [ ] Test upstream errors, expired URLs, malformed responses, fallback, cancellation and network loss.
- [ ] Confirm slow extraction cannot block the audio output loop.

## Milestone 6 — Tauri / React application shell

- [x] Scaffold Tauri 2 + React + TypeScript under `apps/desktop/` in parallel with audio POC hardening; frontend production build and Windows Tauri release build both pass.
- [x] Define the initial typed Tauri status command and frontend status contract; do not expose fake playback as native playback.
- [x] Expose the typed player snapshot through Tauri; expand playback commands/events only after the reusable audio-core boundary is established.
- [x] Define the initial authoritative playback state/session model in `crates/player-core`; live audio-engine integration remains pending.
- [x] Build the first app shell and navigation layout; native playback is intentionally not wired yet.
- [~] Build searchable sample-track results and empty states; native loading/error states remain pending.
- [~] Build the now-playing layout and preview-only controls; native playback remains disabled until integration.
- [ ] Build queue and basic track metadata display.
- [ ] Build output-device and audio-mode settings.
- [~] Add semantic navigation and accessible control labels; run keyboard/accessibility checks in a live webview.
- [ ] Ensure webview reload reconnects to current state.
- [ ] Ensure UI actions cannot create duplicate playback sessions.
- [ ] Add themes/animations after lifecycle and state behavior are stable.

## Milestone 7 — End-to-end MVP

- [ ] Search a track and display results.
- [ ] Select a track and resolve a stream.
- [ ] Decode and play resolved audio.
- [ ] Pause, resume, seek and stop.
- [ ] Show accurate metadata, progress and buffering status.
- [ ] Handle extraction failure, expired URL, network loss and device removal.
- [ ] Verify UI remains responsive during slow operations.
- [ ] Add redacted diagnostic export.
- [ ] Verify clean shutdown terminates owned child processes.
- [ ] Complete manual test checklist and record outcomes.

## Milestone 8 — Packaging and hardening

- [ ] Review dependency security advisories and licenses.
- [ ] Build a reproducible Windows installer.
- [ ] Test clean installation on a clean environment.
- [ ] Test upgrade, uninstall and stale-process cleanup.
- [ ] Confirm no credentials or local session data are bundled.
- [ ] Confirm logs rotate and redact sensitive data.
- [ ] Measure idle CPU/RAM, startup time and long-session behavior.
- [ ] Document known limitations and troubleshooting.
- [ ] Prepare release checklist.

## Blocked / pending decisions

- [ ] Final choice of WASAPI crate / native fallback.
- [~] Symphonia 0.6.1 is the native FLAC decoder candidate; dependency fetch and API/build validation are complete, and the fixture passes. License/distribution review and real-device output tests remain pending. FFmpeg is not in the initial FLAC runtime path.
- [ ] Approved MVP feature set.
- [ ] Native extractor MVP scope, JS-runtime choice, provider/fallback coverage, optional lossless add-on protocol integration and authentication roadmap.
- [ ] Account/session and secret-storage approach.
- [ ] Whether browser-based personalized shelves/history are in MVP.
- [ ] Persistence scope and storage choice.
- [ ] Bit-perfect verification method and supported test equipment.

## Technology research update (2026-10-16)

- [x] Record current FFmpeg lookup order and inline DASH handling.
- [x] Inspect native WASAPI shared/exclusive initialization branches and current raw-stream-property request.
- [x] Record preliminary direct-wasapi versus CPAL comparison in TECH_RESEARCH.md.
- [x] Record official Tauri Windows development prerequisites.
- [x] Record upstream NewPipeExtractor and InnerTubeX versions/license evidence as historical inventory; they are not selected runtime dependencies for the native Rust rewrite.
- [x] Re-check Rust and frontend toolchain: rustc 1.99.1, cargo 1.99.1, active stable-x86_64-pc-windows-msvc, target x86_64-pc-windows-msvc installed; Node v24.20.0 and npm 11.19.0. Workspace-shell re-check on 2026-10-16 confirms bare `rustc` and `cargo` resolve and run successfully from `C:\\Users\\kanha\\.cargo\\bin`.
- [x] Verify that the referenced Visual Studio vcvars64.bat path exists without changing the environment.
- [x] Confirm the MSVC compiler version using the existing Visual Studio x64 environment: MSVC 19.50.35730.
- [x] Verify Rust stable/MSVC installation and the x86_64-pc-windows-msvc target. No installation was performed as part of this re-check.
- [x] Re-check workspace-shell PATH resolution for rustc/cargo; both commands now resolve by name. No persistent environment settings were changed.
- [x] Confirm the current wasapi docs expose AudioClientProperties/set_properties, StreamOption::Raw, event/poll modes and device notifications; verify exact pinned-version API and endpoint behavior in the POC.
- [x] Trace Last.fm love/unlove API method and scrobble threshold logic; no PlayerController/UI call site for setLoved was found, so end-to-end love wiring remains unconfirmed.
- [x] Trace FFmpeg playback output arguments: stereo S16/S24 PCM, sample-rate conversion, S16 dither, and frame alignment.
- [ ] Ensure the new app's diagnostic logging redacts stream URLs and request headers by construction.
- [~] Confirmed pending YouTube-history play-log persistence, live queue as controller state, and MediaCache's 4 GiB/30-day policy; inspect other persistence and whether SettingsStore.cacheDir() has any call sites.
- [x] Read Git status without changing the workspace. It reports desktop/ as one untracked directory plus many pre-existing modified/untracked paths; desktop-next cannot be isolated from that status output, so file-level attribution remains unverified.

## Additional source-audit actions (2026-10-16)

- [x] Clarify RAW is environment-opt-in only; document default shared and exclusive initialization paths.
- [x] Document current native HRESULT propagation gaps for padding, render buffer, drain, stop and reset.
- [x] Document the existing FFmpeg command-log redaction risk.
- [x] Search for Last.fm love/unlove call sites; no controller/UI call site for LastFmReporter.setLoved was found.
- [ ] Add a no-secrets-in-logs acceptance test to the new project.
- [ ] Define typed native audio error mapping: distinguish buffer-full/no-progress from HRESULT/device failure.
- [ ] Decide how the new core reports drain failure instead of converting a padding-query error into success.
- [ ] Decide whether love/unlove is in MVP; do not promise it until the UI/provider flow is defined.

## Cache and export inventory update (2026-10-16)

- [x] Trace media cache location, 4 GiB budget, 30-day age limit and oldest-first eviction.
- [x] Trace codec/container mapping, remux/copy behavior, title/artist/album tags and YouTube/Opus MP3 fallback.
- [ ] Decide whether local media cache is MVP and define cache clearing/size controls.
- [ ] Define download/export atomicity, cancellation, collision handling and source/quality disclosure for LiveTheMusic.

## Audio POC specification

- [x] Create AUDIO_POC_SPEC.md with the standalone harness scope, signal fixtures, mode matrix, diagnostics contract, pass criteria and stop conditions.
- [x] Verify the installed Rust stable MSVC toolchain and target using absolute executable paths.
- [x] Fetch and lock wasapi 0.26.0, verify its API by compiling the actual POC, fix API mismatches, and run the endpoint-list and Realtek playback commands.
- [x] Confirm audible left/right diagnostic routing on Realtek and pass the short stop/reset/restart lifecycle smoke test.

## WASAPI API research update

- [x] Confirm docs.rs documents shared/exclusive and event/poll StreamMode variants, AudioClientProperties/Raw option, buffer queries, lifecycle methods and device notification support.
- [x] Verify exact wasapi crate 0.26.0 API/signatures locally by compiling and running the POC.