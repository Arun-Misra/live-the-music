# LiveTheMusic — Testing and Acceptance Plan

**Purpose:** Define observable pass/fail criteria before implementation. Test results must state the software revision, OS version, device, configuration, and exact test method.

## 1. Test layers

### Unit tests
Use for pure logic:
- Playback state transitions.
- Session ID and stale-result rejection.
- PCM frame-size calculations and buffer alignment.
- Sample-format conversion and clipping behavior.
- Channel mapping.
- Native extraction request/result type validation and stale-request rejection.
- Error-code mapping and log redaction.
- Queue bounds and backpressure policy.

### Component tests
- WASAPI device enumeration and capability probing.
- Stream initialization and teardown.
- Decoder startup, cancellation, seek and end-of-stream.
- Native provider fallback, script-runtime adapter, cancellation and shutdown.
- Tauri command/event contracts.

### Integration tests
- Local fixture → decoder → PCM queue → WASAPI output.
- UI request → Rust core → native extractor → typed result.
- Search → stream resolution → decoder → audio output.
- Extraction-task cancellation while idle and while audio is already playing.
- Frontend reload while playback continues.
- Application shutdown with pending requests and active playback.

### Manual/hardware tests
Some audio properties require actual endpoint hardware and cannot be fully proven by mocks. Record results for the built-in audio endpoint and an external USB DAC where available.

## 2. Audio test fixtures

Create or generate deterministic fixtures with documented origin/license:
- Silence.
- Left-only tone.
- Right-only tone.
- Identical stereo tone.
- Different known tones in left and right channels.
- Impulse/transient signal.
- Low-amplitude and full-scale test signals.
- Generated FLAC fixtures with known left/right signals, including stereo 24-bit / 192 kHz and representative 16/24/32-bit source samples. WAV is not the product playback requirement.

Do not check in copyrighted music or undocumented test media. Keep a fixture manifest with generation parameters, hashes, and licenses.

## 3. Device and format tests

For each test endpoint:
- Record OS version, device identity, driver version if available, connection type, and current Windows mix format.
- Enumerate supported candidates separately from actual stream negotiation. For high-resolution FLAC, probe the exact packed 24-bit integer / 192 kHz / stereo format and verify actual exclusive initialization.
- Attempt shared mode and record whether raw stream properties were requested/applied.
- Attempt exclusive mode only where supported.
- Compare event-driven and polling timing modes where the selected backend exposes both; do not assume one mode is universally better.
- Include the exact WhatsApp screen-share/captured-audio scenario and compare the received recording with local playback; this is a compatibility test, not a presumed audio-engine diagnosis.
- Record source, decoded, requested, and actual stream sample rate, channel count/layout, sample format, valid bits where applicable, and buffer size. Fail rather than silently substitute a different format in the source-native mode.
- Verify stereo channel mapping using diagnostic signals.
- Test device busy, unsupported format, invalid configuration, device removal, and device reappearance.
- Ensure failed initialization returns a useful error and leaves no leaked resource.

Do not infer that a device accepts a format solely because a capability probe returned a positive result. Record actual initialization outcome.

## 4. Playback lifecycle tests

Run each action repeatedly and in quick succession:
- Start → play → pause → resume → stop.
- Start → seek forward → seek backward → resume.
- Play → pause → flush/reset → resume.
- Stop during buffering.
- Seek while decoder is producing data.
- Skip tracks while a previous stream is resolving.
- Close app while output is active.
- Remove output device during playback.
- Change default output device.
- Reopen the same device after a failure.

Pass criteria:
- No deadlock or unbounded wait.
- No stale audio from a prior session after seek/track change.
- No UI state claiming playback when the engine is stopped or failed.
- No silent failure: error is visible in diagnostics and appropriate user-facing state.
- Resources and owned child processes are released on shutdown.

## 5. Long-duration and load tests

