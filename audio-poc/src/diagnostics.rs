use std::{error::Error, fmt::Write as _};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ErrorCategory {
    InvalidInput,
    EndpointUnavailable,
    UnsupportedFormat,
    ExclusiveModeUnavailable,
    DecoderFailure,
    BufferFailure,
    StreamLifecycle,
    Timeout,
    Cancelled,
    Internal,
}

impl ErrorCategory {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid_input",
            Self::EndpointUnavailable => "endpoint_unavailable",
            Self::UnsupportedFormat => "unsupported_format",
            Self::ExclusiveModeUnavailable => "exclusive_mode_unavailable",
            Self::DecoderFailure => "decoder_failure",
            Self::BufferFailure => "buffer_failure",
            Self::StreamLifecycle => "stream_lifecycle",
            Self::Timeout => "timeout",
            Self::Cancelled => "cancelled",
            Self::Internal => "internal",
        }
    }
}

pub(crate) fn classify_error(error: &(dyn Error + 'static)) -> ErrorCategory {
    let message = error.to_string().to_ascii_lowercase();

    if is_endpoint_invalidated_message(&message) {
        ErrorCategory::EndpointUnavailable
    } else if message.contains("0x8889000e") || message.contains("exclusive mode is not allowed") {
        ErrorCategory::ExclusiveModeUnavailable
    } else if message.contains("timed out")
        || message.contains("timeout")
        || message.contains("no progress")
    {
        ErrorCategory::Timeout
    } else if message.contains("cancelled")
        || message.contains("canceled")
        || message.contains("receiver is gone")
    {
        ErrorCategory::Cancelled
    } else if message.contains("no render endpoint")
        || message.contains("device unavailable")
        || message.contains("endpoint")
            && (message.contains("not found")
                || message.contains("not active")
                || message.contains("no longer active"))
    {
        ErrorCategory::EndpointUnavailable
    } else if message.contains("unsupported")
        || message.contains("not supported")
        || message.contains("refusing implicit")
        || message.contains("exact format")
    {
        ErrorCategory::UnsupportedFormat
    } else if message.contains("decoder")
        || message.contains("flac")
        || message.contains("symphonia")
        || message.contains("media probe")
    {
        ErrorCategory::DecoderFailure
    } else if message.contains("buffer")
        || message.contains("pcm frame")
        || message.contains("frame alignment")
    {
        ErrorCategory::BufferFailure
    } else if message.contains("wasapi")
        || message.contains("stream")
        || message.contains("audio client")
        || message.contains("hresult")
    {
        ErrorCategory::StreamLifecycle
    } else if message.contains("missing ")
        || message.contains("invalid ")
        || message.contains("must be between")
        || message.contains("unknown command")
    {
        ErrorCategory::InvalidInput
    } else {
        ErrorCategory::Internal
    }
}

pub(crate) fn emit_error(command: &str, error: &(dyn Error + 'static)) {
    let category = classify_error(error);
    let message = error.to_string();
    let mut record = String::new();
    let _ = write!(
        &mut record,
        "{{\"event\":\"command_failed\",\"command\":{},\"category\":{},\"message\":{}",
        json_string(command),
        json_string(category.as_str()),
        json_string(&message)
    );
    if let Some(hresult) = find_hresult(&message) {
        let _ = write!(&mut record, ",\"native_hresult\":{}", json_string(&hresult));
        if let Some(explanation) = explain_hresult(&hresult) {
            let _ = write!(
                &mut record,
                ",\"native_hresult_explanation\":{}",
                json_string(explanation)
            );
        }
    }
    if category == ErrorCategory::EndpointUnavailable {
        let _ = write!(
            &mut record,
            ",\"recovery_action\":{}",
            json_string(
                "select an active render endpoint and start a new playback session; an invalidated WASAPI client cannot be reused"
            )
        );
    }
    record.push('}');
    eprintln!("{record}");
}

fn is_endpoint_invalidated_message(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    message.contains("0x88890004")
        || message.contains("0x8889000f")
        || message.contains("endpoint invalidated")
        || message.contains("device removed")
        || message.contains("endpoint disconnected")
        || message.contains("no longer active")
        || message.contains("endpoint is not active")
}

pub(crate) fn is_endpoint_invalidated_error(error: &(dyn Error + 'static)) -> bool {
    is_endpoint_invalidated_message(&error.to_string())
}

fn explain_hresult(hresult: &str) -> Option<&'static str> {
    match hresult.to_ascii_uppercase().as_str() {
        "0X88890004" => Some("the render endpoint was invalidated or disconnected"),
        "0X8889000F" => Some("WASAPI could not create the render endpoint"),
        "0X8889000E" => {
            Some("exclusive mode is not allowed by the endpoint or current system configuration")
        }
        "0X88890008" => Some("the requested audio format is unsupported"),
        "0X8889000A" => Some("the endpoint is already in use"),
        _ => None,
    }
}

fn find_hresult(message: &str) -> Option<String> {
    let bytes = message.as_bytes();
    bytes.windows(10).find_map(|window| {
        if window[0] != b'0' || window[1] != b'x' {
            return None;
        }
        if !window[2..].iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        Some(format!(
            "0x{}",
            String::from_utf8_lossy(&window[2..]).to_ascii_uppercase()
        ))
    })
}

fn starvation_metrics(
    requested_frames: usize,
    source_frames: usize,
    sample_rate_hz: u32,
) -> (usize, f64) {
    let missing_frames = requested_frames.saturating_sub(source_frames);
    let missing_duration_ms = if sample_rate_hz == 0 {
        0.0
    } else {
        missing_frames as f64 * 1_000.0 / f64::from(sample_rate_hz)
    };
    (missing_frames, missing_duration_ms)
}

pub(crate) fn emit_output_starvation(
    pipeline: &str,
    share_mode: &str,
    sample_rate_hz: u32,
    requested_frames: usize,
    source_frames: usize,
    elapsed_seconds: f64,
) {
    let (missing_frames, missing_duration_ms) =
        starvation_metrics(requested_frames, source_frames, sample_rate_hz);
    emit_event(
        "output_buffer_starvation",
        &[
            ("pipeline", pipeline.to_string()),
            ("share_mode", share_mode.to_string()),
            ("sample_rate_hz", sample_rate_hz.to_string()),
            ("requested_buffer_frames", requested_frames.to_string()),
            ("source_frames_available", source_frames.to_string()),
            ("missing_frames", missing_frames.to_string()),
            ("missing_duration_ms", format!("{missing_duration_ms:.3}")),
            ("elapsed_seconds", format!("{elapsed_seconds:.3}")),
            ("meaning", "decoder PCM was not available in time for the requested output buffer; missing frames may be silent or leave shared output short".to_string()),
        ],
    );
}

pub(crate) fn emit_track_output_report(fields: &[(&str, String)]) {
    emit_event("track_output_report", fields);
}

pub(crate) fn emit_event(event: &str, fields: &[(&str, String)]) {
    let mut record = String::new();
    let _ = write!(&mut record, "{{\"event\":{}", json_string(event));
    for (key, value) in fields {
        let _ = write!(&mut record, ",{}:{}", json_string(key), json_string(value));
    }
    record.push('}');
    println!("{record}");
}

fn json_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');
    for character in value.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            character if character.is_control() => {
                let _ = write!(&mut escaped, "\\u{:04x}", character as u32);
            }
            character => escaped.push(character),
        }
    }
    escaped.push('"');
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starvation_metrics_report_missing_frames_and_duration() {
        assert_eq!(starvation_metrics(480, 360, 48_000), (120, 2.5));
        assert_eq!(starvation_metrics(100, 120, 48_000), (0, 0.0));
        assert_eq!(starvation_metrics(100, 25, 0), (75, 0.0));
    }

    #[test]
    fn json_string_escapes_control_characters() {
        assert_eq!(json_string("a\"b\\c\n\t"), "\"a\\\"b\\\\c\\n\\t\"");
    }

    #[test]
    fn classifies_timeout_and_unsupported_format() {
        assert_eq!(
            classify_error(&std::io::Error::other("timed out waiting for metadata")),
            ErrorCategory::Timeout
        );
        assert_eq!(
            classify_error(&std::io::Error::other("exact format is not supported")),
            ErrorCategory::UnsupportedFormat
        );
    }

    #[test]
    fn classifies_endpoint_invalidation_and_recommends_a_fresh_session() {
        assert_eq!(
            classify_error(&std::io::Error::other(
                "WASAPI render write failed: HRESULT 0x88890004"
            )),
            ErrorCategory::EndpointUnavailable
        );
        assert_eq!(
            classify_error(&std::io::Error::other(
                "render endpoint disconnected while writing"
            )),
            ErrorCategory::EndpointUnavailable
        );
        assert_eq!(
            classify_error(&std::io::Error::other(
                "selected render endpoint is no longer active"
            )),
            ErrorCategory::EndpointUnavailable
        );
        assert_eq!(
            explain_hresult("0x88890004"),
            Some("the render endpoint was invalidated or disconnected")
        );
        assert_eq!(
            explain_hresult("0x8889000F"),
            Some("WASAPI could not create the render endpoint")
        );
        assert!(is_endpoint_invalidated_error(&std::io::Error::other(
            "native WASAPI failure 0x88890004"
        )));
        assert!(!is_endpoint_invalidated_error(&std::io::Error::other(
            "WASAPI exclusive mode denied: 0x8889000E"
        )));
    }

    #[test]
    fn classifies_exclusive_mode_denial_separately_from_format_rejection() {
        assert_eq!(
            classify_error(&std::io::Error::other(
                "WASAPI exclusive initialization failed: HRESULT 0x8889000E"
            )),
            ErrorCategory::ExclusiveModeUnavailable
        );
        assert_eq!(
            explain_hresult("0x8889000E"),
            Some("exclusive mode is not allowed by the endpoint or current system configuration")
        );
        assert_eq!(
            explain_hresult("0x88890008"),
            Some("the requested audio format is unsupported")
        );
    }

    #[test]
    fn extracts_native_hresult_without_confusing_other_hex_values() {
        assert_eq!(
            find_hresult("WASAPI initialization failed: HRESULT 0x88890008"),
            Some("0x88890008".to_string())
        );
        assert_eq!(find_hresult("sample rate 0x48000 was rejected"), None);
        assert_eq!(find_hresult("no native error code was supplied"), None);
    }
}
