# Add-on endpoint port audit

Status: endpoint client and desktop settings wiring are implemented and fixture-tested. A live test against the user's actual add-on server is still pending because no server URL/credentials were supplied in this task.

## Legacy desktop contract verified

- The base URL is explicitly configured in `DesktopSettings.addonUrl`; there is no automatic hostname discovery. A base may include a path prefix such as `/a/{token}`.
- `AddonClient.normalizeBase` trims whitespace/trailing slashes and strips a terminal `/manifest.json`.
- Routes are `GET {base}/manifest.json`, `GET {base}/search?q=...&quality=...&atmos=...`, and `GET {base}/stream/{id}?quality=...&atmos=...`.
- Search and stream quality vocabularies are separate. Search maps 24/48 and 24/44.1 to `max`; 24/192 and 24/96 to `hi_res`; CD lossless/Atmos to `lossless`; MP3 to `high`; data saver to `low`.
- Stream requests send `X-LW-Intent: stream` and `User-Agent: LastWave-Player/1.0`.
- Scoped `/a/{token}` requests are signed with HMAC-SHA256 headers `X-LW-TS` and `X-LW-Sign`. The legacy public default key is used when the override is blank; custom private-addon keys override it. CDN media hosts are never sent the add-on signature.
- Health checks try `/manifest.json`, then the legacy low-cost `/search?q=test&quality=lossless&atmos=none` probe if manifest fails.
- Stream locator preference in the legacy resolver is `dataUrl`, then inline `manifestXml` converted to a DASH data URL, then `url`.

## Implemented in desktop-next

- Windows WinHTTP transport issues the real GET requests, sends API signatures and stream headers, checks HTTP status, enforces response-size limits, and uses bounded connection/send/receive timeouts.
- Manifest, search and stream commands now run on Tauri's blocking worker pool rather than blocking the UI thread.
- The frontend now exposes an optional password-masked signing-key field and passes it through health, search and playback. Base URL, custom key, quality and Atmos preference are persisted locally, matching the legacy desktop's settings behaviour.
- The default HMAC key fallback remains active when the custom key field is blank.
- Search result parsing accepts both direct track arrays and the `{ tracks: [...] }` wrapper and skips malformed rows without discarding valid results.
- 24/48 and 24/44.1 search quality mapping was corrected to `max`.
- Compact `feat.` / `ft.` artist-credit splitting was fixed; this also repaired a pre-existing extractor test failure.

## Verification completed

- Extractor: 54 unit tests passed.
- Windows HTTP integration fixtures: 3 tests passed. They exercise manifest/search/stream retrieval, the manifest-failure → test-search health fallback, and an actual signed media download from the add-on host. It starts a local HTTP server and verifies the actual WinHTTP transport connects to manifest, search and stream routes, parses each response, sends the expected quality/Atmos query values, and includes signing plus stream intent/User-Agent headers.
- Tauri: 13 tests passed; `cargo check` passed.
- Frontend: `npm run build` passed.
- No request has yet been made to the user's real configured add-on server. The fixture proves the Windows transport path, not external server availability or that a particular account token/secret is valid.

## Remaining live validation

- Enter the actual add-on base URL in Settings and use **Check connection**.
- If the server uses a private HMAC secret, enter it in the masked signing-secret field.
- Confirm the returned health result, live search rows, and one real stream retrieval/playback.
- If live connection fails, capture the redacted error and endpoint shape (never share the secret or signed URL) and compare it against the local fixture behaviour.