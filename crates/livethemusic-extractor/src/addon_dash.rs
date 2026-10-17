use crate::addon::{AddonError, AddonIntent, AddonStream};
use crate::addon_client::AddonClient;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_SEGMENTS: usize = 2_000;
const MAX_ASSEMBLED_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Fully materializes the single-audio-Representation SegmentTemplate DASH profile used
/// by the legacy resolver. The caller still plays the sealed local file through Symphonia.
pub fn materialize_dash(
    client: &AddonClient,
    stream: &AddonStream,
    intent: AddonIntent,
) -> Result<PathBuf, AddonError> {
    let mut manifest_url: Option<String> = None;
    let xml = if let Some(xml) = stream
        .manifest_xml
        .as_deref()
        .filter(|v| v.contains("<MPD"))
    {
        xml.to_owned()
    } else if let Some(xml) = stream.manifest.as_deref().filter(|v| v.contains("<MPD")) {
        xml.to_owned()
    } else if let Some(data_url) = stream
        .data_url
        .as_deref()
        .filter(|v| v.starts_with("data:application/dash+xml"))
    {
        decode_data_url(data_url)?
    } else {
        let url = stream
            .data_url
            .as_deref()
            .or(stream.url.as_deref())
            .or(stream.manifest.as_deref())
            .filter(|value| value.starts_with("http://") || value.starts_with("https://"))
            .ok_or(AddonError::InvalidResponse("DASH manifest URL"))?
            .to_owned();
        let path = client.download_media(&url, Some("mpd"), intent)?;
        manifest_url = Some(url);
        let mut xml = String::new();
        let read_result = File::open(&path).and_then(|mut file| file.read_to_string(&mut xml));
        let _ = fs::remove_file(&path);
        read_result.map_err(|e| AddonError::Transport(format!("read DASH manifest: {e}")))?;
        xml
    };

    let plan = parse_manifest(&xml)?;
    let manifest_base = manifest_url.as_deref();
    let resolved_base = match plan.base_url.as_deref() {
        Some(base) if base.starts_with("http://") || base.starts_with("https://") => {
            Some(base.to_owned())
        }
        Some(base) => Some(resolve_segment_url(manifest_base, None, base)?),
        None => None,
    };
    let segment_base = resolved_base.as_deref();
    let initialization = resolve_segment_url(
        manifest_base,
        segment_base,
        &replace_representation(&plan.initialization, plan.representation_id.as_deref()),
    )?;
    let mut urls = Vec::with_capacity(plan.segment_count);
    for index in 0..plan.segment_count {
        let number = plan.start_number.saturating_add(index as u64);
        let segment = expand_number_template(&plan.media, number);
        urls.push(resolve_segment_url(
            manifest_base,
            segment_base,
            &replace_representation(&segment, plan.representation_id.as_deref()),
        )?);
    }

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| AddonError::Transport("System clock is before UNIX epoch.".into()))?
        .as_nanos();
    let output = std::env::temp_dir()
        .join("LiveTheMusic")
        .join("addon-cache")
        .join(format!("dash-{nonce}.media"));
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AddonError::Transport(format!("create DASH cache directory: {e}")))?;
    }
    let result = (|| {
        let init_path = client.download_media(&initialization, Some("mp4"), intent)?;
        let mut total = fs::metadata(&init_path)
            .map_err(|e| AddonError::Transport(e.to_string()))?
            .len();
        if total > MAX_ASSEMBLED_BYTES {
            let _ = fs::remove_file(&init_path);
            return Err(AddonError::MediaTooLarge);
        }
        let mut output_file = File::create(&output)
            .map_err(|e| AddonError::Transport(format!("create assembled DASH file: {e}")))?;
        let mut init_file = File::open(&init_path)
            .map_err(|e| AddonError::Transport(format!("open DASH initialization segment: {e}")))?;
        std::io::copy(&mut init_file, &mut output_file).map_err(|e| {
            AddonError::Transport(format!("write DASH initialization segment: {e}"))
        })?;
        let _ = fs::remove_file(&init_path);

        for batch_start in (0..urls.len()).step_by(6) {
            let batch_end = (batch_start + 6).min(urls.len());
            let batch = &urls[batch_start..batch_end];
            let results = std::thread::scope(|scope| {
                let (sender, receiver) = std::sync::mpsc::channel();
                for (offset, url) in batch.iter().enumerate() {
                    let sender = sender.clone();
                    let url = url.clone();
                    scope.spawn(move || {
                        let result = client.download_media(&url, Some("mp4"), intent);
                        let _ = sender.send((offset, result));
                    });
                }
                drop(sender);
                receiver.into_iter().collect::<Vec<_>>()
            });
            let mut downloaded = Vec::with_capacity(results.len());
            let mut batch_error = None;
            for (offset, result) in results {
                match result {
                    Ok(path) => downloaded.push((offset, path)),
                    Err(error) => batch_error = Some(error),
                }
            }
            if let Some(error) = batch_error {
                for (_, path) in downloaded {
                    let _ = fs::remove_file(path);
                }
                return Err(error);
            }
            downloaded.sort_by_key(|(offset, _)| *offset);
            for (_, segment_path) in downloaded {
                let size = fs::metadata(&segment_path)
                    .map_err(|e| AddonError::Transport(format!("inspect DASH segment: {e}")))?
                    .len();
                if total.saturating_add(size) > MAX_ASSEMBLED_BYTES {
                    let _ = fs::remove_file(&segment_path);
                    return Err(AddonError::MediaTooLarge);
                }
                let mut segment_file = File::open(&segment_path)
                    .map_err(|e| AddonError::Transport(format!("open DASH segment: {e}")))?;
                if let Err(error) = std::io::copy(&mut segment_file, &mut output_file) {
                    let _ = fs::remove_file(&segment_path);
                    return Err(AddonError::Transport(format!(
                        "assemble DASH segment: {error}"
                    )));
                }
                total = total.saturating_add(size);
                let _ = fs::remove_file(&segment_path);
            }
        }
        output_file
            .flush()
            .map_err(|e| AddonError::Transport(format!("flush assembled DASH media: {e}")))?;
        if total == 0 {
            return Err(AddonError::InvalidResponse("empty DASH media"));
        }
        Ok(output.clone())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&output);
    }
    result
}

