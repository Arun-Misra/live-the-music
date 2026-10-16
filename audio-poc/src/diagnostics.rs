use std::{error::Error, fmt::Write as _};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ErrorCategory {
    InvalidInput,
    EndpointUnavailable,
    UnsupportedFormat,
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

    if message.contains("timed out")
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
        || message.contains("endpoint") && message.contains("not found")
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
    let mut record = String::new();
    let _ = write!(
        &mut record,
        "{{\"event\":\"command_failed\",\"command\":{},\"category\":{},\"message\":{}}}",
        json_string(command),
        json_string(category.as_str()),
        json_string(&error.to_string())
    );
    eprintln!("{record}");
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
}
