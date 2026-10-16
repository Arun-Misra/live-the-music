# LiveTheMusic — Current Status

**Last updated:** 2026-10-16 (local WAV playback path implemented and run on Realtek)
**Overall status:** The standalone Rust/WASAPI audio POC compiles, passes 14 unit tests, enumerates endpoints, completed the 10-second diagnostic, passed the stop/reset/restart smoke test, and played a local 44.1 kHz stereo WAV through Realtek after converting it to the 48 kHz float32 output stream. The user previously confirmed diagnostic left/right routing. The audible WAV-specific channel result still awaits user confirmation; the USB DAC remains untested.

## Current objective

Create a separate desktop application with Tauri 2 + React + TypeScript and a Rust application, extraction and audio core. Rebuild extraction instead of retaining Kotlin/JVM as a runtime dependency. Preserve the existing desktop application without modifying it.

## Completed in this session

- [x] Read the planning baseline and shared project context.
- [x] Inspected current Gradle dependencies, build/packaging configuration, desktop entry point and navigation.
- [x] Traced the source-level search → merge → stream-resolution → FFmpeg → PCM output path.
- [x] Identified the layered extraction chain: optional lossless add-on, direct InnerTube, InnerTubeX cipher processing, NewPipeExtractor fallback, and account/session paths.
- [x] Confirmed the rewrite scope must explicitly preserve the optional lossless add-on capability and YouTube History Writer behavior, while reimplementing both behind native Rust interfaces.
- [x] Recorded core queue/transport, home/library/liked, artwork, download, settings, pending history writes and Last.fm capabilities.
- [x] Recorded known audio problems as regression scenarios without assigning root cause.
- [x] Updated FEATURE_INVENTORY.md, TODO.md, README.md, PLAN.md, ARCHITECTURE.md, TESTING.md and DECISIONS.md.
- [x] Created TECH_RESEARCH.md with preliminary WASAPI, Tauri prerequisite, FFmpeg and extraction-license findings.
- [x] Created AUDIO_POC_SPEC.md defining the minimal harness, signal matrix, diagnostics contract and pass criteria.
- [x] Created `audio-poc/` with a `wasapi = 0.26.0` manifest, endpoint listing/selection, shared-mode event-driven output, low-level left/right/stereo/silence/impulse diagnostic, and unit tests for channel layout/frame alignment.
- [x] Fetched and locked `wasapi 0.26.0` and its transitive Cargo dependencies after user authorization.
- [x] Corrected the exact 0.26.0 API mismatches found by compilation (`initialize_mta` returns an HRESULT; `WaveFormat::new` expects `usize` rate/channel arguments).
- [x] `cargo check --locked` passes for the standalone audio POC.
- [x] `cargo test --locked` passes: 14 passed, 0 failed (signal layout plus WAV parsing, PCM/float decoding, channel order, resampling and malformed-input checks).
- [x] `cargo fmt -- --check` passes for the standalone audio POC.
- [x] `cargo run --locked -- list` enumerated 5 active render endpoints; Realtek was available for explicit selection.
- [x] `cargo run --locked -- play Realtek` completed the 10-second shared-mode diagnostic on Speakers (Realtek(R) Audio), reporting a 48 kHz stereo float32 requested stream and matching shared mix format.
- [x] User confirmed the diagnostic stages work audibly, including left/right routing.
- [x] Added `lifecycle [device]` command: it plays a short left-only tone, stops and resets the stream, then plays a short right-only tone and stops/resets again.
- [x] `cargo run --locked -- lifecycle Realtek` completed both stages and reported successful stop/reset after each.
- [x] The lifecycle stage attempts stop/reset even when a stage's event wait or buffer write fails, and returns the primary stage/stop/reset errors instead of reporting success.
- [x] Added a bounded RIFF/WAVE parser for mono/stereo PCM8/16/24/32 and IEEE float32/64; validates chunk bounds, format, byte rate, block alignment and full frames.
- [x] Added stereo float32 conversion, mono-to-stereo duplication, sample sanitization, and linear resampling to the fixed 48 kHz output rate.
- [x] Added a 256 MiB WAV input cap and explicit local-file playback command, keeping file parsing ahead of stream startup.
- [x] Added `test-assets/stereo-44100.wav`, a low-level two-second stereo PCM16 fixture with different left/right tones.
- [x] Ran the fixture through Realtek: 88,200 source frames became 96,000 output frames at 48 kHz, and playback completed without a reported WASAPI error.
- [x] Added `.gitignore` for Rust `target/` build output and generated `Cargo.lock` for reproducible dependency resolution.
- [x] Added ADR-011 for the complete extraction chain, ADR-012 for credential handling, ADR-013 for the provisional WASAPI candidate, ADR-014 for diagnostics redaction, and ADR-015 for typed audio errors.
- [x] Established Git checkpoints as the recovery workflow; routine .bak files are not used.
- [x] Confirmed the Visual Studio vcvars64.bat path referenced by the current Gradle build exists.
- [x] Read the workspace Git status without changing it.

## Product naming

