# LiveTheMusic — Architecture Decisions

This log records accepted decisions, provisional decisions, rejected alternatives, and unresolved questions. Update it when evidence changes a choice. Do not silently change a major architectural assumption.

## Decision status legend

- **Accepted:** Approved direction; implementation still needs to meet stated constraints.
- **Provisional:** Leading option pending proof of concept or inventory.
- **Open:** Evidence or requirements are missing.
- **Rejected:** Not selected for the current plan; may be reconsidered with new evidence.

---

## ADR-001 — Build a separate desktop application

**Status:** Accepted  
**Date:** 2026-10-16

### Context
The existing desktop application has an established but complex Kotlin/JVM, Compose, FFmpeg, and native WASAPI/JNI implementation. The new objective is to evaluate and build a more suitable architecture, not continue debugging/refactoring the existing app.

### Decision
Create a separate project in the desktop-next directory. All new code, configuration, and documentation remain within that directory by default.

### Consequences
- Existing behavior can be studied without changing the app.
- Some features must be reimplemented.
- No existing code is copied wholesale without review.
- Any later change outside the new directory requires explicit scope approval, inspection, and a recoverable backup.

---

## ADR-002 — Tauri + React + TypeScript for the desktop UI

**Status:** Provisional  
**Date:** 2026-10-16

### Context
The product needs a highly customizable music-player interface with responsive state, rich artwork, themes, and animations. Tauri uses the system webview and allows a Rust application core.

### Decision
Use Tauri 2 + React + TypeScript as the leading UI candidate, subject to a clean Windows build, packaging test, security review, and performance check.

### Alternatives considered
- C# + Avalonia: viable and productive, but not the leading choice for this project's intended Rust-native audio core and web-style UI.
- Kotlin + Compose Desktop: reuses ecosystem knowledge and Java extraction integration, but does not address the desire for a separate architecture as directly.
- Electron: strong web ecosystem, but carries a different runtime and packaging profile; not the current first choice.

### Consequences
- Frontend state and Rust core state need a strict typed interface.
- Tauri capabilities and webview security must be reviewed.
- Webview availability and installer strategy must be validated on supported Windows versions.
- This decision does not imply improved audio fidelity by itself.

---

## ADR-003 — Rust for application core and audio engine

**Status:** Provisional, with Rust as the leading candidate  
**Date:** 2026-10-16

### Context
Audio output needs explicit resource ownership, native Windows integration, bounded buffering, reliable error propagation, and an independently testable engine.

### Decision
Use Rust for playback coordination, audio pipeline supervision, WASAPI integration, diagnostics, and the native application core. Prove the hardest WASAPI operations in a small crate before building the full UI.

### Important qualification
Rust has no garbage collector, but it does not guarantee hard real-time behavior or bit-perfect output. Windows scheduling, drivers, device behavior, blocking operations, buffer sizing, and implementation errors still matter.

### Alternatives
- C++ native audio engine: strong platform access and mature native APIs; would require a deliberate memory-safety and ownership strategy.
- Managed C#: viable with disciplined allocation and threading, but not the leading preference for the proposed native core.
- Kotlin/JNI: possible but retains the existing native-boundary complexity and JVM considerations.

### Consequences
- The engine must be instrumented and hardware-tested.
- The selected WASAPI crate must be validated for required features and maintenance.
- Native fallback code is an option only if a specific gap is demonstrated.

---

## ADR-004 — Preserve NewPipeExtractor behind a replaceable service boundary

**Status:** Superseded by ADR-016  
**Date:** 2026-10-16

### Context
The current app already has useful extraction functionality in the Kotlin/Java ecosystem. YouTube extraction depends on changing upstream behavior and is expensive to reproduce.

### Historical decision (superseded)
The initial proposal was to keep NewPipeExtractor behind a narrow Kotlin/JVM service and versioned protocol. The user has since explicitly chosen to rebuild extraction in Rust and does not want Kotlin in the new runtime.

### Consequences
- This ADR no longer governs the implementation direction; see ADR-016.
- The existing implementation remains a read-only reference for behavior and test cases.

---

