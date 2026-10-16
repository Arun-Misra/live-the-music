# LiveTheMusic — Technology Research Notes

**Research date:** 2026-10-16  
**Status:** Preliminary evidence; choices remain provisional until a local proof of concept and license review.

## 1. WASAPI candidate

### Leading candidate: direct Rust wasapi crate

The current docs.rs page for wasapi 0.26.0 describes safe Rust bindings for Windows WASAPI and lists:
- Shared and exclusive playback.
- Event-driven and polled buffering.
- Loopback capture.
- Volume/device notifications and default-device changes.
- Exclusive-format probing and driver capability reads.

Sources:
- https://docs.rs/wasapi/latest/wasapi/
- https://docs.rs/wasapi/latest/wasapi/struct.AudioClient.html
- https://github.com/HEnquist/wasapi-rs

This is the closest match to the Windows-first proof of concept because it exposes WASAPI concepts directly instead of hiding them behind a cross-platform stream abstraction.

### Comparison candidate: CPAL

CPAL is an actively maintained cross-platform audio I/O library, with Windows WASAPI as its Windows backend:
- https://github.com/RustAudio/cpal
- https://github.com/RustAudio/cpal/releases

However, the current CPAL repository's open work included an opt-in WASAPI exclusive-output feature. Do not assume the exact released CPAL version meets the project's exclusive-mode requirements without testing that version. CPAL remains a candidate if shared-mode output and future cross-platform portability outweigh low-level WASAPI control.

### Provisional decision

Use wasapi as the first crate to evaluate in a standalone proof of concept; do not finalize it until the crate builds on the target Windows toolchain and passes hardware tests. Keep CPAL as a comparison, not a presumed equivalent.

The proof of concept must test:
1. Shared mode with event-driven buffering.
2. Shared mode with polling if the crate exposes both.
3. Exclusive mode with event-driven and polling modes where supported.
4. Device enumeration, default-device change, device removal and reopen.
5. Actual stream format, buffer size, channel ordering, error propagation and cancellation.
6. Built-in Realtek analog output and the external USB DAC when available.
7. Left-only, right-only, stereo, silence and generated FLAC fixtures, including 24-bit / 192 kHz.
8. The WhatsApp screen-share/capture comparison as a separate compatibility scenario.

Do not treat event mode as automatically superior. The crate docs note device-specific exclusive-mode limitations, including stuttering with some standard Windows USB audio drivers in exclusive event mode; polling may be more compatible but less efficient. Record the exact endpoint, mode and timing mode for each result.

### Important distinction: shared raw stream vs exclusive mode

The current native C implementation only requests AudioCategory_Media and AUDCLNT_STREAMOPTIONS_RAW when the environment variable LASTWAVE_WASAPI_RAW=1 is set; it is not enabled by default. If requested, the code attempts IAudioClient2_SetClientProperties before initialization. A failure is logged and playback continues with ordinary shared mode. The default shared path uses AUDCLNT_SHAREMODE_SHARED with AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM and AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY; exclusive mode is a separate branch with its own format and buffer negotiation.

Therefore:
- RAW is not synonymous with exclusive mode.
- The default shared path uses Windows shared-engine conversion/resampling behavior.
- The exclusive branch checks format support, requests a 200 ms target buffer and uses polled padding rather than event callbacks.
- Neither RAW nor exclusive mode alone proves bit-perfect output or improved screen-share capture.
- The crate documentation exposes AudioClientProperties and set_properties, including StreamOption::Raw. The POC should still verify the exact pinned version, whether the endpoint accepts the request, and what observable difference it makes; do not infer audio quality from the option name.

## 2. Tauri Windows development requirements

Tauri's current Windows prerequisites list Microsoft C++ Build Tools with the Desktop development with C++ workload, Rust using the MSVC toolchain, and Microsoft Edge WebView2. Node.js is needed for a JavaScript frontend such as React. WebView2 is already installed on supported modern Windows installations in many cases, but packaging must still account for runtime availability.

Sources:
- https://tauri.app/start/prerequisites/
- https://v2.tauri.app/start/prerequisites/
- https://github.com/MicrosoftDocs/windows-dev-docs/blob/docs/hub/dev-environment/rust/setup.md

At the initial research stage, no dependency installation or environment change was made. A subsequent read-only check verified Rust stable/MSVC is now installed (details in Section 7). No project dependencies have been added and no persistent environment settings have been changed. Before scaffolding, verify the exact crate API/version; do not install or upgrade additional tools without authorization.

