# LiveTheMusic — Architecture

**Status:** Proposed architecture; choices remain subject to proof-of-concept evidence.

## 1. System overview

The target is a native Rust application core in the Tauri process. Kotlin/JVM is not a runtime dependency of LiveTheMusic; the existing Kotlin implementation is a read-only reference for behavior and regression cases.

    ┌───────────────────────────────────────────────────────────────┐
    │                     Tauri Desktop Process                      │
    │  React + TypeScript UI  ◄──── typed commands/events ──────┐   │
    │  Search / Player / Queue / Settings                       │   │
    │                                                           ▼   │
    │  ┌───────────────────────────────────────────────────────────┐│
    │  │                       Rust Core                           ││
    │  │ Playback coordinator │ Queue/state │ Diagnostics          ││
    │  │ Native extractor     │ HTTP/runtime│ Decoder supervisor   ││
    │  │ Stream/file → Demux/decode → Optional conversion          ││
    │  │             → Bounded PCM queue → WASAPI output           ││
    │  └───────────────────────────────────────────────────────────┘│
    └───────────────────────────────────────────────────────────────┘

Extraction runs in Rust behind internal interfaces. JavaScript execution for YouTube player-script transformations, if required, is isolated behind a narrow adapter so the JS engine can be replaced without coupling it to HTTP, playback state, or the UI.

## 2. Component responsibilities

### React + TypeScript UI

Owns rendering, navigation, themes, artwork presentation, controls, accessibility, and user intent. Displays playback state and structured errors from Rust.

Must not decode audio, own a WASAPI client, treat UI state as authoritative playback state, or perform blocking device/network work on the rendering thread.

### Rust application core

Owns the authoritative playback state machine, queue, current session ID, cancellation and stale-result rejection, native extraction orchestration, audio pipeline supervision, device lifecycle, typed errors, diagnostics, and safe shutdown.

The timing-sensitive output path must do bounded work. It must not perform HTTP, extraction, disk access, UI IPC, unbounded blocking waits, or avoidable allocations.

### Audio engine

Keep the engine as a separable Rust module/crate that can be tested without Tauri.

Responsibilities:
1. Enumerate endpoints and distinguish stable device identity from display name.
2. Probe formats and distinguish probe results from actual stream initialization.
3. Open shared or exclusive output only after explicit configuration.
4. Validate frame sizes, channel count, sample format, and buffer sizes.
5. Consume PCM from a bounded queue and handle backpressure.
6. Track stream state and native error codes.
7. Expose counters for underruns, buffer failures, conversions, device changes, and recovery attempts.
8. Release resources predictably on stop, error, and shutdown.

The first implementation should favor a transparent, minimally processed reference path. DSP and volume transformations are later, explicitly enabled features.

### Decoder and stream input

Read stream/file bytes, demultiplex and decode, report source and decoded format metadata, respond to cancellation and seek, and feed PCM into a bounded queue. FLAC is the first local format; use Symphonia provisionally, preserve native integer sample format and sample rate, and do not make WAV the product playback requirement. Network reads, demux, and decode must be separated from the timing-sensitive output loop.

### Rust-native extraction pipeline

Owns search, suggestions, metadata, browse/playlist operations selected for the MVP, stream resolution, source/provider fallback, required request headers, and account/session behavior explicitly approved for personal use. This is a rebuild, not a Kotlin wrapper: the existing implementation is a behavioral reference only.

Suggested internal boundaries:
- HTTP/InnerTube client (timeouts, retries, typed upstream errors, request headers).
- Provider orchestration and fallback policy.
- Player-response and stream-format parser.
- Player-script discovery/cache and signature / n-parameter transformation.
- A narrow JavaScript-runtime adapter if executing extracted player functions is necessary. Compare QuickJS-based options with heavier V8/deno_core options before choosing; do not assume a runtime is lightweight or browser-equivalent without measurement.
- Optional lossless add-on provider isolated behind a typed trait, with search, result matching, quality mapping, stream resolution and cache behavior; ordinary YouTube playback must not require it.
- A separate opt-in YouTube history sink/account-browser adapter for remote play-history writes. Local playback history and pending remote-history queue are separate from this sink.
- Secure credential storage and redacted diagnostics.