## ADR-005 — Keep extracted media out of control-plane messages

**Status:** Accepted  
**Date:** 2026-10-16

### Context
Sending large audio payloads through local IPC would add unnecessary copies, complexity, and backpressure concerns.

### Decision
The native extractor returns typed metadata and a stream descriptor to the Rust playback pipeline. Stream bytes flow through the input/decoder path, not through UI control messages.

### Consequences
- Stream URLs and required headers must be handled securely.
- Expiring URLs and cancellation must be explicit.
- If a source requires a special authenticated input path, document it as a typed input/provider adapter rather than introducing an extractor daemon by default.

---

## ADR-006 — Prove audio before full UI implementation

**Status:** Accepted  
**Date:** 2026-10-16

### Context
Audio quality and reliability are the hardest technical requirements. UI development can hide unresolved problems rather than solve them.

### Decision
Build a standalone audio proof of concept first. It must validate device negotiation, stereo routing, local test playback, lifecycle transitions, failure visibility, and long-session behavior.

### Consequences
- Full product UI is gated on the proof-of-concept exit criteria.
- No bit-perfect claim is made solely from selecting exclusive mode or Rust.
- Results must include tested devices, formats, and limitations.

---

## ADR-007 — Initial extraction IPC transport

**Status:** Superseded by ADR-016  
**Date:** 2026-10-16

### Candidates
1. Windows named pipes.
2. Localhost HTTP bound to loopback with a per-launch secret and strict request validation.
3. Another local transport if it offers clear operational benefits.

### Decision criteria
Security, per-user isolation, ease of startup/shutdown, request cancellation, versioning, testing, and future portability.

### Historical note
This transport decision applied to the superseded Kotlin extraction-service proposal. Extraction now runs inside Rust; Tauri's UI-to-core command/event boundary remains.

---

## ADR-008 — Decoder and FFmpeg integration

**Status:** Open  
**Date:** 2026-10-16

### Candidates
- FFmpeg libraries linked/bound into Rust.
- FFmpeg subprocess with a documented byte/PCM interface.
- A narrower maintained decoder for the required codec set.

### Decision criteria
Codec coverage, stream compatibility, seeking, format metadata, latency, reliability, packaging, native dependencies, license obligations, and testability.

### Next action
Inventory the current source/codec requirements and verify distribution obligations before selecting an approach.

---

## ADR-009 — Persistence and feature scope

**Status:** Open  
**Date:** 2026-10-16

### Context
A full desktop music player may need settings, playlists, queue state, cache, history, artwork, lyrics, and scrobbling. The MVP scope has not been confirmed from the existing feature inventory.

### Decision
Do not choose a database or migrate all data structures before the feature inventory. Start with the smallest persistence mechanism that meets approved MVP requirements.

### Next action
Classify current features as required for MVP, post-MVP, platform-specific, or dropped.

---

## ADR-010 — No unsupported bit-perfect claims

**Status:** Accepted  
**Date:** 2026-10-16

### Decision
The app must distinguish source, decoded, processed, and device stream formats. Any claim of bit-perfect output requires a documented signal path and a suitable verification method.

### Consequences
- Format probes are not reported as actual negotiated output.
- Optional DSP/gain/resampling must be disclosed in the signal path.
- Test results include exact endpoint and test method.

---

## ADR-011 — Preserve the complete extraction behavior, not only NewPipeExtractor

**Status:** Accepted as inventory; implementation direction superseded by ADR-016  
**Date:** 2026-10-16

### Inventory finding
The current desktop source has a layered path:
- Optional lossless add-on search/resolution through LosslessResolver.
- Direct YouTube Music InnerTube search/browse and player-client requests in YouTube.kt.
- InnerTubeX for signature and n-parameter processing.
- NewPipeExtractor as a cipher/stream fallback and final stream-resolution fallback.
- Authenticated cookies/OAuth and optional BotGuard/PO-token-related paths.

NewPipeExtractor is therefore not the sole or primary source of current functionality.