## 3. Extraction rebuild direction

The old application currently relies on NewPipeExtractor and InnerTubeX for parts of its extraction chain, alongside direct InnerTube requests, an optional lossless add-on, and account/session/browser-backed behavior. These dependencies are useful inventory evidence, but the new application target is a native Rust extraction pipeline; Kotlin/JVM, NewPipeExtractor and InnerTubeX are not planned runtime dependencies.

Implementation research should focus on:
- Rust HTTP and async client options for InnerTube requests, timeouts, cancellation and response handling.
- Robust parsing of search/player/browse payloads and stream descriptors.
- Player-script discovery and transformation for signature and n-parameter behavior.
- Whether actual player-script execution is required, and which JS runtime offers adequate compatibility at acceptable size/startup cost. QuickJS-based options and V8/deno_core are candidates to compare, not preselected solutions.
- Typed provider traits and explicit fallback order for direct InnerTube, optional add-on behavior, and other independently implemented fallbacks.
- Secure credential/session handling and redaction of cookies, tokens, signed URLs and request headers.

YouTube extraction is undocumented and upstream behavior changes. A native implementation avoids a JVM daemon but increases initial implementation and maintenance work. Use fixture-driven tests and stage scope: unauthenticated search-to-play first, then separately evaluate authenticated accounts, PO-token/BotGuard and browser-backed history/shelves.

The previous NewPipeExtractor/InnerTubeX license notes remain historical dependency inventory, not an instruction to bundle those libraries. Because this is a personal-use build, public-distribution licensing review is not a current implementation gate. Revisit only if distribution plans change.

## 4. FFmpeg integration and distribution

FFmpeg's official legal page states that the base project is generally LGPL v2.1-or-later, while enabling optional GPL components changes the applicable license; nonfree build options create additional restrictions. The exact configuration and included components matter.

Sources:
- https://www.ffmpeg.org/legal.html
- https://ffmpeg.org/download.html

The current desktop implementation launches FFmpeg as a subprocess. FfmpegLocator checks, in order, the configured path, LASTWAVE_FFMPEG, PATH, and known WinGet directories; the inspected locator does not itself bundle an FFmpeg binary. StreamInput also supports decoding inline base64 DASH manifests into a URL or temporary MPD file.

Provisional approach:
- For the isolated audio POC, use the generated local FLAC fixture for decoder/output validation. FFmpeg is used only to generate synthetic test assets, not as the initial runtime decoder.
- Select subprocess versus library integration only after codec/seek/latency needs and test fixtures are documented.
- If distributing FFmpeg, identify the exact build, configure flags, enabled codecs/filters, source offer/notice obligations and update process. Do not assume every third-party Windows build has the same license configuration.

## 5. Current-source findings that affect the design

- Current source-to-device path is: provider URL and request headers → FFmpeg subprocess → decoded PCM → frame-aligned/bounded buffering → WASAPI JNI/native DLL, with Java Sound fallback.
- Stream quality metadata describes the selected source/master; it is not proof of the physical DAC's effective resolution.
- Current WASAPI shared initialization requests automatic PCM conversion and default-quality sample-rate conversion; exclusive initialization requests a format directly and uses a polling buffer path.
- The existing account/session model includes cookies, OAuth tokens, Last.fm credentials and add-on secrets in a JSON settings model. The rewrite should separate secrets from ordinary preferences.
- YouTube Music history and personalized shelves use a WebView2-backed helper and are separate from ordinary stream extraction; they should not be allowed to block the audio path.

These are source-level observations, not runtime validation.

## 6. Research-backed gates

Before implementation:
- [x] Confirm Rust stable/MSVC, installed MSVC C++ toolchain, Node and WebView2 versions without installing anything. A follow-up workspace-shell check on 2026-10-16 confirms `rustc` and `cargo` resolve by name.
- [ ] Pin a candidate WASAPI crate version and verify its exact API/version compatibility; device behavior remains untested.
- [ ] Build the smallest standalone audio POC and test real endpoints.
- [ ] Compare Rust HTTP/async clients and JS-runtime options against representative YouTube player scripts and measured startup/binary size.
- [ ] Build fixture-driven tests for native response parsing, signature/n-parameter transformations, fallback order and expiry.
- [ ] Decide whether FFmpeg is user-provided or locally available and document the chosen integration; public redistribution review is deferred for personal use.

## 7. Read-only development environment snapshot