Keep the extractor independent from WASAPI and the real-time output path. HTTP, script parsing/execution, retries, add-on calls, and account/history work must never block audio output. Add-on and history integrations must have bounded timeouts, cancellation and redacted diagnostics. Do not copy the old implementation wholesale; map its observable behaviors and build tests around representative fixtures.

### Existing application as reference

The old Kotlin/Compose code remains read-only during the rewrite. Use it to inventory request behavior, fallback order, headers, authentication, parsing edge cases and regression scenarios. Do not launch or bundle a JVM service in the new runtime architecture.

### Tauri boundary

Expose only a narrow, typed set of commands. Emit structured events for playback state, progress, device changes, and errors. Validate inputs and keep permissions/capabilities minimal. A frontend reload must not orphan playback or create duplicate sessions.

## 3. Playback data flow

1. UI requests a search or selects a track.
2. Rust assigns a request ID and invokes the native extractor's typed API for search, metadata, or stream resolution.
3. The provider pipeline returns typed metadata and a stream descriptor, or a typed error.
4. Rust rejects a response that no longer belongs to the current request/session.
5. Rust starts the input/decoder pipeline.
6. Decoder produces PCM with explicit format metadata.
7. Prefer exact source-format output when supported. Any required conversion is explicit, frame-aligned, and tested; no automatic shared-mode fallback may be presented as lossless or bit-perfect.
8. PCM enters a bounded queue.
9. WASAPI output consumes queued frames and submits them to the device.
10. Rust publishes state, progress, output mode, errors, and diagnostics to the UI.

**Extraction does not send PCM through an IPC service.** It resolves and describes the stream; the Rust input/decoder pipeline owns stream reading and decoding, subject to validation of required authentication/header behavior.

### Stream descriptor considerations

May include URL or opaque reference, expiry time when known, required headers or secure session reference, codec/container hints, stable track ID, and request correlation ID.

Do not log full signed URLs or credentials. URLs may contain expiring tokens and must be treated as sensitive.

## 4. Internal module boundaries

No extractor daemon or extraction IPC is planned. Keep internal Rust APIs typed and narrow so components can be tested independently without creating a process boundary.

Requirements:
- Versioned internal request/result types where persisted or externally observable compatibility matters.
- Unique request/correlation IDs for cancellation and diagnostics.
- Timeouts and cancellation for network and script-runtime operations.
- Typed error categories for network, upstream response, parsing, player-script transformation, authentication, unsupported stream and expiry.
- Bounded caches for player scripts and derived transformations, with explicit invalidation.
- Strict input-size limits and defensive parsing of remote responses.
- Secrets and signed URLs redacted by construction.
- Unit tests for provider selection, fallback order, stale requests and error mapping.

Tauri IPC remains only the UI-to-Rust boundary. Do not expose arbitrary HTTP or script-execution primitives to the frontend.

## 5. Playback state model

The initial `crates/player-core` implementation now defines these states: Idle, Resolving, Buffering, Playing, Paused, Seeking, Stopping, Ended, RecoveringDevice, Failed. Its coordinator serializes state transitions, assigns a new session generation, rejects stale-session updates, clamps position to known duration, and carries a stable error code/stage/message. Six unit tests cover the initial contract.

This is the tested state-model foundation, not yet the live playback engine: the Tauri shell currently exposes a read-only snapshot command and remains unable to play audio. The eventual audio engine must drive this coordinator from actual decoder/output lifecycle events.

Rules:
- Pause is distinct from stop.
- Seek invalidates old decoded output.
- Stop cancels extraction/decoder work and releases or resets output according to documented backend semantics.
- Device removal enters explicit recovery or failure state; it must not silently report Playing.
- Every failure includes a stable code, stage, user-safe message, and diagnostic context.
- UI reload asks Rust for current state; it does not restart playback.

## 6. Audio format and bit-perfect semantics

Track these separately:
1. **Source stream format:** container/codec and available source metadata.
2. **Decoded PCM format:** actual sample format, rate, and channel layout from the decoder.
3. **Processing format:** any resampling, channel mapping, gain, or DSP applied.
4. **Device stream format:** format accepted by the actual WASAPI stream.
5. **Verification result:** what was tested, on which device/path, and by what method.

