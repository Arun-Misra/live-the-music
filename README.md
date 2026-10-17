# LiveTheMusic — Desktop Rewrite

> **Status:** Tauri + React shell scaffold started; native audio integration remains in progress
> **Working directory:** `desktop-next/`  
> **Existing application:** Parent `desktop/` project; read-only reference during this phase

LiveTheMusic is a clean, separately built desktop music player focused on reliable high-quality audio playback, a polished interface, and maintainable YouTube Music integration. It is not a refactor of the existing Kotlin/Compose application.

## Direction

The current leading architecture is:

- **Tauri 2 + React + TypeScript** for the desktop shell and interface.
- **Rust** for application coordination, audio pipeline, Windows audio integration, diagnostics, and the native playback core.
- **Rust-native extraction pipeline** inside the Rust core, behind internal provider/runtime interfaces. Rebuild direct InnerTube requests, stream resolution, signature and n-parameter handling, fallback providers, optional lossless add-on integration, and account/session behavior without a Kotlin/JVM service. Treat the old Kotlin implementation as a read-only behavioral reference, not a runtime dependency.
- **Symphonia** as the provisional native Rust FLAC decoder. The first playback path preserves 16/24/32-bit integer PCM and source sample rate, then requests an exact-format WASAPI exclusive stream. Other codecs, shared-mode fallback, and any conversion path require separate explicit decisions.

This is a provisional architecture decision, not a claim that the stack automatically guarantees bit-perfect or real-time playback. The project must prove its audio path through tests and measurements.

## Non-negotiable rules

1. **Do not modify the existing application while planning or implementing LiveTheMusic.**
2. Keep all new application files inside this directory unless a documented decision explicitly authorizes an exception.
3. Inspect existing files before editing. Use Git commits as checkpoints for meaningful, tested milestones; do not create routine .bak files.
4. Use the connected workspace's MCP file operations for file reads, searches, and edits; do not use shell commands merely to read file contents.
5. Do not claim bit-perfect playback, supported sample rates, latency, or audio quality without evidence from tests and a documented signal path.
6. Never silently swallow audio, extraction, or IPC errors. Errors must be observable, actionable, and testable.
7. Keep secrets, cookies, tokens, and personal session data out of source control and logs.
8. Do not copy source files wholesale from the old app. Reuse behavior and dependencies deliberately, respecting licenses and boundaries.

## Start here

1. [PLAN.md](PLAN.md) — scope, phases, exit criteria, and risks.
2. [TODO.md](TODO.md) — actionable task list and current status.
3. [ARCHITECTURE.md](ARCHITECTURE.md) — components, boundaries, data flow, and lifecycle.
4. [DECISIONS.md](DECISIONS.md) — accepted decisions and unresolved questions.
5. [TESTING.md](TESTING.md) — quality gates, audio validation, and regression strategy.
6. [FEATURE_INVENTORY.md](FEATURE_INVENTORY.md) — source-level current-app feature inventory.
7. [TECH_RESEARCH.md](TECH_RESEARCH.md) — preliminary WASAPI, Tauri, FFmpeg and extraction-license research.
8. [AUDIO_POC_SPEC.md](AUDIO_POC_SPEC.md) — scope, run matrix, diagnostics and pass criteria for the standalone WASAPI proof of concept.

## Current state

- [x] Created the isolated `desktop-next/` project and recorded the architecture, feature inventory, safety rules, and delivery plan.
- [x] Built and ran the standalone Rust/WASAPI diagnostic on Realtek; the user confirmed the left/right signal routing.
- [x] Passed the short WASAPI stop/reset/restart smoke test on Realtek.
- [x] Pinned and tested `wasapi 0.26.0`; the audio POC previously passed 14 tests before the FLAC decoder work began.
- [x] Implemented native FLAC decode and exact-format exclusive WASAPI output for stereo 16/24/32-bit integer PCM, with a bounded decoder queue.
- [x] Fetched Symphonia 0.6.1 and its Cargo dependencies after authorization; adapted to the 0.6.1 API, compiled, and passed 26 unit tests covering FLAC sample formats/rates, short-file handling, truncated-file rejection, mono-layout rejection, decoder-worker cancellation, and WASAPI aligned-buffer duration calculations.
- [x] Generate a synthetic 24-bit/192 kHz FLAC fixture with distinct left/right tones; metadata verified with ffprobe.
- [x] Ran the synthetic stereo 24-bit/192 kHz fixture through exact-format Realtek exclusive output; full event-buffer writes and stream completion succeeded with no decoder-starvation observations. Physical audibility and digital bit-perfect verification remain pending.
- [x] Verified short-file playback, explicit truncated-FLAC error reporting, decoder-worker exit when its consumer is dropped, and two consecutive exclusive playback starts/stops. Unsupported bit-depth/device-format behavior and the external USB DAC remain pending. A 32-bit FLAC fixture is still pending; the available FFmpeg FLAC encoder produced 24-bit FLAC even when given S32 input.
- [x] Begin the Tauri + React shell in parallel with audio hardening; the UI/native boundary is deliberately limited to a truthful status command at this stage.
- [x] Installed the approved dependencies, added a minimal LiveTheMusic Windows icon, built the release executable, and launched it successfully (window title: `LiveTheMusic`). Real audio playback is not integrated yet.
- [ ] Complete the audio POC acceptance matrix before integrating real playback into the desktop shell or declaring production readiness.
- [x] Installed and locked frontend and Tauri dependencies after explicit authorization; the React/TypeScript production build and Windows Tauri release build pass.
- [x] Added `crates/player-core` with the initial typed playback state/session coordinator, six unit tests, and a read-only Tauri snapshot command. Real decoder/WASAPI playback is still not connected.

The old WAV parser and fixture are retained as diagnostic/test artifacts, not as the intended product playback path. Native FLAC playback now completes on Realtek for exact-format stereo S16/44.1 kHz, S24/44.1 kHz, S24/48 kHz, S24/96 kHz, and S24/192 kHz fixtures. The 44.1 kHz cases required the documented WASAPI exclusive event-buffer alignment retry; all five playback commands completed with zero decoder-starvation observations. Physical audibility and digital bit-perfect verification remain unconfirmed. All new implementation work remains under `desktop-next/`; the existing application is a read-only behavioral reference.

## Product naming

`branding.json` is the canonical source for the product's display name. To rename the app and update matching references in project text files, package identifiers, and paths, run from this directory:

```powershell
.\scripts\rename-product.ps1 -Name "New Product Name"
```

For a preview without applying changes, add `-WhatIf`. The script skips Git metadata and generated/build directories. Review `git diff` and run relevant tests after a rename; external identifiers, installer metadata, signing identities, or platform-specific settings added later may need a deliberate follow-up if they are not plain-text references.