### Decision direction
Rebuild the required user-visible extraction operations and provider/fallback behavior as native Rust modules with typed interfaces. Do not make Kotlin, NewPipeExtractor or InnerTubeX runtime dependencies of the new application. Their current behavior is a reference to analyze, not a requirement to preserve their implementation.

### Consequences
- The current chain includes direct InnerTube, InnerTubeX, NewPipeExtractor fallback, optional lossless add-on, and authenticated/browser-backed paths; map each separately.
- Authentication/session and browser-driven history features may need interfaces separate from ordinary search/stream resolution.
- Reimplement behavior deliberately; do not copy old implementation code wholesale.

---

## ADR-012 — Treat account credentials as secrets, not ordinary preferences

**Status:** Open; security requirement accepted  
**Date:** 2026-10-16

### Inventory finding
The current DesktopSettings model includes YouTube cookie text, OAuth access/refresh tokens, Last.fm API secret/session key and add-on signing secret fields. SettingsStore serializes DesktopSettings to a JSON file in the user's configuration directory.

### Decision direction
The new design must separate non-secret preferences from credentials. Evaluate Windows Credential Manager or another OS-backed secret store for the Windows target; if any secret must be stored in an app-owned file, document the threat model and protections explicitly.

### Consequences
- Never log cookies, access/refresh tokens, API secrets or signed stream URLs.
- Redacted diagnostic exports must exclude credentials and account-private content.
- Migration/import behavior must be explicit and opt-in; do not silently copy the existing settings file.
- This ADR does not assert that the current settings file has been compromised; it records a design requirement for the rewrite.

---

## ADR-013 — Evaluate the direct Rust wasapi crate first

**Status:** Provisional candidate; POC required  
**Date:** 2026-10-16

### Evidence reviewed
The current wasapi crate documentation lists shared/exclusive playback, event-driven and polled buffering, loopback capture, device notifications, exclusive-format probing and driver capability access. It also exposes AudioClientProperties/set_properties and StreamOption::Raw. CPAL is actively maintained and cross-platform, but its exact released version must be checked for exclusive-output requirements rather than assuming the feature exists.

Sources and more detail are recorded in TECH_RESEARCH.md.

### Decision direction
Evaluate the direct wasapi crate first for the Windows-first POC. Keep CPAL as a comparison if portability is valuable. Do not select either library solely from documentation; test the exact pinned version on the built-in endpoint and USB DAC.

### POC requirements
- Compare shared and exclusive modes separately.
- Test event and polling modes where exposed, including endpoint-specific behavior.
- Verify actual stream format and buffer behavior.
- Validate device-change notifications and error reporting.
- Test raw stream properties separately from shared/exclusive mode.
- Include channel isolation and WhatsApp capture regression scenarios.

### Consequences
- No full app scaffold or dependency installation is authorized by this ADR.
- A custom native fallback requires a demonstrated crate capability gap and a separate decision.
- No bit-perfect or audio-quality claim follows from crate selection.

---

## ADR-014 — Redact diagnostics by construction

**Status:** Requirement accepted  
**Date:** 2026-10-16

### Evidence
The current FFmpeg engine logs a truncated joined process command. The command can include a signed stream URL and a request-header blob; truncation is not a security boundary.

### Decision
The new application must not log a raw command line or raw request data. Build structured diagnostics from allowlisted fields and redacted categories. Treat stream URLs, headers, cookies, OAuth tokens, add-on secrets, Last.fm credentials and account-private identifiers as sensitive.

### Acceptance
- Automated tests prove sensitive fixture values do not appear in logs or diagnostic exports.
- Logs still include enough safe context to identify operation, session, output mode/format, rate/channels and error code.
- Diagnostic export is opt-in and reviewed for redaction.

---

## ADR-015 — Native audio failures must remain distinguishable from backpressure

**Status:** Requirement accepted; implementation pending  
**Date:** 2026-10-16

### Evidence
The current native output has several paths where failed HRESULT calls are ignored or collapsed into zero progress. wasapi_drain can return success after a padding-query failure. These observations do not establish the cause of any historical playback failure.

