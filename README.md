# LiveTheMusic — Desktop Rewrite

> **Status:** Planning and architecture validation  
> **Working directory:** `desktop-next/`  
> **Existing application:** Parent `desktop/` project; read-only reference during this phase

LiveTheMusic is a clean, separately built desktop music player focused on reliable high-quality audio playback, a polished interface, and maintainable YouTube Music integration. It is not a refactor of the existing Kotlin/Compose application.

## Direction

The current leading architecture is:

- **Tauri 2 + React + TypeScript** for the desktop shell and interface.
- **Rust** for application coordination, audio pipeline, Windows audio integration, diagnostics, and the native playback core.
- **Rust-native extraction pipeline** inside the Rust core, behind internal provider/runtime interfaces. Rebuild direct InnerTube requests, stream resolution, signature and n-parameter handling, fallback providers, optional lossless add-on integration, and account/session behavior without a Kotlin/JVM service. Treat the old Kotlin implementation as a read-only behavioral reference, not a runtime dependency.
- **FFmpeg** as a candidate decoding/conversion dependency, to be integrated only after licensing, distribution, format, and pipeline requirements are verified.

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

- [x] Created a dedicated `desktop-next/` directory.
- [x] Recorded the provisional architecture and implementation plan.
- [x] Complete the initial source-level inventory of the existing desktop's main features and extraction/audio paths.
- [~] Validate the proposed stack and dependency/licensing choices; local builds and legal review remain outstanding.
- [~] Reconfirm the Rust-native extraction direction and define the MVP; Kotlin/JVM is not part of the target runtime architecture.
- [x] Define the standalone audio POC scope and acceptance criteria.
- [x] Create the first isolated Rust audio POC scaffold under `audio-poc/` (WASAPI shared-mode output, endpoint listing/selection, diagnostic signal generator and unit tests).
- [x] Add explicit scope for the optional lossless add-on and YouTube History Writer as native Rust modules, preserving their capabilities without retaining Kotlin/JVM runtime dependencies.
- [x] Inspect the existing add-on client/models/resolver/cache source read-only. The rewrite scope includes its manifest/search/stream endpoints, HMAC signing behavior, quality/matching rules, Atmos/spatial support, DASH/progressive cache path and fallback behavior.
- [~] Compile/run the audio POC and verify hardware routing. `cargo fmt --check` passes; `cargo test --offline` could not resolve `wasapi` because it is not cached. No network dependency fetch was attempted.
- [ ] Fetch the pinned WASAPI dependency and run compile/unit tests, then continue the audio acceptance matrix before building the full UI.

The first POC source files now exist, but no successful build or hardware test has been recorded. Work remains confined to `desktop-next/`; the existing application source was not intentionally modified. The workspace has pre-existing changes, so Git status cannot independently prove file-by-file attribution.

## Product naming

`branding.json` is the canonical source for the product's display name. To rename the app and update matching references in project text files, package identifiers, and paths, run from this directory:

```powershell
.\scripts\rename-product.ps1 -Name "New Product Name"
```

For a preview without applying changes, add `-WhatIf`. The script skips Git metadata and generated/build directories. Review `git diff` and run relevant tests after a rename; external identifiers, installer metadata, signing identities, or platform-specific settings added later may need a deliberate follow-up if they are not plain-text references.