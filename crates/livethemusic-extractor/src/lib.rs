pub mod addon;
pub mod addon_cache;
pub mod addon_client;
pub mod addon_dash;
pub mod addon_download;
pub mod addon_resolver;

use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashSet,
    fmt,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_QUERY_CHARS: usize = 200;
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
const MAX_RESULTS: usize = 50;
const SONGS_FILTER: &str = "EgWKAQIIAWoKEAkQBRAKEAMQBA==";
static SEARCH_GENERATION: AtomicU64 = AtomicU64::new(0);
static PLAYBACK_SEARCH_GENERATION: AtomicU64 = AtomicU64::new(0);
static PLAYER_GENERATION: AtomicU64 = AtomicU64::new(0);
const PLAYBACK_SEARCH_TAG: u64 = 1 << 62;
const PLAYER_TAG: u64 = 1 << 63;
const GENERATION_VALUE_MASK: u64 = !(PLAYBACK_SEARCH_TAG | PLAYER_TAG);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YouTubeSearchResult {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YouTubeAudioStream {
    pub url: String,
    pub mime_type: String,
    pub bitrate_kbps: u32,
    pub sample_rate_hz: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchError {
    pub code: &'static str,
    pub stage: &'static str,
    pub message: String,
}
impl SearchError {
    fn new(code: &'static str, stage: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            stage,
            message: message.into(),
        }
    }
}
impl fmt::Display for SearchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}): {}", self.stage, self.code, self.message)
    }
}
impl std::error::Error for SearchError {}

/// Invalidates the active request. In-flight WinHTTP calls have bounded native timeouts.
pub fn cancel_search() {
    SEARCH_GENERATION.fetch_add(1, Ordering::AcqRel);
}

pub fn search_youtube_music(query: &str) -> Result<Vec<YouTubeSearchResult>, SearchError> {
    search_youtube_music_with_generation(query, false)
}

/// Separate cancellation domain for playback fallback lookup. A user editing the
/// search box must not invalidate the query needed to continue a selected track.
pub fn search_youtube_music_for_playback(
    query: &str,
) -> Result<Vec<YouTubeSearchResult>, SearchError> {
    search_youtube_music_with_generation(query, true)
}

fn search_youtube_music_with_generation(
    query: &str,
    for_playback: bool,
) -> Result<Vec<YouTubeSearchResult>, SearchError> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    if query.chars().count() > MAX_QUERY_CHARS {
        return Err(SearchError::new(
            "query_too_long",
            "validate_query",
            format!("Search queries are limited to {MAX_QUERY_CHARS} characters."),
        ));
    }
    let generation = if for_playback {
        (PLAYBACK_SEARCH_GENERATION.fetch_add(1, Ordering::AcqRel) + 1) | PLAYBACK_SEARCH_TAG
    } else {
        SEARCH_GENERATION.fetch_add(1, Ordering::AcqRel) + 1
    };
    #[cfg(windows)]
    {
        let filtered = windows_http::post_search(query, generation, Some(SONGS_FILTER))?;
        ensure_current(generation)?;
        let results = parse_search_response(&filtered)?;
        if !results.is_empty() {
            return Ok(results);
        }
        let fallback = windows_http::post_search(query, generation, None)?;
        ensure_current(generation)?;
        parse_search_response(&fallback)
    }
    #[cfg(not(windows))]
    {
        let _ = (generation, for_playback);
        Err(SearchError::new(
            "platform_unsupported",
            "http_request",
            "YouTube Music search is currently implemented for Windows only.",
        ))
    }
}

/// Resolve a directly-addressable YouTube audio format using native InnerTube clients.
/// Cipher-only formats are deliberately not guessed or treated as direct media URLs.
pub fn resolve_youtube_audio_stream(video_id: &str) -> Result<YouTubeAudioStream, SearchError> {
    let video_id = video_id.trim();
    if video_id.len() != 11
        || !video_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(SearchError::new(
            "invalid_video_id",
            "validate_video_id",
            "YouTube video ID is invalid.",
        ));
    }
    let generation = (PLAYER_GENERATION.fetch_add(1, Ordering::AcqRel) + 1) | PLAYER_TAG;
    #[cfg(windows)]
    {
        windows_http::resolve_audio_stream(video_id, generation)
    }
    #[cfg(not(windows))]
    {
        let _ = (video_id, generation);
        Err(SearchError::new(
            "platform_unsupported",
            "resolve_audio",
            "YouTube audio resolution is currently implemented for Windows only.",
        ))
    }
}