struct DashPlan {
    base_url: Option<String>,
    representation_id: Option<String>,
    initialization: String,
    media: String,
    start_number: u64,
    segment_count: usize,
}

fn parse_manifest(xml: &str) -> Result<DashPlan, AddonError> {
    if !xml.contains("<MPD") {
        return Err(AddonError::InvalidResponse("DASH XML"));
    }
    let template_start = xml
        .find("<SegmentTemplate")
        .ok_or(AddonError::InvalidResponse("DASH SegmentTemplate"))?;
    let template_end = xml[template_start..]
        .find('>')
        .map(|offset| template_start + offset + 1)
        .ok_or(AddonError::InvalidResponse("DASH SegmentTemplate"))?;
    let template_tag = &xml[template_start..template_end];
    let initialization = attribute(template_tag, "initialization")
        .ok_or(AddonError::InvalidResponse("DASH initialization template"))?;
    let media = attribute(template_tag, "media")
        .ok_or(AddonError::InvalidResponse("DASH media template"))?;
    let start_number = attribute(template_tag, "startNumber")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(1);
    let representation_id = xml.find("<Representation").and_then(|start| {
        let end = xml[start..].find('>').map(|offset| start + offset + 1)?;
        attribute(&xml[start..end], "id")
    });
    let base_url = xml.find("<BaseURL>").and_then(|start| {
        let content_start = start + "<BaseURL>".len();
        let end = xml[content_start..].find("</BaseURL>")? + content_start;
        Some(decode_xml(&xml[content_start..end]))
    });
    let timeline_start = xml
        .find("<SegmentTimeline")
        .ok_or(AddonError::InvalidResponse("DASH SegmentTimeline"))?;
    let timeline_end = xml[timeline_start..]
        .find("</SegmentTimeline>")
        .map(|offset| timeline_start + offset)
        .ok_or(AddonError::InvalidResponse("DASH SegmentTimeline"))?;
    let timeline = &xml[timeline_start..timeline_end];
    let mut count = 0usize;
    let mut rest = timeline;
    while let Some(start) = rest.find("<S") {
        let tag_end = rest[start..]
            .find('>')
            .map(|offset| start + offset)
            .ok_or(AddonError::InvalidResponse("DASH timeline entry"))?;
        let tag = &rest[start..=tag_end];
        if tag.starts_with("<S ") || tag.starts_with("<S\t") || tag.starts_with("<S\n") {
            let repeat = attribute(tag, "r")
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(0);
            count = count.saturating_add(if repeat < 0 { 1 } else { repeat as usize + 1 });
            if count > MAX_SEGMENTS {
                return Err(AddonError::InvalidResponse("DASH segment count"));
            }
        }
        rest = &rest[tag_end + 1..];
    }
    if count == 0 {
        return Err(AddonError::InvalidResponse("empty DASH timeline"));
    }
    Ok(DashPlan {
        base_url,
        representation_id,
        initialization: decode_xml(&initialization),
        media: decode_xml(&media),
        start_number,
        segment_count: count,
    })
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let mut search_from = 0usize;
    while let Some(relative) = tag[search_from..].find(name) {
        let index = search_from + relative;
        let before_ok = index == 0
            || tag.as_bytes()[index - 1].is_ascii_whitespace()
            || tag.as_bytes()[index - 1] == b'<';
        let mut cursor = index + name.len();
        while cursor < tag.len() && tag.as_bytes()[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if !before_ok || cursor >= tag.len() || tag.as_bytes()[cursor] != b'=' {
            search_from = index + name.len();
            continue;
        }
        cursor += 1;
        while cursor < tag.len() && tag.as_bytes()[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= tag.len() {
            return None;
        }
        let quote = tag.as_bytes()[cursor];
        if quote != b'"' {
            return None;
        }
        let value_start = cursor + 1;
        let value_end = tag[value_start..].find(quote as char)? + value_start;
        return Some(tag[value_start..value_end].to_owned());
    }
    None
}

fn replace_representation(value: &str, id: Option<&str>) -> String {
    value.replace("$RepresentationID$", id.unwrap_or("0"))
}

fn expand_number_template(template: &str, number: u64) -> String {
    let marker = "$Number";
    let Some(start) = template.find(marker) else {
        return template.to_owned();
    };
    let mut end = start + marker.len();
    let mut width = 0usize;
    if template[end..].starts_with("%0") {
        let digits_start = end + 2;
        if let Some(digits_end_offset) = template[digits_start..].find('d') {
            let digits_end = digits_start + digits_end_offset;
            if let Ok(parsed) = template[digits_start..digits_end].parse::<usize>() {
                width = parsed.min(12);
                end = digits_end + 1;
            }
        }
    }
    if template[end..].starts_with('$') {
        end += 1;
    } else {
        return template.to_owned();
    }
    let rendered = if width == 0 {
        number.to_string()
    } else {
        format!("{number:0width$}")
    };
    format!("{}{}{}", &template[..start], rendered, &template[end..])
}

fn resolve_segment_url(
    manifest_url: Option<&str>,
    base_url: Option<&str>,
    segment: &str,
) -> Result<String, AddonError> {
    let resolved = if segment.starts_with("http://") || segment.starts_with("https://") {
        segment.to_owned()
    } else {
        let base = base_url.or(manifest_url).ok_or(AddonError::InvalidUrl)?;
        let (origin, path) = crate::addon::split_http_url(base)?;
        if segment.starts_with('/') {
            format!("{origin}{segment}")
        } else if base_url.is_some() {
            format!(
                "{}/{}",
                base.trim_end_matches('/'),
                segment.trim_start_matches('/')
            )
        } else {
            let path_without_query = path.split('?').next().unwrap_or("/");
            let directory = path_without_query
                .rsplit_once('/')
                .map(|(dir, _)| dir)
                .unwrap_or("");
            format!("{origin}{directory}/{}", segment.trim_start_matches('/'))
        }
    };
    let lowered = resolved.to_ascii_lowercase();
    if lowered.contains("pranks-cdn") || lowered.contains("definatelynagato") {
        return Err(AddonError::InvalidResponse("decoy DASH media URL"));
    }
    Ok(resolved)
}

fn decode_data_url(url: &str) -> Result<String, AddonError> {
    let (_, payload) = url
        .split_once(',')
        .ok_or(AddonError::InvalidResponse("DASH data URL"))?;
    if url[..url.find(',').unwrap_or(0)].contains(";base64") {
        decode_base64(payload).ok_or(AddonError::InvalidResponse("base64 DASH data URL"))
    } else {
        Ok(payload
            .replace("%3C", "<")
            .replace("%3c", "<")
            .replace("%3E", ">")
            .replace("%3e", ">")
            .replace("%22", "\"")
            .replace("%20", " "))
    }
}

fn decode_base64(input: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(input.len() * 3 / 4);
    let mut accumulator = 0u32;
    let mut bits = 0u8;
    for byte in input.bytes().filter(|byte| !byte.is_ascii_whitespace()) {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => return None,
        };
        accumulator = (accumulator << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((accumulator >> bits) as u8);
            accumulator &= (1u32 << bits) - 1;
        }
    }
    String::from_utf8(bytes).ok()
}

fn decode_xml(value: &str) -> String {
    value
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

#[cfg(test)]
mod tests {
    use super::{expand_number_template, parse_manifest};

    #[test]
    fn parses_legacy_segment_template_and_repeat_counts() {
        let xml = r#"<MPD><BaseURL>https://cdn.example/media/</BaseURL><Period><AdaptationSet><Representation id="audio" bandwidth="100000" codecs="flac"><SegmentTemplate timescale="1000" initialization="init-$RepresentationID$.m4s" media="chunk-$Number%05d$.m4s" startNumber="1"><SegmentTimeline><S d="1000" r="2"/><S d="1000"/></SegmentTimeline></SegmentTemplate></Representation></AdaptationSet></Period></MPD>"#;
        let plan = parse_manifest(xml).unwrap();
        assert_eq!(plan.segment_count, 4);
        assert_eq!(plan.initialization, "init-$RepresentationID$.m4s");
        assert_eq!(plan.media, "chunk-$Number%05d$.m4s");
    }

    #[test]
    fn resolves_relative_segments_and_rejects_decoy_hosts() {
        assert_eq!(
            super::resolve_segment_url(
                Some("https://cdn.example/audio/manifest.mpd"),
                None,
                "chunk.m4s"
            )
            .unwrap(),
            "https://cdn.example/audio/chunk.m4s"
        );
        assert_eq!(
            super::resolve_segment_url(None, Some("https://cdn.example/audio/"), "chunk.m4s")
                .unwrap(),
            "https://cdn.example/audio/chunk.m4s"
        );
        assert!(
            super::resolve_segment_url(
                None,
                Some("https://definatelynagato.example/audio/"),
                "chunk.m4s"
            )
            .is_err()
        );
    }

    #[test]
    fn expands_number_templates_with_padding() {
        assert_eq!(
            expand_number_template("seg-$Number%05d$.m4s", 12),
            "seg-00012.m4s"
        );
        assert_eq!(expand_number_template("seg-$Number$.m4s", 3), "seg-3.m4s");
        assert_eq!(expand_number_template("single.m4s", 3), "single.m4s");
    }
}