The initial read-only check on 2026-10-16 preceded the user's Rust installation. A follow-up check now confirms:
- Node.js v24.20.0.
- npm 11.19.0.
- Microsoft Edge WebView2 Runtime 152.0.4191.66 (from the earlier environment check).
- rustc 1.99.1 (2026-10-13).
- cargo 1.99.1 (2026-08-27).
- Active Rust toolchain: stable-x86_64-pc-windows-msvc.
- Installed Rust target: x86_64-pc-windows-msvc.
- MSVC compiler 19.50.35730 (x64), verified previously through the Visual Studio x64 environment.

Rust executables are present at `C:\\Users\\kanha\\.cargo\\bin\\rustc.exe` and `C:\\Users\\kanha\\.cargo\\bin\\cargo.exe`. A fresh workspace-shell check on 2026-10-16 confirmed that bare `rustc --version` and `cargo --version` both succeed (Rust/Cargo 1.99.1). No PATH or other persistent environment settings were changed by the check. No wasapi dependency or project source has been created by this check. Git status reports `desktop/` as one untracked directory and does not isolate `desktop-next` from the old desktop files; do not use Git cleanup/reset operations.

## 8. Logging and privacy requirement from source inspection

The current desktop's FFmpeg engine logs a truncated joined command line. Since the command includes stream input and may include request headers, the truncated output can potentially contain signed URLs or request values. This is a source-level risk, not evidence that a particular credential was logged. The rewrite should log argument categories, sanitized host/format metadata, and correlation IDs rather than raw command-line text; headers and signed URLs must be redacted by construction.

## 8. Additional source audit findings

### WASAPI error visibility

The current native output opens the default render endpoint with the console role and falls back to the multimedia role; it does not select a named endpoint in the inspected open path. The shared path uses Windows auto-conversion/resampling flags; the exclusive path uses format probing and polling.

Several operations in the current C write/lifecycle path do not consistently propagate HRESULT failures:
- wasapi_write ignores the HRESULT from IAudioClient_GetCurrentPadding; the zero-initialized padding can then make the code act as though the buffer were empty.
- IAudioRenderClient_GetBuffer failure results in no frames being accepted, without recording the HRESULT at that point.
- IAudioRenderClient_ReleaseBuffer HRESULT is ignored.
- wasapi_drain breaks on a failed GetCurrentPadding call and returns success after the loop, so a padding-query failure can look like a successful drain.
- wasapi_flush and wasapi_close ignore the result of IAudioClient_Stop; close also ignores the reset result.
- wasapi_available maps a padding-query failure to zero available bytes, indistinguishable from an ordinarily full buffer at the API boundary.

These are inspection findings, not a claim that any one caused the previously observed timeouts. The new audio POC should preserve native HRESULTs and map them to typed errors rather than silently converting failures into zero progress or success.

### Diagnostics redaction risk in the existing source

The current FFmpeg engine logs the first 400 characters of the full joined process command. The command may contain a signed stream URL and a -headers argument with request headers; because the header argument is assembled before the input URL, long or sensitive values can enter that log prefix. This is a source-level exposure risk; it does not prove a particular user's token or cookie was actually emitted in a specific log.

For LiveTheMusic, construct a safe diagnostic summary from allowlisted fields (executable identity, operation, output format, sample rate, channel count and redacted argument categories). Never log the raw command, signed URLs, request headers, cookies, OAuth tokens, add-on secrets or Last.fm credentials.

### Last.fm behavior and UI call-site gap

The existing scrobble threshold is min(duration × configured percentage, 4 minutes), with a 30-second floor; the default percentage is 50%, and the configured percentage is clamped to 25–90%. A skipped track may be submitted after at least 30 seconds of accumulated playback. The reporter has a setLoved helper and the provider maps it to track.love / track.unlove, but a workspace search found no call site for LastFmReporter.setLoved and no lastFmReporter.setLoved invocation. Treat the UI-facing love/unlove behavior as unverified, not as an available feature to promise in the rewrite.

## 9. wasapi API check (2026-10-16)

The current docs.rs crate landing page reports wasapi 0.26.0 and describes shared/exclusive playback, event-driven and polled buffering, loopback capture, device notifications, exclusive-format probing and raw COM access. The AudioClient API documented by docs.rs exposes initialize_client, get_buffer_size, get_current_padding, get_available_space_in_frames, get_mixformat, get_sharemode, get_timing_mode, set_properties, start_stream, stop_stream and reset_stream. The StreamMode documentation describes four combinations: PollingShared, PollingExclusive, EventsShared and EventsExclusive. AudioClientProperties supports setting a stream category and a StreamOption such as Raw.

