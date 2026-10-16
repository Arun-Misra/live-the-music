# LiveTheMusic — Current Status

**Last updated:** 2026-10-16 (first Rust audio POC scaffold)  
**Overall status:** Product renamed to LiveTheMusic with reusable rename tooling; planning and feature scope documented; first standalone Rust/WASAPI audio POC source scaffold created; dependency build and hardware validation pending.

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
- [x] `cargo fmt --check` passes for the standalone audio POC.
- [x] Compiled and ran the standard-library-only signal module tests directly with `rustc`: 6 passed, 0 failed (channel isolation, stereo layout, silence, impulse and frame alignment).
- [x] Reviewed current docs.rs WASAPI API surface; 0.26.0 is the candidate, but indexed method pages show older version metadata, so local verification remains required.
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
- No tools were installed and no persistent environment settings were changed as part of this re-check.

## Still not done

- [x] The first standalone audio POC source and Cargo manifest now exist under `desktop-next/audio-poc/`; the full app/Tauri scaffold has not been created.
- [ ] No dependencies have been installed.
- [ ] No existing source files have been copied into the new project.
- [ ] No audio proof of concept has been implemented or tested.
- [ ] No real hardware validation has been performed for the new architecture.
- [ ] No full dependency/security/legal review has been completed.
- [ ] Native HRESULT propagation gaps and a potential FFmpeg command-log secret exposure in the old source are documented; neither has been modified as part of this rewrite planning.
- [ ] No builds or runtime tests were run during this work.
- [~] Last.fm love API helper exists but no controller/UI call site was found; exact UI wiring/error presentation and any persistence beyond pending history remain to inspect.
- [x] MediaCache policy and FFmpeg output arguments are documented.
- [~] Native WASAPI endpoint/error reporting and whether SettingsStore.cacheDir() has call sites remain to inspect.
- [ ] The final MVP feature set has not been approved.
- [ ] The Rust/WASAPI POC has not compiled or run yet. `cargo test --offline` stopped because `wasapi` is not present in the local Cargo cache. No network fetch or dependency installation was attempted; the published 0.26.0 API was checked against its current docs, but local compilation remains required.
- [x] Architecture direction updated: native Rust extraction, no Kotlin/JVM runtime service; JS-runtime choice and extraction implementation remain undecided/not started.
- [ ] Git status cannot isolate desktop-next from the existing desktop files: the Git root reports desktop/ as a single untracked directory, alongside many pre-existing modified and untracked paths. No staged or deleted paths were reported. File-level change attribution therefore cannot be proven from this status output alone.

## Immediate next action

Begin implementation with the standalone Rust/WASAPI audio POC, not the full UI. Verify the exact `wasapi` crate API/version, create the minimal harness under `desktop-next/`, and test it against the acceptance matrix. The optional lossless add-on and YouTube History Writer are now explicit rewrite requirements: inventory their exact existing protocol/behavior read-only, then implement them as separate native Rust provider/sink modules after the basic audio and unauthenticated YouTube search-to-play path is established. Do not scaffold a Kotlin service.

## Safety status

The existing workspace has many pre-existing modified and untracked files. Do not reset, clean, stash, revert or assume a clean Git state. No existing application source file was intentionally written by the inventory/research work; edits were directed to planning documents under desktop-next/. Because Git reports the whole desktop/ directory as untracked, the Git status cannot independently certify a file-by-file diff. Preserve all current workspace state.