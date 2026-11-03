use serde::{Deserialize, Serialize};
use std::fmt;

const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
const MAX_RESULTS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddonError {
    InvalidUrl,
    HttpStatus(u32),
    Transport(String),
    Cancelled,
    InvalidResponse(&'static str),
    ResponseTooLarge,
    MediaTooLarge,
}
impl fmt::Display for AddonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl => f.write_str("Invalid HTTP(S) URL."),
            Self::HttpStatus(status) => write!(f, "The add-on returned HTTP {status}."),
            Self::Transport(message) => write!(f, "Add-on transport failed: {message}"),
            Self::Cancelled => f.write_str("The add-on request was cancelled."),
            Self::InvalidResponse(kind) => write!(f, "Invalid add-on {kind} response."),
            Self::ResponseTooLarge => f.write_str("Add-on response exceeded the size limit."),
            Self::MediaTooLarge => f.write_str("Media stream exceeded the 2 GiB download limit."),
        }
    }
}
impl std::error::Error for AddonError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonHealth {
    pub connected: bool,
    pub message: String,
    pub manifest: Option<AddonManifest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonManifest {
    pub id: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub resources: Option<Vec<String>>,
    pub root: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonTrack {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub performer_name: Option<String>,
    #[serde(default)]
    pub album_artist_name: Option<String>,
    #[serde(default)]
    pub performers_text: Option<String>,
    #[serde(default)]
    pub performers: Option<serde_json::Value>,
    pub album: Option<String>,
    pub duration: Option<f64>,
    pub format: Option<String>,
    pub audio_quality: Option<String>,
    pub atmos: Option<bool>,
    pub audio_modes: Option<Vec<String>>,
    #[serde(default)]
    pub media_metadata: Option<AddonMediaMetadata>,
    #[serde(default)]
    pub media_metadata_tags: Vec<String>,
    #[serde(rename = "artworkURL")]
    pub artwork_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonMediaMetadata {
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonSearchResponse {
    #[serde(default)]
    pub tracks: Vec<AddonTrack>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonStream {
    pub url: Option<String>,
    pub data_url: Option<String>,
    pub format: Option<String>,
    pub codec: Option<String>,
    pub quality: Option<String>,
    pub sample_rate: Option<f64>,
    pub bit_depth: Option<u8>,
    pub bitrate: Option<u32>,
    pub manifest: Option<String>,
    pub manifest_xml: Option<String>,
    pub audio_mode: Option<String>,
    pub encrypted: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AddonIntent {
    Stream,
    Download,
}
impl AddonIntent {
    pub fn as_header_value(self) -> &'static str {
        match self {
            Self::Stream => "stream",
            Self::Download => "download",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AddonQuality {
    DolbyAtmos,
    Pcm24_192,
    Pcm24_96,
    Pcm24_48,
    Pcm24_44_1,
    Pcm16_44_1,
    Mp3_320,
    DataSaver,
    YoutubeOnly,
}
impl AddonQuality {
    /// Search endpoint quality vocabulary used by the existing add-on backend.
    pub fn as_query_value(self) -> &'static str {
        match self {
            Self::DolbyAtmos | Self::Pcm16_44_1 => "lossless",
            Self::Pcm24_48 | Self::Pcm24_44_1 => "max",
            Self::Pcm24_192 | Self::Pcm24_96 => "hi_res",
            Self::Mp3_320 => "high",
            Self::DataSaver | Self::YoutubeOnly => "low",
        }
    }

    /// Stream endpoint tier vocabulary used by the existing add-on backend.
    pub fn as_stream_query_value(self) -> &'static str {
        match self {
            Self::DolbyAtmos => "atmos",
            Self::Pcm24_192 | Self::Pcm24_96 => "hi_res",
            Self::Pcm24_48 | Self::Pcm24_44_1 => "max",
            Self::Pcm16_44_1 => "lossless",
            Self::Mp3_320 => "high",
            Self::DataSaver | Self::YoutubeOnly => "low",
        }
    }
}

pub fn canonical_signing_message(
    timestamp: &str,
    method: &str,
    path_and_query: &str,
    token: &str,
) -> String {
    format!(
        "{}\n{}\n{}\n{}",
        timestamp,
        method.to_ascii_uppercase(),
        path_and_query,
        token
    )
}

pub fn split_http_url(url: &str) -> Result<(String, String), AddonError> {
    let (scheme, rest) = url.split_once("://").ok_or(AddonError::InvalidUrl)?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return Err(AddonError::InvalidUrl);
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.is_empty() || authority.contains('@') || authority.contains(' ') {
        return Err(AddonError::InvalidUrl);
    }
    let suffix = &rest[end..];
    if suffix.contains('#') {
        return Err(AddonError::InvalidUrl);
    }
    let path = if suffix.is_empty() {
        "/".to_owned()
    } else if suffix.starts_with('?') {
        format!("/{}", suffix)
    } else {
        suffix.to_owned()
    };
    Ok((
        format!("{}://{}", scheme.to_ascii_lowercase(), authority),
        path,
    ))
}

pub fn token_from_addon_url(url: &str) -> Result<Option<String>, AddonError> {
    let (_, path) = split_http_url(url)?;
    let mut parts = path
        .split('?')
        .next()
        .unwrap_or_default()
        .split('/')
        .filter(|part| !part.is_empty());
    while let Some(part) = parts.next() {
        if part == "a" {
            let token = parts.next().ok_or(AddonError::InvalidUrl)?;
            if token == "." || token == ".." {
                return Err(AddonError::InvalidUrl);
            }
            return Ok(Some(token.to_owned()));
        }
    }
    Ok(None)
}

/// HMAC-SHA256 for the add-on protocol; the result is lowercase hexadecimal.
pub fn hmac_sha256_hex(key_material: &[u8], message: &[u8]) -> String {
    let mut key = [0u8; 64];
    if key_material.len() > 64 {
        key[..32].copy_from_slice(&sha256(key_material));
    } else {
        key[..key_material.len()].copy_from_slice(key_material);
    }
    let mut inner = Vec::with_capacity(64 + message.len());
    let mut outer = Vec::with_capacity(96);
    for byte in key {
        inner.push(byte ^ 0x36);
        outer.push(byte ^ 0x5c);
    }
    inner.extend_from_slice(message);
    outer.extend_from_slice(&sha256(&inner));
    sha256(&outer)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn signed_headers(
    key_material: Option<&str>,
    timestamp: &str,
    method: &str,
    media_url: &str,
    intent: AddonIntent,
) -> Result<Vec<(String, String)>, AddonError> {
    let token = match token_from_addon_url(media_url)? {
        Some(token) => token,
        None => {
            return Ok(vec![(
                "X-LW-Intent".into(),
                intent.as_header_value().into(),
            )]);
        }
    };
    // Signing credentials are optional: many add-on endpoints do not use
    // signed /a/{token} routes. Without a configured key, send only the
    // request intent instead of failing the request or inventing a secret.
    let Some(key_material) = key_material.filter(|value| !value.is_empty()) else {
        return Ok(vec![(
            "X-LW-Intent".into(),
            intent.as_header_value().into(),
        )]);
    };
    let (_, path_and_query) = split_http_url(media_url)?;
    let path = path_and_query.split('?').next().unwrap_or("/");
    let signature = hmac_sha256_hex(
        key_material.as_bytes(),
        canonical_signing_message(timestamp, method, path, &token).as_bytes(),
    );
    Ok(vec![
        ("X-LW-TS".into(), timestamp.into()),
        ("X-LW-Sign".into(), signature),
        ("X-LW-Intent".into(), intent.as_header_value().into()),
    ])
}

pub fn parse_manifest(body: &[u8]) -> Result<AddonManifest, AddonError> {
    check_size(body)?;
    serde_json::from_slice(body).map_err(|_| AddonError::InvalidResponse("manifest"))
}

/// Accepts both protocol shapes seen in the wild: a direct array of tracks and
/// the older { "tracks": [...] } wrapper. Validate both identically.
pub fn parse_search_response(body: &[u8]) -> Result<Vec<AddonTrack>, AddonError> {
    check_size(body)?;
    let value: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| AddonError::InvalidResponse("search"))?;
    let tracks_value = match &value {
        serde_json::Value::Array(_) => value,
        serde_json::Value::Object(object) => object
            .get("tracks")
            .cloned()
            .ok_or(AddonError::InvalidResponse("search"))?,
        _ => return Err(AddonError::InvalidResponse("search")),
    };
    let values = match tracks_value {
        serde_json::Value::Array(values) => values,
        _ => return Err(AddonError::InvalidResponse("search")),
    };
    // The legacy JSON decoder supplies defaults for missing fields, then the
    // resolver naturally ignores tracks without an ID/title. Do not let one
    // malformed row discard otherwise valid search results; cap parsing work
    // without rejecting the entire response when a provider returns too many.
    Ok(values
        .into_iter()
        .take(MAX_RESULTS)
        .filter_map(|value| serde_json::from_value::<AddonTrack>(value).ok())
        .filter(|track| !track.id.trim().is_empty() && !track.title.trim().is_empty())
        .collect())
}
pub fn parse_stream_response(body: &[u8]) -> Result<AddonStream, AddonError> {
    check_size(body)?;
    serde_json::from_slice(body).map_err(|_| AddonError::InvalidResponse("stream"))
}
fn check_size(body: &[u8]) -> Result<(), AddonError> {
    if body.len() > MAX_RESPONSE_BYTES {
        Err(AddonError::ResponseTooLarge)
    } else {
        Ok(())
    }
}

pub(crate) fn sha256(input: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut data = input.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    data.push(0x80);
    while data.len() % 64 != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_be_bytes());
    let mut state = [
        0x6a09e667u32,
        0xbb67ae85,
        0x3c6ef372,
        0xa54ff53a,
        0x510e527f,
        0x9b05688c,
        0x1f83d9ab,
        0x5be0cd19,
    ];
    for block in data.chunks_exact(64) {
        let mut words = [0u32; 64];
        for (i, bytes) in block.chunks_exact(4).enumerate() {
            words[i] = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
        for i in 16..64 {
            let x = words[i - 15];
            let y = words[i - 2];
            words[i] = words[i - 16]
                .wrapping_add(x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3))
                .wrapping_add(words[i - 7])
                .wrapping_add(y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10));
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut z] = state;
        for i in 0..64 {
            let t1 = z
                .wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25))
                .wrapping_add((e & f) ^ (!e & g))
                .wrapping_add(K[i])
                .wrapping_add(words[i]);
            let t2 = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22))
                .wrapping_add((a & b) ^ (a & c) ^ (b & c));
            z = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (dst, value) in state.iter_mut().zip([a, b, c, d, e, f, g, z]) {
            *dst = dst.wrapping_add(value);
        }
    }
    let mut output = [0u8; 32];
    for (dst, value) in output.chunks_exact_mut(4).zip(state) {
        dst.copy_from_slice(&value.to_be_bytes());
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_rfc4231_case_one() {
        assert_eq!(
            hmac_sha256_hex(&[0x0b; 20], b"Hi There"),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn canonical_input_is_exact() {
        assert_eq!(
            canonical_signing_message("123", "get", "/a/token/file", "token"),
            "123\nGET\n/a/token/file\ntoken"
        );
    }

    #[test]
    fn quality_names_match_legacy_addon_tiers() {
        assert_eq!(AddonQuality::Pcm24_192.as_query_value(), "hi_res");
        assert_eq!(AddonQuality::Pcm24_48.as_query_value(), "max");
        assert_eq!(AddonQuality::Pcm24_44_1.as_query_value(), "max");
        assert_eq!(AddonQuality::Pcm24_48.as_stream_query_value(), "max");
        assert_eq!(AddonQuality::Pcm16_44_1.as_stream_query_value(), "lossless");
        assert_eq!(AddonQuality::DolbyAtmos.as_stream_query_value(), "atmos");
        assert_eq!(AddonQuality::Mp3_320.as_query_value(), "high");
        assert_eq!(AddonQuality::DataSaver.as_stream_query_value(), "low");
    }

    #[test]
    fn media_signature_uses_url_path_without_query_parameters() {
        let headers = signed_headers(
            Some("secret"),
            "123",
            "GET",
            "https://addon.example/a/token/audio.flac?quality=hi_res",
            AddonIntent::Stream,
        )
        .unwrap();
        let expected = hmac_sha256_hex(
            b"secret",
            canonical_signing_message("123", "GET", "/a/token/audio.flac", "token").as_bytes(),
        );
        assert_eq!(
            headers
                .iter()
                .find(|(name, _)| name == "X-LW-Sign")
                .unwrap()
                .1,
            expected
        );
    }

    #[test]
    fn only_addon_paths_are_signed() {
        assert_eq!(
            signed_headers(
                None,
                "1",
                "GET",
                "https://cdn.example/song.flac",
                AddonIntent::Stream
            )
            .unwrap(),
            vec![("X-LW-Intent".into(), "stream".into())]
        );
        assert_eq!(
            signed_headers(
                None,
                "1",
                "GET",
                "https://addon.example/a/token/song.flac",
                AddonIntent::Stream
            )
            .unwrap(),
            vec![("X-LW-Intent".into(), "stream".into())]
        );
    }

    #[test]
    fn url_token_is_not_read_from_query() {
        assert_eq!(
            token_from_addon_url("https://addon.example/a/abc/song.flac?x=1").unwrap(),
            Some("abc".into())
        );
        assert_eq!(
            token_from_addon_url("https://cdn.example/song.flac?token=abc").unwrap(),
            None
        );
        assert!(token_from_addon_url("file:///tmp/song.flac").is_err());
    }

    #[test]
    fn parses_typed_payloads() {
        assert_eq!(
            parse_manifest(br#"{"id":"x","name":"Lossless","version":"1"}"#)
                .unwrap()
                .name
                .as_deref(),
            Some("Lossless")
        );
        assert_eq!(
            parse_search_response(br#"{"tracks":[{"id":"t","title":"Song","artist":"Artist","duration":12.5,"artworkURL":"https://example.invalid/art.jpg"}]}"#)
                .unwrap()[0]
                .title,
            "Song"
        );
        assert_eq!(
            parse_stream_response(br#"{"url":"https://cdn.example/a.flac","bitDepth":24}"#)
                .unwrap()
                .bit_depth,
            Some(24)
        );
    }

    #[test]
    fn parses_live_direct_array_search_response() {
        let tracks = parse_search_response(
            br#"[{"id":"243648388","title":"Cure For Me","artist":"AURORA","album":"The Gods We Can Touch","duration":202,"format":"flac","audioQuality":"LOSSLESS","audioModes":["STEREO"],"atmos":null,"artworkURL":"https://example.invalid/art.jpg"}]"#,
        )
        .unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, "243648388");
        assert_eq!(tracks[0].artist, "AURORA");
        assert_eq!(tracks[0].audio_quality.as_deref(), Some("LOSSLESS"));
    }

    #[test]
    fn search_parser_skips_invalid_rows_without_discarding_valid_results() {
        let tracks = parse_search_response(
            br#"[{"id":"1","title":"Valid Song","artist":"Artist"},{"id":"","title":"Missing ID"},{"id":"2"},{"id":"3","title":"Malformed Duration","duration":"not-a-number"}]"#,
        )
        .unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, "1");
        assert_eq!(tracks[0].title, "Valid Song");
    }

    #[test]
    fn rejects_malformed_oversized_payloads() {
        assert_eq!(
            parse_manifest(b"not json"),
            Err(AddonError::InvalidResponse("manifest"))
        );
        assert_eq!(
            check_size(&vec![0; MAX_RESPONSE_BYTES + 1]),
            Err(AddonError::ResponseTooLarge)
        );
    }
}