### Decision
The new audio core must distinguish ordinary backpressure/temporarily full buffers from device removal, invalid state, buffer acquisition/release failure, timeout and drain failure. Preserve HRESULT/native error details at the backend boundary and map them to typed Rust errors. Do not report a successful drain when the underlying query failed.

### Acceptance
- Injected or simulated failures produce typed, observable errors.
- Zero-progress is retried only when the backend explicitly classifies it as transient.
- Stop, flush, drain and close report their own results independently.
- Tests verify that failure details survive to structured diagnostics without secrets.

---

## ADR-016 — Rebuild extraction as native Rust modules

**Status:** Accepted direction; implementation details remain open
**Date:** 2026-10-16

### Context
The user wants to rebuild extraction as well as playback, is not comfortable with Kotlin, and is building this application for personal use. A Kotlin/JVM service would retain an unwanted runtime, packaging and lifecycle boundary instead of meeting that goal.

### Decision
The target runtime will be Tauri 2 + React/TypeScript + Rust, with extraction implemented inside the Rust application as modular providers and a typed pipeline. Kotlin, NewPipeExtractor and InnerTubeX will not be runtime dependencies of LiveTheMusic. The existing application is a read-only behavioral reference.

The Rust extractor should evaluate Rust HTTP/async primitives, structured response parsing, provider/fallback traits, player-script discovery and transformation, and an optional embedded JavaScript runtime only if the actual YouTube player logic requires execution. The exact JS engine is undecided; compare compatibility, binary size, startup, API stability and maintenance before selection. Do not assume V8 or QuickJS automatically reproduces browser behavior.

### Consequences
- No Kotlin daemon, JRE packaging, extraction named pipe, or extraction-process supervision.
- More implementation and ongoing maintenance are required because YouTube extraction is undocumented and can change upstream.
- Build a fixture-driven test suite for response parsing, player-script changes, signature and n-parameter transformations, headers, expiry, fallback order and authentication failures.
- Keep extraction/network/script work off the timing-sensitive audio path.
- Preserve typed errors, cancellation, redacted logs and bounded caches.
- Personal-use packaging and dependency footprint matter more than public-distribution planning; licensing review is not an implementation gate for this personal build.
- Start with unauthenticated search/stream resolution where feasible; treat cookies, OAuth, PO-token/BotGuard and browser-backed history as separately scoped capabilities.

---

## ADR-017 — Preserve the optional lossless add-on and YouTube history writer in the Rust rewrite

**Status:** Accepted scope; protocol and implementation details remain open  
**Date:** 2026-10-16

### Context
The existing desktop application has an optional lossless add-on integration and a separate YouTube History Writer. The add-on participates in search/result merging and may provide preferred-quality streams; the history writer records plays to the signed-in YouTube account through browser/session-dependent behavior. These are distinct from ordinary anonymous YouTube stream resolution and from local playback history.

### Decision
Preserve both capabilities in LiveTheMusic, but reimplement them as native Rust modules. The old implementation is a read-only behavioral reference, not a runtime dependency. The add-on must remain optional: the app must still search and play YouTube tracks when no add-on is configured or the add-on is unavailable. Preserve protocol compatibility, but do not copy the legacy source's committed default signing-secret value into new source; accept an explicit credential and store it securely where feasible. YouTube history writing remains an explicit opt-in account side effect and must never block audio output.

### Implementation sequence
1. Read-only inventory completed: `AddonClient.kt`, `AddonModels.kt`, `LosslessResolver.kt` and `MediaCache.kt` establish `manifest.json`, `/search`, `/stream/{id}`, HMAC-SHA256 `X-LW-TS`/`X-LW-Sign` request signing, `X-LW-Intent` stream/download intent, matching/quality ladder, Atmos/spatial modes, DASH/progressive stream handling and media cache behavior.
2. Implement and test the basic Rust audio path and unauthenticated YouTube search-to-play path.
3. Add the native Rust add-on provider behind a typed trait, with timeout, cancellation, secret redaction, deterministic quality selection and graceful fallback.
4. Add local pending-play-log persistence and the remote YouTube history writer as separate modules. Verify whether browser/session behavior remains necessary before selecting its final implementation.
5. Add authenticated account, PO-token/BotGuard, personalized shelves and other browser-backed features in separately tested stages.