- Play a deterministic local fixture for at least 60 minutes during early validation.
- Repeat longer soak testing before release.
- Track underruns, buffer errors, memory, CPU, queue depth, device resets and thread failures.
- Exercise UI animations, navigation, artwork loading and network activity while audio plays.
- Run extraction requests while audio is already playing to confirm isolation.
- Test service failure while a track is buffered/playing; define and verify expected behavior.

Pass criteria must be set after the first baseline measurement. Do not invent a zero-underrun guarantee before understanding the test environment; record any observed underrun and determine whether it is reproducible and attributable.

## 6. Bit-perfect / signal-path verification

A “bit-perfect” label requires a separate acceptance test. At minimum:
1. Document source format and how it is known.
2. Document decoder output format.
3. Document all conversion, gain, DSP, channel mapping and resampling stages.
4. Record the actual device stream format, including whether 24-bit PCM is packed or padded in a 32-bit container.
5. Use a suitable digital loopback or hardware/driver-supported capture method.
6. Compare output to the expected signal with a documented comparison procedure, allowing only explicitly justified differences.
7. State the limitations of the capture method; analog loopback cannot establish exact digital sample equality.
8. Repeat for the claimed device/mode combinations.

Exclusive mode alone, a 24-bit UI badge, or a successful format probe is not proof.

## 7. Native extraction pipeline tests

- Search returns typed results or a typed error from fixtures and supported live smoke tests.
- Metadata lookup handles unknown IDs and malformed payloads.
- Stream resolution handles unavailable tracks, missing formats and upstream changes.
- Player-script discovery/cache and signature/n-parameter transformations have fixture-based tests.
- Provider fallback follows the documented order and preserves the primary failure context.
- Cancellation prevents stale results from changing current playback state.
- Expired stream URLs are detected or handled through the retry policy.
- Malformed/oversized responses and unexpected JSON shapes are rejected safely.
- Logs do not reveal cookies, tokens, request headers, or full signed URLs.
- Audio already playing is not needlessly interrupted by a slow search.
- The optional lossless add-on is not required for anonymous YouTube search/playback to work.
- Add-on search and stream-resolution fixtures cover success, empty results, malformed payloads, ambiguous matches, unsupported quality values, timeout, cancellation and upstream failure.
- Quality preference mapping is explicit and only uses formats the add-on protocol actually reports; source and quality shown to the user match the selected stream.
- Add-on failure falls back according to documented policy without hanging playback or hiding the primary error.
- Add-on signing secrets, response URLs and request headers are absent from logs and diagnostic exports.
- HMAC signing uses the documented canonical message and does not embed a copied legacy default secret in the new source.
- `/manifest.json`, `/search`, and `/stream/{id}` request/response fixtures cover unknown fields, malformed payloads and HTTP errors.
- Stream requests preserve the `X-LW-Intent` distinction and attach required signature headers to add-on-host media URLs.
- DASH cache assembly preserves manifest order, retries transient segment failures, publishes only complete cache entries, and bounds storage by size/age.

Tests should use controlled fixtures/mocks for deterministic behavior plus a small set of real upstream smoke tests. Real upstream tests are inherently volatile and should not be the only gate.

### Add-on and history integration tests

- The add-on can be left unconfigured; YouTube search and playback continue to work.
- Configured add-on URL/secret validation is explicit; credentials are stored separately from ordinary preferences where feasible.
- Local playback history, pending remote YouTube-history entries and remote account history writes are tested as separate responsibilities.
- Remote YouTube history writing is disabled by default, requires explicit opt-in, retries/reporting are observable, and failure never blocks audio output.
- Browser/session-dependent history tests cover signed-out, expired-session, unavailable-browser and duplicate/retry scenarios.

## 8. UI tests

- Loading, empty, success, failure and retry states.
- Keyboard navigation and focus behavior.
- Accessible labels and control semantics.
- Play/pause reflects actual core state.
- UI reload reconnects to current state.
- Rapid repeated clicks do not create duplicate sessions.
- Search responses arriving out of order do not overwrite newer results.
- Slow network/service operations do not freeze the interface.