fn ensure_current(generation: u64) -> Result<(), SearchError> {
    let tagged = generation & !GENERATION_VALUE_MASK;
    let value = generation & GENERATION_VALUE_MASK;
    let current = match tagged {
        PLAYBACK_SEARCH_TAG => PLAYBACK_SEARCH_GENERATION.load(Ordering::Acquire) == value,
        PLAYER_TAG => PLAYER_GENERATION.load(Ordering::Acquire) == value,
        _ => SEARCH_GENERATION.load(Ordering::Acquire) == generation,
    };
    if current {
        Ok(())
    } else {
        Err(SearchError::new(
            "request_cancelled",
            "cancel",
            "The request was superseded by a newer request.",
        ))
    }
}

pub fn parse_search_response(response: &Value) -> Result<Vec<YouTubeSearchResult>, SearchError> {
    if !response.is_object() || response.get("contents").is_none() {
        return Err(SearchError::new(
            "invalid_response_shape",
            "parse_response",
            "YouTube Music returned an unrecognized search response.",
        ));
    }
    let mut rows = Vec::new();
    collect_rows(response, 0, &mut rows);
    let mut seen = HashSet::new();
    let mut results = Vec::new();
    for row in rows {
        if results.len() >= MAX_RESULTS {
            break;
        }
        let Some(video_id) = [
            "/playlistItemData/videoId",
            "/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId",
            "/navigationEndpoint/watchEndpoint/videoId",
        ].iter().find_map(|p| row.pointer(p).and_then(Value::as_str))
            .filter(|id| !id.trim().is_empty()).map(str::to_owned) else { continue };
        if !seen.insert(video_id.clone()) {
            continue;
        }
        let Some(title) = renderer_text(
            row.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text"),
        )
        .filter(|text| !text.trim().is_empty()) else {
            continue;
        };
        let artist = row
            .pointer("/flexColumns/1/musicResponsiveListItemFlexColumnRenderer/text/runs")
            .and_then(Value::as_array)
            .and_then(|runs| {
                runs.iter()
                    .filter_map(|r| r.get("text").and_then(Value::as_str))
                    .map(str::trim)
                    .find(|t| !t.is_empty() && *t != "•" && *t != "·" && *t != "-")
            })
            .unwrap_or("Unknown artist")
            .to_owned();
        let album = row
            .pointer("/flexColumns/1/musicResponsiveListItemFlexColumnRenderer/text/runs")
            .and_then(Value::as_array)
            .and_then(|runs| {
                runs.iter().find_map(|run| {
                    let id = run
                        .pointer("/navigationEndpoint/browseEndpoint/browseId")?
                        .as_str()?;
                    (id.starts_with("MPRE") || id.starts_with("MPLA"))
                        .then(|| run.get("text").and_then(Value::as_str).map(str::to_owned))
                        .flatten()
                })
            });
        let duration_ms = renderer_text(
            row.pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text"),
        )
        .and_then(|text| parse_duration_ms(text.trim()));
        let thumbnail_url = row
            .pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails")
            .and_then(Value::as_array)
            .and_then(|items| {
                items
                    .iter()
                    .rev()
                    .find_map(|item| item.get("url").and_then(Value::as_str))
            })
            .map(str::to_owned);
        results.push(YouTubeSearchResult {
            video_id,
            title,
            artist,
            album,
            duration_ms,
            thumbnail_url,
        });
    }
    Ok(results)
}