### Acceptance criteria
- No Kotlin/JVM, NewPipeExtractor or InnerTubeX runtime dependency is introduced.
- The add-on is optional and its failures do not break ordinary YouTube playback.
- Existing quality choices are mapped only where the actual add-on protocol supports them.
- Add-on secrets, cookies, tokens and signed URLs never appear in ordinary logs.
- Protocol tests cover canonical HMAC input (`timestamp`, uppercase method, URL path, token), manifest/search/stream DTOs, stream/download intent, and forwarding required signed headers to add-on-host media URLs.
- Quality tests cover query selection, match scoring, ambiguous-language gating, hi-res ordering, quality ceilings, Atmos/spatial preference and safe fallback when the requested tier is unavailable.
- DASH/progressive-cache tests cover ordered segment assembly, concurrent segment failures/retries, incomplete-file exclusion, cache hits before metered resolve calls, expiry/eviction, and FLAC/MP4 fallback correctness.
- Local playback history, pending remote-history entries and remote YouTube history writes remain distinct.
- Remote history writing is disabled by default, observable, retryable and independent of the real-time audio path.

---

## ADR-018 — Keep product naming centralized and repeatably renameable

**Status:** Accepted
**Date:** 2026-10-16

### Context
The user wants the product name to be changeable later without manually hunting through every document, source file, package identifier, or path. The current product name is LiveTheMusic.

### Decision
Store the canonical display name in `branding.json` and provide `scripts/rename-product.ps1`. The script derives common display/PascalCase/kebab-case/snake_case/lowercase forms, updates supported text files, and renames matching paths while excluding Git metadata and generated build directories. It supports `-WhatIf` for a preview.

### Safety and maintenance
- Inspect the diff and run relevant tests after every rename.
- Keep Git commits as checkpoints; do not create routine backup copies.
- Preserve historical references to the original application's data paths when changing them would make the documented legacy behavior incorrect.
- If future platform-specific app identifiers, installer metadata, signing identities, or external service configuration cannot be handled safely as text replacements, add explicit mapping and tests rather than guessing.

---

## ADR-019 — Native FLAC first, source-format-first output

**Status:** Accepted; decoder tests and a full-format Realtek playback run pass; physical audibility and digital verification pending
**Date:** 2026-10-16

### Context

The user has local lossless files, including stereo 24-bit / 192 kHz FLAC, and requires robust playback without avoidable quality loss. The earlier WAV path decoded to float32 and linearly resampled everything to 48 kHz; that was useful only as an output smoke test and is not an acceptable product playback path.

### Decision

- FLAC is the first local playback format. WAV parsing remains only as a legacy diagnostic/test artifact; do not treat WAV as the product format requirement.
- Use Symphonia 0.6.1 provisionally for native Rust FLAC demuxing/decoding, subject to a successful build, API validation, license review, and tests.
- Preserve source sample rate, stereo channel order, and integer sample depth through the decoder. Symphonia 0.6.1's FLAC decoder emits left-aligned S32 samples; explicitly shift and pack the original 16/24-bit integer values to their source widths, without float32 conversion or loss of source precision.
- Request an exact-format WASAPI exclusive stream using the source sample rate and bit depth. In particular, 24-bit / 192 kHz stereo should request packed 24-bit integer PCM at 192000 Hz.
- Do not silently substitute shared mode, resample to 48 kHz, remap channels, or reduce bit depth if exact-format output fails. Return an actionable error. An optional shared-mode fallback may be added later only as an explicit user-visible mode with conversion disclosure.
- Use a bounded decoder-worker queue so file I/O and decoding are separated from the WASAPI output loop. Exclusive event-driven output requires one full-buffer packet per event; gather frames across decoded chunks before writing. `GetCurrentPadding` is not a useful drain signal for this mode, so wait for the known duration of the final queued buffer.
- Do not claim bit-perfect playback until an appropriate digital verification test confirms the end-to-end path.

### Known constraints and acceptance

