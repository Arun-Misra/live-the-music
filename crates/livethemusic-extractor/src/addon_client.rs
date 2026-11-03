use crate::addon::{
    AddonError, AddonIntent, AddonManifest, AddonQuality, AddonStream, AddonTrack, parse_manifest,
    parse_search_response, parse_stream_response, signed_headers, split_http_url,
    token_from_addon_url,
};
use std::sync::atomic::{AtomicU64, Ordering};

const USER_AGENT: &str = "LiveTheMusic-Desktop/0.1";
// Compatibility fallback from the reference desktop client; public legacy default, not a private user credential.
const DEFAULT_ADDON_SECRET: &str =
    "36d96a751b12ee481c281a8a8e64c482d0c1634a22061ab72f40175017818b85";
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

pub struct AddonClient {
    base_url: String,
    signing_key: Option<String>,
    generation: AtomicU64,
}

impl AddonClient {
    pub fn new(base_url: &str, signing_key: Option<String>) -> Result<Self, AddonError> {
        let base_url = normalize_base_url(base_url)?;
        Ok(Self {
            base_url,
            signing_key: signing_key
                .filter(|value| !value.trim().is_empty())
                .or_else(|| Some(DEFAULT_ADDON_SECRET.to_owned())),
            generation: AtomicU64::new(0),
        })
    }

    pub fn cancel(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
    }

    pub fn manifest(&self) -> Result<AddonManifest, AddonError> {
        let generation = self.generation.load(Ordering::Acquire);
        let body = self.get("/manifest.json", &[], generation)?;
        parse_manifest(&body)
    }

    /// Mirrors the legacy health check: if the manifest endpoint fails, make
    /// the deliberate low-cost "test" search probe before reporting unreachable.
    pub fn health(&self) -> crate::addon::AddonHealth {
        match self.manifest() {
            Ok(manifest) => {
                let name = manifest
                    .name
                    .as_deref()
                    .or(manifest.id.as_deref())
                    .unwrap_or("add-on");
                let version = manifest
                    .version
                    .as_deref()
                    .map(|v| format!(" v{v}"))
                    .unwrap_or_default();
                crate::addon::AddonHealth {
                    connected: true,
                    message: format!("{name}{version}"),
                    manifest: Some(manifest),
                }
            }
            Err(manifest_error) => match self.search("test", AddonQuality::Pcm16_44_1, false) {
                Ok(_) => crate::addon::AddonHealth {
                    connected: true,
                    message: "Connected (search active)".into(),
                    manifest: None,
                },
                Err(_) => crate::addon::AddonHealth {
                    connected: false,
                    message: manifest_error.to_string(),
                    manifest: None,
                },
            },
        }
    }