fn collect_rows<'a>(value: &'a Value, depth: usize, rows: &mut Vec<&'a Value>) {
    if depth > 64 || rows.len() >= MAX_RESULTS * 10 {
        return;
    }
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if key == "musicResponsiveListItemRenderer" {
                    rows.push(child);
                } else {
                    collect_rows(child, depth + 1, rows);
                }
                if rows.len() >= MAX_RESULTS * 10 {
                    return;
                }
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_rows(child, depth + 1, rows);
                if rows.len() >= MAX_RESULTS * 10 {
                    return;
                }
            }
        }
        _ => {}
    }
}

fn renderer_text(value: Option<&Value>) -> Option<String> {
    let value = value?;
    if let Some(text) = value.get("simpleText").and_then(Value::as_str) {
        return Some(text.to_owned());
    }
    if let Some(text) = value.get("text").and_then(Value::as_str) {
        return Some(text.to_owned());
    }
    value
        .get("runs")?
        .as_array()?
        .iter()
        .filter_map(|run| run.get("text").and_then(Value::as_str))
        .collect::<String>()
        .into()
}

fn parse_duration_ms(value: &str) -> Option<u64> {
    let parts = value.split(':').collect::<Vec<_>>();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let nums = parts
        .iter()
        .map(|p| p.parse::<u64>().ok())
        .collect::<Option<Vec<_>>>()?;
    if nums.iter().skip(1).any(|n| *n >= 60) {
        return None;
    }
    let seconds = match nums.as_slice() {
        [m, s] => m.checked_mul(60)?.checked_add(*s)?,
        [h, m, s] => h
            .checked_mul(3600)?
            .checked_add(m.checked_mul(60)?)?
            .checked_add(*s)?,
        _ => return None,
    };
    seconds.checked_mul(1000)
}

#[cfg(windows)]
mod windows_http {
    use super::{MAX_RESPONSE_BYTES, SearchError, ensure_current};
    use serde_json::{Value, json};
    use std::{
        ffi::c_void,
        ptr,
        sync::{Mutex, OnceLock},
    };
    use windows::{
        Win32::Networking::WinHttp::{
            INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
            WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle,
            WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
            WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
            WinHttpSetTimeouts,
        },
        core::PCWSTR,
    };

    const FALLBACK_API_KEY: &str = "AIzaSyC9XL3ZjWddXya6X74dJoCTL-WEYFDNX30";
    const FALLBACK_CLIENT_VERSION: &str = "1.20260707.12.00";
    const WEB_USER_AGENT: &str =
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0";

    #[derive(Clone)]
    struct WebConfig {
        api_key: String,
        client_version: String,
        visitor_data: Option<String>,
    }

    static WEB_CONFIG: OnceLock<Mutex<Option<WebConfig>>> = OnceLock::new();