- [x] Renamed the new project identity to `LiveTheMusic` across current app-facing documentation and the audio POC.
- [x] Added `branding.json` as the canonical product-name setting and `scripts/rename-product.ps1` to update future text references, package identifiers, and matching paths.
- [x] Verified the rename script parses and its `-WhatIf` preview works without applying changes.
- [x] Preserved documented `LastWave` paths where they describe the original application's existing on-disk data, not the new app's identity.

## Current technical direction (not yet implemented)

- Tauri 2 + React + TypeScript UI.
- Rust core and standalone audio engine.
- First WASAPI POC candidate: direct Rust wasapi crate; CPAL remains a comparison.
- Native Rust extraction pipeline is now the target direction; the old Kotlin extraction chain is a read-only behavior reference.
- FFmpeg integration and redistribution approach remain open pending codec/latency needs and exact-build license review.
- Account credentials must be separated from ordinary preferences; the existing JSON settings model is not a design to copy blindly.

## Environment readiness

- Node.js v24.20.0, npm 11.19.0 and WebView2 Runtime 152.0.4191.66 were detected.
- The initial environment check could not resolve `rustc`/`cargo` by command name. A fresh workspace-shell re-check on 2026-10-16 confirmed both now resolve by name and run successfully. `cl.exe` is still not assumed to be on the ordinary shell PATH; the existing Visual Studio `vcvars64.bat` path initializes the x64 compiler environment.
- The current Gradle-referenced `vcvars64.bat` exists and successfully initializes the x64 Visual Studio toolchain. `cl /Bv` reported MSVC compiler 19.50.35730 (x64). Rust is verified: `rustc 1.99.1`, `cargo 1.99.1`, active toolchain `stable-x86_64-pc-windows-msvc`, and installed target `x86_64-pc-windows-msvc`. Both commands now resolve by name in the workspace shell to `C:\\Users\\kanha\\.cargo\\bin\\rustc.exe` and `C:\\Users\\kanha\\.cargo\\bin\\cargo.exe`. This was a read-only check; no PATH or persistent environment settings were changed.
- The Rust toolchain was already installed. The `wasapi` crate and its dependencies were fetched only after explicit user authorization; no persistent environment settings were changed.

## Still not done

- [x] The first standalone audio POC source and Cargo manifest now exist under `desktop-next/audio-poc/`; the full app/Tauri scaffold has not been created.
- [x] The WASAPI crate and Cargo dependencies have been fetched; `Cargo.lock` is committed with the POC milestone.
- [ ] No existing source files have been copied into the new project.
- [x] The first shared-mode event-driven audio POC compiles, passes unit tests, enumerates devices and completed a 10-second Realtek playback run.
- [x] User-confirmed physical left/right channel routing on the tested Realtek endpoint.
- [x] Short stop/reset/restart lifecycle smoke test passed on Realtek.
- [x] Local WAV playback command ran to completion on Realtek with 44.1 kHz stereo PCM16 input converted to the requested 48 kHz float32 output stream.
- [~] Need user confirmation that the generated WAV fixture is audible with the 440 Hz tone on the left and 880 Hz tone on the right.
- [ ] USB DAC did not appear in the latest endpoint enumeration and remains untested.
- [ ] No full dependency/security/legal review has been completed.
- [ ] Native HRESULT propagation gaps and a potential FFmpeg command-log secret exposure in the old source are documented; neither has been modified as part of this rewrite planning.
- [x] Build and runtime tests were run for the standalone audio POC; full Tauri application builds remain pending.
- [~] Last.fm love API helper exists but no controller/UI call site was found; exact UI wiring/error presentation and any persistence beyond pending history remain to inspect.
- [x] MediaCache policy and FFmpeg output arguments are documented.
- [~] Native WASAPI endpoint/error reporting and whether SettingsStore.cacheDir() has call sites remain to inspect.
- [ ] The final MVP feature set has not been approved.
- [x] The Rust/WASAPI POC compiles and runs with `wasapi 0.26.0`; initial compile-time API mismatches were corrected. `Cargo.lock` pins the resolved dependency graph.
- [x] Architecture direction updated: native Rust extraction, no Kotlin/JVM runtime service; JS-runtime choice and extraction implementation remain undecided/not started.
- [x] The `desktop-next/` Git repository tracks the new project independently; this implementation change is scoped to the audio POC source and its documentation.

## Immediate next action

Continue the standalone Rust/WASAPI POC before the full UI. Next, get user confirmation of the WAV fixture's audible left/right separation, expand tests for short files and playback stop/error paths, and strengthen lifecycle repeatability. Test the USB DAC when it is available. The local WAV path is currently a bounded-buffer POC with linear resampling, not yet the final decoder/resampler architecture. The optional lossless add-on and YouTube History Writer remain explicit rewrite requirements to implement as separate native Rust provider/sink modules after the basic audio and unauthenticated YouTube search-to-play path is established. Do not scaffold a Kotlin service.

## Safety status

The existing workspace has many pre-existing modified and untracked files. Do not reset, clean, stash, revert or assume a clean Git state. No existing application source file was intentionally written by the inventory/research work; implementation edits were directed to `desktop-next/`. The parent workspace Git status cannot independently certify a file-by-file diff, so preserve all current workspace state.