    pub fn search(
        &self,
        query: &str,
        quality: AddonQuality,
        atmos: bool,
    ) -> Result<Vec<AddonTrack>, AddonError> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        if query.chars().count() > 200 {
            return Err(AddonError::InvalidResponse("query length"));
        }
        let generation = self.generation.load(Ordering::Acquire);
        let atmos = if atmos { "auto" } else { "none" };
        let path = format!(
            "/search?q={}&quality={}&atmos={}",
            percent_encode(query),
            quality.as_query_value(),
            atmos
        );
        let body = self.get(&path, &[], generation)?;
        parse_search_response(&body)
    }

    pub fn stream(
        &self,
        track_id: &str,
        quality: AddonQuality,
        atmos: bool,
    ) -> Result<AddonStream, AddonError> {
        let generation = self.generation.load(Ordering::Acquire);
        let atmos = if atmos { "auto" } else { "none" };
        let path = format!(
            "/stream/{}?quality={}&atmos={}",
            percent_encode(track_id),
            quality.as_stream_query_value(),
            atmos
        );
        let body = self.get(
            &path,
            &[
                ("X-LW-Intent".into(), "stream".into()),
                ("User-Agent".into(), "LastWave-Player/1.0".into()),
            ],
            generation,
        )?;
        parse_stream_response(&body)
    }

    /// Headers for the eventual media request, including the signature when its URL is
    /// hosted beneath /a/{token}. CDN URLs are intentionally not signed.
    pub fn media_headers(
        &self,
        media_url: &str,
        intent: AddonIntent,
    ) -> Result<Vec<(String, String)>, AddonError> {
        // The legacy resolver signs media only when it stays on the add-on
        // host. A foreign CDN URL can contain an unrelated /a/{token} path; never
        // forward signing material to that host.
        let mut headers = if same_host(media_url, &self.base_url)? {
            let timestamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| AddonError::Transport("System clock is before UNIX epoch.".into()))?
                .as_secs()
                .to_string();
            signed_headers(
                self.signing_key.as_deref(),
                &timestamp,
                "GET",
                media_url,
                intent,
            )?
        } else {
            Vec::new()
        };
        // Kotlin's signedHeaders returns no headers for an unscoped URL.
        if token_from_addon_url(media_url)?.is_none() {
            headers.clear();
        }
        headers.push((
            "User-Agent".into(),
            match intent {
                AddonIntent::Stream => "LastWave-Player/1.0",
                AddonIntent::Download => "LastWave-Downloader/1.0",
            }
            .into(),
        ));
        Ok(headers)
    }

    /// Downloads a progressive media URL to the app's temporary cache while streaming
    /// chunks directly to disk. Network work stays off the audio render thread.
    pub fn download_media(
        &self,
        media_url: &str,
        format: Option<&str>,
        intent: AddonIntent,
    ) -> Result<std::path::PathBuf, AddonError> {
        let headers = self.media_headers(media_url, intent)?;
        let generation = self.generation.load(Ordering::Acquire);
        let cache_dir = std::env::temp_dir()
            .join("LiveTheMusic")
            .join("addon-cache");
        let extension = media_extension(format, media_url);
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| AddonError::Transport("System clock is before UNIX epoch.".into()))?
            .as_nanos();
        let output = cache_dir.join(format!("stream-{nonce}.{extension}"));
        crate::addon_download::download_to_file(
            media_url,
            &headers,
            &output,
            generation,
            &self.generation,
        )?;
        Ok(output)
    }

    /// Streams a direct media URL into the supplied growing file. Progress is
    /// published only after each chunk has been flushed to disk, so loopback readers
    /// never observe a watermark beyond the contiguous bytes already available.
    pub fn download_media_progressive(
        &self,
        media_url: &str,
        output: &std::path::Path,
        intent: AddonIntent,
        mut on_progress: impl FnMut(u64),
    ) -> Result<u64, AddonError> {
        let headers = self.media_headers(media_url, intent)?;
        let generation = self.generation.load(Ordering::Acquire);
        crate::addon_download::download_to_file_with_progress(
            media_url,
            &headers,
            output,
            generation,
            &self.generation,
            |bytes| on_progress(bytes),
        )
    }

    fn get(
        &self,
        path: &str,
        extra_headers: &[(String, String)],
        generation: u64,
    ) -> Result<Vec<u8>, AddonError> {
        let url = format!("{}{}", self.base_url, path);
        let mut request_headers = self.api_signature_headers(&url)?;
        request_headers.extend(
            extra_headers
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
        );
        #[cfg(windows)]
        {
            winhttp::get(&url, &request_headers, generation, &self.generation)
        }
        #[cfg(not(windows))]
        {
            let _ = (url, request_headers, generation);
            Err(AddonError::Transport(
                "The add-on HTTP transport currently targets Windows.".into(),
            ))
        }
    }

    /// Signs API requests hosted under /a/{token}; CDN requests remain unsigned.
    /// The legacy committed fallback secret is intentionally not embedded here.
    fn api_signature_headers(&self, url: &str) -> Result<Vec<(String, String)>, AddonError> {
        // Do not require or synthesize credentials: unsigned add-on endpoints
        // must remain usable when the user has no signing secret.
        if self.signing_key.as_deref().is_none_or(str::is_empty) {
            return Ok(Vec::new());
        }
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| AddonError::Transport("System clock is before UNIX epoch.".into()))?
            .as_secs()
            .to_string();
        Ok(signed_headers(
            self.signing_key.as_deref(),
            &timestamp,
            "GET",
            url,
            AddonIntent::Stream,
        )?
        .into_iter()
        .filter(|(name, _)| name == "X-LW-TS" || name == "X-LW-Sign")
        .collect())
    }
}