Sources:
- https://docs.rs/wasapi/latest/wasapi/
- https://docs.rs/wasapi/latest/wasapi/struct.AudioClient.html
- https://docs.rs/wasapi/latest/wasapi/enum.StreamMode.html
- https://docs.rs/wasapi/latest/wasapi/struct.AudioClientProperties.html
- https://docs.rs/wasapi/latest/wasapi/enum.StreamOption.html
- https://github.com/HEnquist/wasapi-rs

Important version caveat: the crate landing page search result reports 0.26.0, while some indexed method pages still identify themselves as 0.25.0 (and the StreamOption page as 0.24.0). Treat 0.26.0 as the leading candidate, not a locked dependency, until the exact crate archive/API is checked locally and compiled. Do not write against a method signature based only on mismatched docs pages.

The API appears to provide fallible Result-returning calls for key operations such as current padding, buffer size, format probing and stream lifecycle, which is directionally suitable for typed error propagation. This still requires a compile-time and runtime POC; documentation alone does not prove the required device-notification or raw-property path behaves correctly on the target endpoints.

## 10. Native FLAC decoding and high-resolution output (2026-10-16)

Symphonia 0.6.1 is now fetched and locked as the native Rust FLAC decoder. Its API differs materially from the 0.5.x examples: it uses audio-specific codec parameters and decoder options, `GenericAudioBufferRef`, `TrackType`, and a probe API that returns optional packets at end-of-stream. `cargo check --locked` passes after adapting the integration. The FLAC decoder internally emits S32 samples and left-aligns sub-32-bit source samples, so the POC explicitly shifts and packs 16/24-bit source samples back to their encoded widths rather than assuming an S24 variant is returned. The synthetic 24-bit/192 kHz fixture decodes with the expected frame count and passes the FLAC STREAMINFO MD5 verification. Additional 16-bit/44.1 kHz and 24-bit/96 kHz fixtures pass rate/width, frame-count, stereo-sample, and STREAMINFO MD5 checks. A 5 ms / 24-bit / 192 kHz file also completes playback with a zero-filled tail, and truncated input returns an explicit decoder error (26 tests total, including bounded-worker cancellation, explicit mono-layout rejection without conversion, and aligned-buffer duration calculations). The installed FFmpeg FLAC encoder reports S16 and S32 input formats but encoded the S32-input fixture as 24-bit FLAC, so it has not supplied a genuine 32-bit test asset.

The initial playback path preserves stereo 16/24/32-bit integer PCM and the source sample rate. The generated 24-bit/192 kHz fixture passes decoder-side frame-count, channel-separation, packed-byte-size, and STREAMINFO MD5 checks. The initial `0x88890016` (`AUDCLNT_E_BUFFER_SIZE_ERROR`) was caused by violating the exclusive event-driven packet-size contract: each `GetBuffer`/`ReleaseBuffer` operation must cover exactly the entire endpoint buffer. The player now gathers frames across decoded FLAC chunks and performs one full-buffer write per event. On Realtek, the exact packed 24-bit/192 kHz format initializes, playback completes, and the decoder reports zero starvation observations. Physical audibility and digital bit-perfect verification remain pending.

Important WASAPI caveats: do not use an ambiguous 24-bit WAVEFORMATEX fallback that could confuse packed 24-bit samples with 24 valid bits in a 32-bit container. Probe and initialize packed 24-bit integer PCM at 192000 Hz, then record the accepted stream mode and format. Microsoft documents that exclusive event-driven rendering requires each packet to equal the complete endpoint buffer and that `GetCurrentPadding` is generally not useful for this mode (https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudiorenderclient-getbuffer and https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudioclient-getcurrentpadding). The exact-format Realtek playback commands now complete for S16/44.1 kHz and packed S24 at 44.1, 48, 96, and 192 kHz. The 44.1 kHz initialization first returned `0x88890019` (`AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED`); the implementation now follows Microsoft's retry sequence using the aligned frame count and a fresh audio client. See the official [IAudioClient::Initialize documentation](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudioclient-initialize). Physical audibility remains unconfirmed. The USB DAC remains untested.

References:
- https://docs.rs/symphonia/latest/symphonia/index.html
- https://docs.rs/symphonia-core/latest/symphonia_core/audio/sample/index.html
- https://docs.rs/wasapi/latest/wasapi/struct.AudioClient.html
- https://github.com/HEnquist/wasapi-rs/issues/62