    struct Handle(*mut c_void);
    impl Handle {
        fn new(raw: *mut c_void, stage: &'static str) -> Result<Self, SearchError> {
            if raw.is_null() {
                Err(SearchError::new(
                    "winhttp_open_failed",
                    stage,
                    std::io::Error::last_os_error().to_string(),
                ))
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

    fn web_config(generation: u64) -> Result<WebConfig, SearchError> {
        let cache = WEB_CONFIG.get_or_init(|| Mutex::new(None));
        if let Ok(guard) = cache.lock() {
            if let Some(config) = guard.as_ref() {
                return Ok(config.clone());
            }
        }

        let response = http_request("GET", "/", None, generation)?;
        if response.0 != 200 {
            return Err(SearchError::new(
                "upstream_http_status",
                "fetch_web_config",
                format!("YouTube Music homepage returned HTTP {}.", response.0),
            ));
        }
        let html = String::from_utf8_lossy(&response.1);
        let config = WebConfig {
            api_key: find_config_value(&html, "INNERTUBE_API_KEY")
                .unwrap_or_else(|| FALLBACK_API_KEY.to_string()),
            client_version: find_config_value(&html, "INNERTUBE_CONTEXT_CLIENT_VERSION")
                .or_else(|| find_config_value(&html, "INNERTUBE_CLIENT_VERSION"))
                .unwrap_or_else(|| FALLBACK_CLIENT_VERSION.to_string()),
            visitor_data: find_config_value(&html, "visitorData")
                .or_else(|| find_config_value(&html, "VISITOR_DATA"))
                .map(|value| value.replace("%3D", "=").replace("%3d", "=")),
        };
        if let Ok(mut guard) = cache.lock() {
            *guard = Some(config.clone());
        }
        ensure_current(generation)?;
        Ok(config)
    }

    fn find_config_value(html: &str, key: &str) -> Option<String> {
        let quoted_key = format!("\"{key}\"");
        let key_start = html.find(&quoted_key)? + quoted_key.len();
        let after_key = &html[key_start..];
        let colon = after_key.find(':')?;
        let after_colon = after_key[colon + 1..].trim_start();
        let value = after_colon.strip_prefix('"')?;
        let end = value.find('"')?;
        Some(
            value[..end]
                .replace("\\u003d", "=")
                .replace("\\x3d", "=")
                .replace("\\/", "/"),
        )
    }

    pub(super) fn post_search(
        query: &str,
        generation: u64,
        params: Option<&str>,
    ) -> Result<Value, SearchError> {
        let config = web_config(generation)?;
        ensure_current(generation)?;
        let mut client = json!({
            "clientName": "WEB_REMIX",
            "clientVersion": config.client_version,
            "hl": "en",
            "gl": "US",
            "userAgent": WEB_USER_AGENT
        });
        if let Some(visitor_data) = config.visitor_data {
            client["visitorData"] = json!(visitor_data);
        }
        let mut payload = json!({ "context": { "client": client }, "query": query });
        if let Some(params) = params {
            payload["params"] = json!(params);
        }
        let body = serde_json::to_vec(&payload).map_err(|e| {
            SearchError::new("request_encode_failed", "encode_request", e.to_string())
        })?;
        let path = format!(
            "/youtubei/v1/search?key={}&prettyPrint=false",
            config.api_key
        );
        let response = http_request("POST", &path, Some(&body), generation)
            .map_err(|error| SearchError::new(error.code, "search_request", error.message))?;
        if response.0 != 200 {
            return Err(SearchError::new(
                "upstream_http_status",
                "http_status",
                format!("YouTube Music returned HTTP {}.", response.0),
            ));
        }
        serde_json::from_slice(&response.1)
            .map_err(|e| SearchError::new("invalid_json", "parse_response", e.to_string()))
    }

    pub(super) fn resolve_audio_stream(
        video_id: &str,
        generation: u64,
    ) -> Result<super::YouTubeAudioStream, SearchError> {
        use serde_json::json;
        let config = web_config(generation)?;
        let clients = [
            ("ANDROID_VR", "1.60.20"),
            ("TVHTML5_SIMPLY_EMBEDDED_PLAYER", "2.0"),
            ("WEB_REMIX", config.client_version.as_str()),
        ];
        for (client_name, client_version) in clients {
            ensure_current(generation)?;
            let mut client = json!({
                "clientName": client_name,
                "clientVersion": client_version,
                "hl": "en",
                "gl": "US",
                "userAgent": WEB_USER_AGENT
            });
            if let Some(visitor_data) = config.visitor_data.as_deref() {
                client["visitorData"] = json!(visitor_data);
            }
            if client_name == "ANDROID_VR" {
                client["androidSdkVersion"] = json!(30);
                client["osName"] = json!("Android");
                client["osVersion"] = json!("11");
            }
            let payload = json!({
                "videoId": video_id,
                "context": { "client": client },
                "contentCheckOk": true,
                "racyCheckOk": true
            });
            let body = serde_json::to_vec(&payload).map_err(|error| {
                SearchError::new(
                    "request_encode_failed",
                    "encode_player_request",
                    error.to_string(),
                )
            })?;
            let path = format!(
                "/youtubei/v1/player?key={}&prettyPrint=false",
                config.api_key
            );
            let response = match http_request("POST", &path, Some(&body), generation) {
                Ok(response) if response.0 == 200 => response,
                _ => continue,
            };
            let root: Value = match serde_json::from_slice(&response.1) {
                Ok(value) => value,
                Err(_) => continue,
            };
            let status = root
                .pointer("/playabilityStatus/status")
                .and_then(Value::as_str)
                .unwrap_or("");
            if status != "OK" {
                continue;
            }
            let Some(formats) = root
                .pointer("/streamingData/adaptiveFormats")
                .and_then(Value::as_array)
            else {
                continue;
            };
            let mut choices = formats
                .iter()
                .filter_map(|format| {
                    let mime = format.get("mimeType")?.as_str()?;
                    if !mime.starts_with("audio/") {
                        return None;
                    }
                    let url = format.get("url")?.as_str()?.trim();
                    if !(url.starts_with("https://") || url.starts_with("http://")) {
                        return None;
                    }
                    let bitrate = format.get("bitrate").and_then(Value::as_u64).unwrap_or(0);
                    let sample_rate = format
                        .get("audioSampleRate")
                        .and_then(Value::as_str)
                        .and_then(|v| v.parse::<u32>().ok());
                    let opus = mime.to_ascii_lowercase().contains("opus");
                    Some((
                        opus,
                        bitrate,
                        super::YouTubeAudioStream {
                            url: url.to_owned(),
                            mime_type: mime.to_owned(),
                            bitrate_kbps: (bitrate / 1000).min(u32::MAX as u64) as u32,
                            sample_rate_hz: sample_rate,
                        },
                    ))
                })
                .collect::<Vec<_>>();
            // The legacy player prefers Opus, then the highest-bitrate direct audio
            // representation. Do not select video-containing muxed formats.
            choices.sort_by_key(|(opus, bitrate, _)| {
                (std::cmp::Reverse(*opus), std::cmp::Reverse(*bitrate))
            });
            if let Some((_, _, stream)) = choices.into_iter().next() {
                return Ok(stream);
            }
        }
        Err(SearchError::new(
            "no_direct_audio_format",
            "resolve_audio",
            "YouTube did not expose a directly playable audio URL. Ciphered formats require the legacy signature decipher path, which is not ported yet.",
        ))
    }

    fn http_request(
        method: &str,
        path: &str,
        body: Option<&[u8]>,
        generation: u64,
    ) -> Result<(u32, Vec<u8>), SearchError> {
        ensure_current(generation)?;
        let agent = wide(WEB_USER_AGENT);
        let host = wide("music.youtube.com");
        let verb = wide(method);
        let path = wide(path);
        let header_text = if body.is_some() {
            "Content-Type: application/json; charset=UTF-8\r\nOrigin: https://music.youtube.com\r\nReferer: https://music.youtube.com/\r\nAccept: application/json\r\n"
        } else {
            "Accept: text/html\r\n"
        };
        let headers = header_text.encode_utf16().collect::<Vec<_>>();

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
            "open_session",
        )?;
        unsafe { WinHttpSetTimeouts(session.0, 3_000, 5_000, 5_000, 8_000) }.map_err(|e| {
            SearchError::new("timeout_setup_failed", "configure_timeout", e.to_string())
        })?;
        let connection = Handle::new(
            unsafe {
                WinHttpConnect(
                    session.0,
                    PCWSTR(host.as_ptr()),
                    INTERNET_DEFAULT_HTTPS_PORT,
                    0,
                )
            },
            "connect",
        )?;
        let request = Handle::new(
            unsafe {
                WinHttpOpenRequest(
                    connection.0,
                    PCWSTR(verb.as_ptr()),
                    PCWSTR(path.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    ptr::null(),
                    WINHTTP_FLAG_SECURE,
                )
            },
            "open_request",
        )?;
        ensure_current(generation)?;
        let body_ptr = body.map(|bytes| bytes.as_ptr().cast::<c_void>());
        let body_len = body.map_or(0, |bytes| bytes.len()) as u32;
        unsafe {
            WinHttpSendRequest(
                request.0,
                Some(&headers),
                body_ptr,
                body_len,
                body_len,
                0,
            )
        }
        .map_err(|e| SearchError::new("network_request_failed", "send_request", e.to_string()))?;
        ensure_current(generation)?;
        unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) }.map_err(|e| {
            SearchError::new("network_response_failed", "receive_response", e.to_string())
        })?;
        ensure_current(generation)?;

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
        .map_err(|e| SearchError::new("status_read_failed", "read_status", e.to_string()))?;

        let mut response = Vec::new();
        loop {
            ensure_current(generation)?;
            let mut available = 0_u32;
            unsafe { WinHttpQueryDataAvailable(request.0, &mut available) }.map_err(|e| {
                SearchError::new("response_read_failed", "read_response", e.to_string())
            })?;
            if available == 0 {
                break;
            }
            if response.len().saturating_add(available as usize) > MAX_RESPONSE_BYTES {
                return Err(SearchError::new(
                    "response_too_large",
                    "read_response",
                    format!("Response exceeded {MAX_RESPONSE_BYTES} bytes."),
                ));
            }
            let mut chunk = vec![0_u8; available as usize];
            let mut read = 0_u32;
            unsafe {
                WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr().cast::<c_void>(),
                    available,
                    &mut read,
                )
            }
            .map_err(|e| {
                SearchError::new("response_read_failed", "read_response", e.to_string())
            })?;
            if read == 0 {
                break;
            }
            response.extend_from_slice(&chunk[..read as usize]);
        }
        Ok((status, response))
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_duration_ms, parse_search_response};
    use serde_json::Value;
    fn fixture() -> Value {
        serde_json::from_str(include_str!("../tests/fixtures/search_response.json")).unwrap()
    }
    #[test]
    fn parses_track_metadata_and_skips_invalid_rows() {
        let results = parse_search_response(&fixture()).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].video_id, "fixtureVideo001");
        assert_eq!(results[0].title, "Fixture Song");
        assert_eq!(results[0].artist, "Fixture Artist");
        assert_eq!(results[0].album.as_deref(), Some("Fixture Album"));
        assert_eq!(results[0].duration_ms, Some(222_000));
        assert_eq!(
            results[0].thumbnail_url.as_deref(),
            Some("https://example.invalid/fixture-large.jpg")
        );
    }
    #[test]
    fn rejects_unrecognized_response_shapes() {
        let error = parse_search_response(&serde_json::json!({"unexpected":true})).unwrap_err();
        assert_eq!(error.code, "invalid_response_shape");
    }
    #[test]
    fn parses_duration_formats_and_rejects_invalid_values() {
        assert_eq!(parse_duration_ms("3:42"), Some(222_000));
        assert_eq!(parse_duration_ms("1:02:03"), Some(3_723_000));
        assert_eq!(parse_duration_ms("3:72"), None);
        assert_eq!(parse_duration_ms("unknown"), None);
    }

    #[test]
    fn empty_query_returns_without_network_access() {
        assert!(super::search_youtube_music("   ").unwrap().is_empty());
    }

    #[test]
    fn ui_search_cancellation_does_not_invalidate_playback_requests() {
        use super::{
            PLAYBACK_SEARCH_GENERATION, PLAYBACK_SEARCH_TAG, PLAYER_GENERATION, PLAYER_TAG,
            SEARCH_GENERATION, ensure_current,
        };
        SEARCH_GENERATION.store(41, super::Ordering::Release);
        PLAYBACK_SEARCH_GENERATION.store(7, super::Ordering::Release);
        PLAYER_GENERATION.store(9, super::Ordering::Release);

        ensure_current(41).unwrap();
        ensure_current(PLAYBACK_SEARCH_TAG | 7).unwrap();
        ensure_current(PLAYER_TAG | 9).unwrap();

        SEARCH_GENERATION.store(42, super::Ordering::Release);
        assert!(ensure_current(41).is_err());
        ensure_current(PLAYBACK_SEARCH_TAG | 7).unwrap();
        ensure_current(PLAYER_TAG | 9).unwrap();
    }

    #[test]
    fn oversized_query_returns_a_typed_validation_error() {
        let error = super::search_youtube_music(&"x".repeat(201)).unwrap_err();
        assert_eq!(error.code, "query_too_long");
        assert_eq!(error.stage, "validate_query");
    }
}
