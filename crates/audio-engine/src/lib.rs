//! Stable contract between the application coordinator and native audio backends.
//!
//! This crate intentionally contains no Tauri types and never transports PCM over IPC.
//! The existing WASAPI POC will be adapted behind this boundary in a later integration
//! step; until then, the desktop must not report playback as available.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputMode {
    PreferExclusive,
    ExplicitShared,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalTrackRequest {
    pub session_id: u64,
    pub path: PathBuf,
    pub endpoint_id: Option<String>,
    pub output_mode: OutputMode,
}

impl LocalTrackRequest {
    pub fn validate(&self) -> Result<(), EngineError> {
        if self.session_id == 0 {
            return Err(EngineError::InvalidRequest(
                "session_id must be non-zero".into(),
            ));
        }
        if self.path.as_os_str().is_empty() {
            return Err(EngineError::InvalidRequest(
                "track path must not be empty".into(),
            ));
        }
        if self
            .endpoint_id
            .as_ref()
            .is_some_and(|id| id.trim().is_empty())
        {
            return Err(EngineError::InvalidRequest(
                "endpoint ID must be omitted or non-empty".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineCommand {
    Play(LocalTrackRequest),
    Pause { session_id: u64 },
    Resume { session_id: u64 },
    Stop { session_id: u64 },
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    Buffering {
        session_id: u64,
    },
    Started {
        session_id: u64,
        sample_rate_hz: u32,
        channels: u16,
    },
    Position {
        session_id: u64,
        position_ms: u64,
    },
    Paused {
        session_id: u64,
    },
    Resumed {
        session_id: u64,
    },
    Ended {
        session_id: u64,
    },
    Failed {
        session_id: u64,
        code: String,
        stage: String,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    InvalidRequest(String),
    UnsupportedCommand(&'static str),
    BackendUnavailable,
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRequest(message) => write!(f, "invalid audio request: {message}"),
            Self::UnsupportedCommand(command) => {
                write!(f, "audio backend does not support {command} yet")
            }
            Self::BackendUnavailable => write!(f, "native audio backend is not connected"),
        }
    }
}

impl std::error::Error for EngineError {}

/// Backend contract. Implementations own decoder/output resources on their worker thread.
/// Methods must not forward decoded PCM through application IPC.
pub trait AudioBackend: Send + 'static {
    fn play(&mut self, request: LocalTrackRequest) -> Result<(), EngineError>;
    fn pause(&mut self, session_id: u64) -> Result<(), EngineError>;
    fn resume(&mut self, session_id: u64) -> Result<(), EngineError>;
    fn stop(&mut self, session_id: u64) -> Result<(), EngineError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_session_ids() {
        let request = LocalTrackRequest {
            session_id: 0,
            path: PathBuf::from("track.flac"),
            endpoint_id: None,
            output_mode: OutputMode::PreferExclusive,
        };
        assert!(matches!(
            request.validate(),
            Err(EngineError::InvalidRequest(_))
        ));
    }

    #[test]
    fn accepts_a_well_formed_local_track_request() {
        let request = LocalTrackRequest {
            session_id: 1,
            path: PathBuf::from("track.flac"),
            endpoint_id: Some("{endpoint-id}".into()),
            output_mode: OutputMode::PreferExclusive,
        };
        assert_eq!(request.validate(), Ok(()));
    }

    #[test]
    fn rejects_blank_endpoint_ids() {
        let request = LocalTrackRequest {
            session_id: 1,
            path: PathBuf::from("track.flac"),
            endpoint_id: Some("  ".into()),
            output_mode: OutputMode::ExplicitShared,
        };
        assert!(matches!(
            request.validate(),
            Err(EngineError::InvalidRequest(_))
        ));
    }
}