A label such as “24-bit/96 kHz” must identify the stage it describes. Do not infer hardware output from source metadata or a successful format probe.

For 24-bit/192 kHz FLAC, Symphonia's decoder emits left-aligned S32 values; the decode stage must repack those values into signed packed 24-bit PCM without float conversion, preserving the original 24 significant bits. Then attempt the exact 24-bit integer / 192 kHz stereo format in WASAPI exclusive mode; if the endpoint rejects it, report the failure rather than silently resampling or narrowing. In exclusive event-driven mode, each render operation must submit exactly one complete endpoint buffer, even when that requires gathering frames across decoder chunks. If initialization returns `AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED`, obtain the aligned frame count, release the failed audio client, calculate the aligned duration in 100 ns units, and retry with a fresh client. Do not use `GetCurrentPadding` as an end-of-stream drain signal in this mode; wait for the known duration of the final queued buffer.

## 7. Error and observability model

Every error should identify component/stage, operation and request/session ID, stable error code, native HRESULT/OS error where available, device and negotiated format where relevant, retry/recovery possibility, and redacted diagnostic context.

Counters should include:
- Audio underruns and output-buffer failures.
- Device open/close and recovery attempts.
- Requested versus negotiated formats.
- Resampling/conversion decisions.
- Extraction duration by stage, provider/fallback chosen, error class, script-cache hit/miss and cancellation count.
- Decoder startup, seek, and end-of-stream duration.

Logs must be bounded and redact cookies, tokens, signed URLs, and personal data.

## 8. Security and lifecycle

- Keep extraction inside the Rust process; avoid a child JVM and extraction IPC lifecycle.
- Bound background HTTP and script-runtime work, and cancel it on shutdown.
- Avoid public TCP listeners unless a documented requirement justifies them.
- Restrict Tauri capabilities and filesystem access.
- Never place secrets in source files, command-line arguments, crash reports, or logs.
- On shutdown: stop accepting UI actions, cancel extraction and decoder requests, stop/reset output safely, close devices, and flush logs.
- On extraction failure: report a typed error and apply only the documented provider fallback; do not unnecessarily interrupt already buffered audio.
- On UI reload: preserve core state and re-emit a current snapshot.

## 9. Proposed project layout

This is a target layout, not an instruction to create every directory immediately. Create each directory when its phase starts and boundaries are confirmed.

    desktop-next/
    ├── README.md
    ├── PLAN.md
    ├── TODO.md
    ├── ARCHITECTURE.md
    ├── DECISIONS.md
    ├── TESTING.md
    ├── FEATURE_INVENTORY.md
    ├── apps/
    │   └── desktop/                   Tauri + React + TypeScript shell
    ├── crates/
    │   ├── player-core/                   Playback coordinator, state, contracts (initial crate)
    │   ├── livethemusic-audio/            WASAPI output and PCM queue
    │   ├── livethemusic-decoder/          Decoder/input abstraction
    │   └── livethemusic-extractor/        Native HTTP/providers/player-script runtime
    ├── test-assets/
    │   └── README.md                  Fixture sources and licenses
    ├── tests/
    │   ├── audio/
    │   ├── extraction/
    │   ├── integration/
    │   └── manual/
    └── docs/
        ├── troubleshooting.md
        └── packaging.md

## 10. Open architecture questions

1. Can the direct Rust wasapi crate satisfy the required shared/exclusive, raw-property, timing-mode and endpoint-notification behavior on target hardware?
2. Which maintained Rust WASAPI implementation covers the remaining required endpoint operations?
3. Is decoding best integrated through FFmpeg libraries, a subprocess, or a narrower decoder?
3. Which stream requirements need special HTTP headers or session handling?
4. Which JavaScript runtime (if any) best balances player-script compatibility, startup, binary size, and maintenance?
5. What Windows versions and devices are in the support matrix?
6. Which existing desktop features are MVP-critical?
7. What verification equipment/method is available for end-to-end digital output comparison?