- The first implementation intentionally supports stereo 16/24/32-bit integer FLAC. Unsupported channel layouts or bit depths must fail clearly, not be silently converted.
- Probe the exact packed 24-bit format directly. Avoid ambiguous WAVEFORMATEX fallback behavior for 24-bit samples.
- [x] Test exact-format exclusive output on Realtek for S16/44.1 kHz and S24/44.1, 48, 96, and 192 kHz. All five playback commands complete without decoder starvation. The 44.1 kHz path exercises WASAPI's `AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED` retry. Physical audibility and digital bit-perfect verification remain pending.
- [ ] Repeat on the USB DAC when it is available.
- Test sample byte order, frame alignment, left/right routing, malformed/truncated files, decoder errors, worker shutdown, short files, and end-of-stream drain. The 16-bit/44.1 kHz, 24-bit/96 kHz, 24-bit/192 kHz, and 5 ms short-file tests pass. The 44.1 kHz exclusive event-buffer alignment retry is implemented and verified on Realtek. The truncated-file test confirms decoder errors surface. Exact-format Realtek playback commands complete, decoder-worker cancellation and two consecutive playback starts/stops pass, while physical audibility and digital verification remain pending. Mono FLAC is now explicitly rejected without downmixing; unsupported bit-depth/device-format tests remain. A genuine 32-bit FLAC fixture is still needed.
- Symphonia 0.6.1 and its transitive dependencies were fetched after the user's explicit authorization; the dependency versions are recorded in Cargo.lock.

### Evidence references

- Symphonia 0.6.1 FLAC support and native sample buffer APIs: https://docs.rs/symphonia/latest/symphonia/index.html
- Symphonia 24-bit sample type and packed byte representation: https://docs.rs/symphonia-core/latest/symphonia_core/audio/sample/index.html
- WASAPI 0.26.0 exclusive-format negotiation: https://docs.rs/wasapi/latest/wasapi/struct.AudioClient.html

---

## ADR-020 — Start the Tauri + React shell in parallel with audio hardening

**Status:** Accepted
**Date:** 2026-10-17

### Context

The audio POC has accumulated useful WASAPI, decoder, endpoint-notification, and lifecycle evidence, but its full acceptance gate remains open. Waiting for every audio acceptance item before beginning any visible UI would unnecessarily delay the product shell and frontend architecture.

### Decision

- Start the Tauri 2 + React + TypeScript shell under `apps/desktop/` while continuing audio POC hardening.
- Keep `audio-poc/` standalone and stable. Do not launch its CLI as the product playback backend.
- Define only a narrow truthful status command until the reusable native audio/core boundary is designed and tested.
- Identify all demo tracks and browser-preview interactions as illustrative. Native playback availability remains false until real playback is integrated.
- Gate real playback integration, production readiness, and release claims on the relevant audio POC acceptance evidence.

### Consequences

- UI layout, navigation, sample-library presentation, accessibility, and styling can progress in parallel.
- The initial shell scaffold is not considered build-verified until the frontend and Tauri dependencies are available and offline/build checks pass.
- Dependency installation or network access requires separate explicit authorization.

---

## ADR-021 — Establish a reusable playback state core before wiring the engine

**Status:** Accepted
**Date:** 2026-10-17

### Context

The Tauri shell needs an authoritative native playback snapshot and stale-session protection before it can safely reflect actual decoder and device activity. The standalone audio POC is a CLI test harness and must not become the product backend by subprocess coupling.

### Decision

- Start a reusable Rust crate at `crates/player-core` for playback states, track metadata, structured errors, session generations, position tracking, and transition validation.
- Expose a read-only `get_player_snapshot` Tauri command backed by this coordinator.
- Keep playback unavailable until actual native audio integration drives the coordinator; a valid state model alone is not playback.
- Keep `audio-poc/` independent while the native playback engine boundary is designed and extracted incrementally.

### Consequences

- The React UI can query a typed, native-owned state snapshot without owning playback truth.
- Unit tests cover session staleness, transition validity, pause/resume, position clamping, error structure, and stop completion.
- Actual decoder/output lifecycle integration and command/event design remain future work.