## 9. Packaging and security tests

- Clean install on a supported Windows environment.
- First launch without preexisting development tools.
- No Kotlin/JVM runtime or extraction daemon is required by the packaged app.
- Uninstall and upgrade do not leave orphaned owned processes.
- No JVM service process is launched or required.
- No secrets appear in bundled assets, command lines, logs or diagnostic exports.
- Tauri capabilities are minimal and cannot expose arbitrary commands or filesystem access.
- Public-distribution license review is deferred unless distribution plans change.

## 10. Test record template

For each manual/hardware test, record:

- Date and app revision:
- OS/build:
- Device and connection:
- Driver version:
- Requested mode/format:
- Actual negotiated mode/format:
- Fixture and hash:
- Steps:
- Expected result:
- Actual result:
- Logs/diagnostics:
- Pass/fail:
- Known limitations / follow-up issue:

## 11. Release quality gates

- [ ] Unit tests pass.
- [ ] Component tests pass.
- [ ] Integration tests pass.
- [ ] Audio lifecycle stress tests pass on primary endpoint.
- [ ] Stereo diagnostic passes on every endpoint included in the support claim.
- [ ] Long-duration test completed and results reviewed.
- [ ] Native extraction cancellation, fallback and stale-response tests pass.
- [ ] Clean install/start/shutdown test passes.
- [ ] License and dependency review complete.
- [ ] No unresolved critical audio, lifecycle, or security issue.
- [ ] All public quality claims are supported by documented tests.

## 12. Native FLAC / high-resolution acceptance gate

- [x] Decode the stereo 24-bit / 192 kHz fixture without resampling or float32 conversion; verify frame count, stereo distinction, packed S24 frame size, and STREAMINFO MD5.
- [x] Decode stereo S16/44.1 kHz and S24/44.1, 48, 96, and 192 kHz fixtures; verify exact source rate/width, frame counts, stereo samples, and STREAMINFO MD5. All five exact formats also complete Realtek exclusive playback.
- [x] Decode a 5 ms / 192 kHz / 24-bit FLAC (960 frames) and run it through Realtek exclusive output; the 1920-frame packet is zero-padded at the tail and playback exits successfully.
- [x] Exercise WASAPI `AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED` at 44.1 kHz; calculate the aligned frame duration and retry with a fresh audio client. Exact S16/44.1 kHz and S24/44.1, 48, 96, and 192 kHz Realtek playback commands all complete.
- [x] Truncate a valid FLAC fixture and verify the decoder returns an error rather than a successful end-of-stream.
- [x] Drop the bounded decoder receiver mid-decode and verify the worker exits rather than blocking indefinitely.
- [x] Feed a mono FLAC fixture to the stereo-only source-native path and verify it is rejected explicitly without downmixing or duplicating channels.
- [x] Run two consecutive short-file exclusive playback starts/stops on Realtek; both commands exit successfully.
- [ ] Test a genuine 32-bit FLAC fixture. The available FFmpeg encoder emits 24-bit FLAC from S32 input and cannot supply this test.
- Verify the decoder's 24-bit samples are packed little-endian, frame-aligned, and preserve the fixture's expected sample values.
- [x] Realtek accepts and initializes the exact 192000 Hz / packed 24-bit integer / stereo exclusive format; the full-buffer write loop and playback command complete successfully. Physical audibility remains to be confirmed.
- If the endpoint rejects the exact source format, playback must stop with a clear error; it must not silently fall back to 48 kHz shared-mode float output.
- Confirm no system-volume changes, channel swaps, or stale samples occur.
- [x] Exclusive event-driven mode writes exactly one full endpoint buffer per event by gathering frames across decoded chunks. Final drain waits for the known duration of the final full buffer because `GetCurrentPadding` is not useful in exclusive event mode.
- A passing playback command is not itself proof of physical audibility or bit-perfect output. Confirm the left/right tones on the physical endpoint and use a digital comparison method before making any bit-perfect claim.