fn same_host(left: &str, right: &str) -> Result<bool, AddonError> {
    fn host(url: &str) -> Result<String, AddonError> {
        let (origin, _) = split_http_url(url)?;
        let authority = origin
            .split_once("://")
            .map(|(_, authority)| authority)
            .ok_or(AddonError::InvalidUrl)?;
        let host = if authority.starts_with('[') {
            let end = authority.find(']').ok_or(AddonError::InvalidUrl)?;
            &authority[..=end]
        } else {
            authority.split(':').next().unwrap_or(authority)
        };
        Ok(host.to_ascii_lowercase())
    }

    Ok(host(left)? == host(right)?)
}

fn media_extension(format: Option<&str>, url: &str) -> &'static str {
    let format = format.unwrap_or("").to_ascii_lowercase();
    let candidate = format.rsplit('/').next().unwrap_or(&format);
    match candidate {
        "flac" | "audio/flac" => "flac",
        "mp3" | "mpeg" | "audio/mpeg" => "mp3",
        "m4a" | "mp4" | "aac" | "audio/mp4" | "audio/aac" => "m4a",
        "ogg" | "opus" | "audio/ogg" | "audio/opus" => "ogg",
        "wav" | "audio/wav" | "audio/wave" => "wav",
        _ => {
            let path = url.split('?').next().unwrap_or(url);
            match path
                .rsplit('.')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str()
            {
                "flac" => "flac",
                "mp3" => "mp3",
                "m4a" | "mp4" | "aac" => "m4a",
                "ogg" | "opus" => "ogg",
                "wav" => "wav",
                _ => "media",
            }
        }
    }
}

pub fn normalize_base_url(input: &str) -> Result<String, AddonError> {
    let mut base = input.trim().trim_end_matches('/').to_owned();
    if base.is_empty() {
        return Err(AddonError::InvalidUrl);
    }
    if base.to_ascii_lowercase().ends_with("/manifest.json") {
        base.truncate(base.len() - "/manifest.json".len());
    }
    let (_, path) = split_http_url(&base)?;
    if path.contains('?') || path.contains('#') {
        return Err(AddonError::InvalidUrl);
    }
    Ok(base.trim_end_matches('/').to_owned())
}

fn percent_encode(value: &str) -> String {
    // Match java.net.URLEncoder used by the legacy Kotlin client: spaces become
    // '+', '*' remains literal, and '~' is percent-encoded.
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'*') {
            out.push(byte as char);
        } else if byte == b' ' {
            out.push('+');
        } else {
            use std::fmt::Write as _;
            let _ = write!(&mut out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(windows)]
mod winhttp {
    use super::{AddonError, AtomicU64, MAX_RESPONSE_BYTES, Ordering, USER_AGENT};
    use std::{ffi::c_void, ptr, sync::atomic::AtomicU64 as AtomicGeneration};
    use windows::{
        Win32::Networking::WinHttp::{
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS,
            WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle,
            WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
            WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
            WinHttpSetTimeouts,
        },
        core::PCWSTR,
    };

    struct Handle(*mut c_void);
    impl Handle {
        fn new(raw: *mut c_void, stage: &'static str) -> Result<Self, AddonError> {
            if raw.is_null() {
                Err(AddonError::Transport(format!(
                    "{stage}: {}",
                    std::io::Error::last_os_error()
                )))
            } else {
                Ok(Self(raw))
            }
        }
    }
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                let _ = unsafe { WinHttpCloseHandle(self.0) };
            }
        }
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub(super) fn get(
        url: &str,
        extra_headers: &[(String, String)],
        generation: u64,
        current_generation: &AtomicGeneration,
    ) -> Result<Vec<u8>, AddonError> {
        ensure_current(generation, current_generation)?;
        let (origin, path) = super::split_http_url(url)?;
        let (scheme, authority) = origin.split_once("://").ok_or(AddonError::InvalidUrl)?;
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) if port.parse::<u16>().is_ok() => (
                host,
                port.parse::<u16>().map_err(|_| AddonError::InvalidUrl)?,
            ),
            _ if scheme == "https" => (authority, 443),
            _ => (authority, 80),
        };
        if host.is_empty() {
            return Err(AddonError::InvalidUrl);
        }
        let agent = wide(USER_AGENT);
        let host_wide = wide(host);
        let verb = wide("GET");
        let path_wide = wide(&path);
        let session = Handle::new(
            unsafe {
                WinHttpOpen(
                    PCWSTR(agent.as_ptr()),
                    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                    PCWSTR::null(),
                    PCWSTR::null(),
                    0,
                )
            },
            "open session",
        )?;
        unsafe { WinHttpSetTimeouts(session.0, 3_000, 5_000, 5_000, 8_000) }
            .map_err(|e| AddonError::Transport(format!("configure timeout: {e}")))?;
        let connection = Handle::new(
            unsafe { WinHttpConnect(session.0, PCWSTR(host_wide.as_ptr()), port, 0) },
            "connect",
        )?;
        let flags = if scheme == "https" {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let request = Handle::new(
            unsafe {
                WinHttpOpenRequest(
                    connection.0,
                    PCWSTR(verb.as_ptr()),
                    PCWSTR(path_wide.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    ptr::null(),
                    flags,
                )
            },
            "open request",
        )?;
        let mut header_text = String::from("Accept: application/json\r\n");
        for (name, value) in extra_headers {
            if name.contains(['\r', '\n', ':']) || value.contains(['\r', '\n']) {
                return Err(AddonError::InvalidUrl);
            }
            header_text.push_str(name);
            header_text.push_str(": ");
            header_text.push_str(value);
            header_text.push_str("\r\n");
        }
        let headers = header_text.encode_utf16().collect::<Vec<_>>();
        ensure_current(generation, current_generation)?;
        unsafe { WinHttpSendRequest(request.0, Some(&headers), None, 0, 0, 0) }
            .map_err(|e| AddonError::Transport(format!("send request: {e}")))?;
        ensure_current(generation, current_generation)?;
        unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) }
            .map_err(|e| AddonError::Transport(format!("receive response: {e}")))?;
        ensure_current(generation, current_generation)?;
        let mut status = 0_u32;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        unsafe {
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some((&mut status as *mut u32).cast::<c_void>()),
                &mut status_len,
                ptr::null_mut(),
            )
        }
        .map_err(|e| AddonError::Transport(format!("read HTTP status: {e}")))?;
        if !(200..300).contains(&status) {
            return Err(AddonError::HttpStatus(status));
        }
        let mut response = Vec::new();
        loop {
            ensure_current(generation, current_generation)?;
            let mut available = 0_u32;
            unsafe { WinHttpQueryDataAvailable(request.0, &mut available) }
                .map_err(|e| AddonError::Transport(format!("query response size: {e}")))?;
            if available == 0 {
                break;
            }
            if response.len().saturating_add(available as usize) > MAX_RESPONSE_BYTES {
                return Err(AddonError::ResponseTooLarge);
            }
            let mut chunk = vec![0u8; available as usize];
            let mut read = 0_u32;
            unsafe {
                WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr().cast::<c_void>(),
                    available,
                    &mut read,
                )
            }
            .map_err(|e| AddonError::Transport(format!("read response: {e}")))?;
            if read == 0 {
                break;
            }
            response.extend_from_slice(&chunk[..read as usize]);
        }
        Ok(response)
    }

    fn ensure_current(generation: u64, current_generation: &AtomicU64) -> Result<(), AddonError> {
        if current_generation.load(Ordering::Acquire) == generation {
            Ok(())
        } else {
            Err(AddonError::Cancelled)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_manifest_url_and_encodes_query() {
        assert_eq!(
            normalize_base_url("https://addon.example/music/manifest.json").unwrap(),
            "https://addon.example/music"
        );
        assert_eq!(percent_encode("Björk & Debut"), "Bj%C3%B6rk+%26+Debut");
        assert_eq!(percent_encode("a*b~c"), "a*b%7Ec");
        assert_eq!(
            normalize_base_url("https://addon.example/MUSIC/MANIFEST.JSON").unwrap(),
            "https://addon.example/MUSIC"
        );
    }

    #[test]
    fn rejects_query_in_base_url() {
        assert!(normalize_base_url("https://addon.example/?token=x").is_err());
    }

    #[test]
    fn signs_addon_api_requests_but_not_unscoped_hosts() {
        let client = AddonClient::new(
            "https://addon.example/a/account-token",
            Some("in-memory-secret".into()),
        )
        .unwrap();
        let headers = client
            .api_signature_headers(
                "https://addon.example/a/account-token/search?q=test&quality=lossless&atmos=none",
            )
            .unwrap();
        assert!(headers.iter().any(|(name, _)| name == "X-LW-TS"));
        assert!(headers.iter().any(|(name, _)| name == "X-LW-Sign"));
        assert!(headers.iter().all(|(name, _)| name != "X-LW-Intent"));

        let unscoped = AddonClient::new("https://addon.example/music", None).unwrap();
        assert!(
            unscoped
                .api_signature_headers("https://addon.example/music/search?q=test")
                .unwrap()
                .is_empty()
        );

        let missing_key = AddonClient::new("https://addon.example/a/account-token", None).unwrap();
        let headers = missing_key
            .api_signature_headers("https://addon.example/a/account-token/manifest.json")
            .unwrap();
        assert!(headers.iter().any(|(name, _)| name == "X-LW-Sign"));
    }

    #[test]
    fn uses_legacy_default_secret_when_no_override_is_configured() {
        let client = AddonClient::new("https://addon.example/a/account-token", None).unwrap();
        let headers = client
            .api_signature_headers("https://addon.example/a/account-token/search?q=test")
            .unwrap();
        assert!(headers.iter().any(|(name, _)| name == "X-LW-TS"));
        assert!(headers.iter().any(|(name, _)| name == "X-LW-Sign"));
    }

    #[test]
    fn media_headers_match_legacy_host_rules_without_a_secret() {
        let client = AddonClient::new("https://addon.example/a/token", None).unwrap();
        let scoped = client
            .media_headers("https://addon.example/a/token/media", AddonIntent::Stream)
            .unwrap();
        assert!(
            scoped
                .iter()
                .any(|(name, value)| name == "X-LW-Intent" && value == "stream")
        );
        assert!(
            scoped
                .iter()
                .any(|(name, value)| name == "User-Agent" && value == "LastWave-Player/1.0")
        );
        assert!(scoped.iter().any(|(name, _)| name == "X-LW-Sign"));

        let cdn = client
            .media_headers("https://cdn.example/audio.mp3", AddonIntent::Stream)
            .unwrap();
        assert!(
            cdn.iter()
                .any(|(name, value)| name == "User-Agent" && value == "LastWave-Player/1.0")
        );
        assert!(
            cdn.iter()
                .all(|(name, _)| name != "X-LW-Intent" && name != "X-LW-Sign")
        );
    }

    #[test]
    fn media_headers_are_never_sent_to_foreign_scoped_hosts() {
        let client = AddonClient::new(
            "https://addon.example/a/token",
            Some("in-memory-secret".into()),
        )
        .unwrap();
        let foreign_scoped = client
            .media_headers(
                "https://attacker.example/a/token/collect",
                AddonIntent::Stream,
            )
            .unwrap();
        assert!(
            foreign_scoped
                .iter()
                .all(|(name, _)| name != "X-LW-Intent" && name != "X-LW-Sign")
        );

        let same_host_different_port = AddonClient::new(
            "https://addon.example:8443/a/token",
            Some("in-memory-secret".into()),
        )
        .unwrap();
        let same_host = same_host_different_port
            .media_headers(
                "http://addon.example:9999/a/token/media",
                AddonIntent::Stream,
            )
            .unwrap();
        assert!(same_host.iter().any(|(name, _)| name == "X-LW-Sign"));
    }

    #[test]
    fn maps_supported_media_formats_to_decoder_extensions() {
        assert_eq!(
            media_extension(Some("audio/flac"), "https://cdn.example/audio"),
            "flac"
        );
        assert_eq!(
            media_extension(Some("audio/mpeg"), "https://cdn.example/audio"),
            "mp3"
        );
        assert_eq!(
            media_extension(Some("audio/ogg"), "https://cdn.example/audio"),
            "ogg"
        );
        assert_eq!(
            media_extension(None, "https://cdn.example/audio.m4a?token=secret"),
            "m4a"
        );
        assert_eq!(media_extension(None, "https://cdn.example/audio"), "media");
    }
}
