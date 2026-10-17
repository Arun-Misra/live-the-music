//! Stable contract between the application coordinator and native audio backends.
//!
//! This crate contains no Tauri types and never transports PCM over IPC. The native
//! backend below adapts the existing WASAPI + Symphonia POC; it does not duplicate it.
//! Until the POC exposes controllable render-loop pause/resume and position callbacks,
//! those operations remain explicitly unsupported.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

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
    Stopped {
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
            Self::BackendUnavailable => write!(f, "native audio backend is unavailable"),
        }
    }
}

impl std::error::Error for EngineError {}

/// Probe local media metadata through the same decoder library used by the native backend.
pub fn probe_local_file(path: &Path) -> Result<livethemusic_audio_poc::LocalMediaMetadata, String> {
    livethemusic_audio_poc::probe_local_file(path)
}

/// Backend contract. Implementations own decoder/output resources on their worker thread.
/// Methods must not forward decoded PCM through application IPC.
pub trait AudioBackend: Send + 'static {
    fn play(&mut self, request: LocalTrackRequest) -> Result<(), EngineError>;
    fn pause(&mut self, session_id: u64) -> Result<(), EngineError>;
    fn resume(&mut self, session_id: u64) -> Result<(), EngineError>;
    fn stop(&mut self, session_id: u64) -> Result<(), EngineError>;
}

#[derive(Debug, Clone, Copy)]
struct ActiveSession {
    session_id: u64,
    stop_requested: bool,
}

/// Async adapter over the already-tested audio POC. One output session is permitted at a
/// time because the POC intentionally pins one WASAPI endpoint and owns one render loop.
pub struct NativeAudioBackend {
    event_tx: Sender<EngineEvent>,
    event_rx: Option<Receiver<EngineEvent>>,
    active: Arc<Mutex<Option<ActiveSession>>>,
}

impl Default for NativeAudioBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeAudioBackend {
    pub fn new() -> Self {
        let (event_tx, event_rx) = mpsc::channel();
        Self {
            event_tx,
            event_rx: Some(event_rx),
            active: Arc::new(Mutex::new(None)),
        }
    }

    pub fn take_event_receiver(&mut self) -> Option<Receiver<EngineEvent>> {
        self.event_rx.take()
    }

    pub fn is_busy(&self) -> bool {
        self.active
            .lock()
            .map(|active| active.is_some())
            .unwrap_or(true)
    }

    fn send(&self, event: EngineEvent) {
        let _ = self.event_tx.send(event);
    }
}

impl AudioBackend for NativeAudioBackend {
    fn play(&mut self, request: LocalTrackRequest) -> Result<(), EngineError> {
        request.validate()?;
        {
            let mut active = self
                .active
                .lock()
                .map_err(|_| EngineError::BackendUnavailable)?;
            if active.is_some() {
                return Err(EngineError::InvalidRequest(
                    "another native playback session is still active".into(),
                ));
            }
            *active = Some(ActiveSession {
                session_id: request.session_id,
                stop_requested: false,
            });
        }

        livethemusic_audio_poc::reset_playback_cancel();
        self.send(EngineEvent::Buffering {
            session_id: request.session_id,
        });

        let tx = self.event_tx.clone();
        let active = Arc::clone(&self.active);
        let session_id = request.session_id;
        let path = request.path;
        let endpoint_id = request.endpoint_id;
        let output_mode = match request.output_mode {
            OutputMode::PreferExclusive => {
                livethemusic_audio_poc::PlaybackOutputMode::PreferExclusive
            }
            OutputMode::ExplicitShared => {
                livethemusic_audio_poc::PlaybackOutputMode::ExplicitShared
            }
        };

        let spawn_result = thread::Builder::new()
            .name(format!("native-audio-session-{session_id}"))
            .spawn(move || {
                let observer_tx = tx.clone();
                let observer = Arc::new(move |event| match event {
                    livethemusic_audio_poc::PlaybackEvent::Started {
                        sample_rate_hz,
                        channels,
                    } => {
                        let _ = observer_tx.send(EngineEvent::Started {
                            session_id,
                            sample_rate_hz,
                            channels,
                        });
                    }
                    livethemusic_audio_poc::PlaybackEvent::Position { position_ms } => {
                        let _ = observer_tx.send(EngineEvent::Position {
                            session_id,
                            position_ms,
                        });
                    }
                    livethemusic_audio_poc::PlaybackEvent::Paused => {
                        let _ = observer_tx.send(EngineEvent::Paused { session_id });
                    }
                    livethemusic_audio_poc::PlaybackEvent::Resumed => {
                        let _ = observer_tx.send(EngineEvent::Resumed { session_id });
                    }
                });
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    livethemusic_audio_poc::play_local_file_with_observer(
                        &path,
                        endpoint_id.as_deref(),
                        output_mode,
                        observer,
                    )
                }))
                .unwrap_or_else(|_| Err("native playback worker panicked".to_string()));

                let stop_requested = if let Ok(mut current) = active.lock() {
                    if current
                        .as_ref()
                        .is_some_and(|session| session.session_id == session_id)
                    {
                        let requested = current
                            .as_ref()
                            .is_some_and(|session| session.stop_requested);
                        *current = None;
                        requested
                    } else {
                        false
                    }
                } else {
                    false
                };

                let terminal = if stop_requested {
                    EngineEvent::Stopped { session_id }
                } else {
                    match result {
                        Ok(()) => EngineEvent::Ended { session_id },
                        Err(message) => {
                            eprintln!("Native playback session {session_id} failed: {message}");
                            EngineEvent::Failed {
                                session_id,
                                code: "native_playback_failed".into(),
                                stage: "wasapi_playback".into(),
                                message,
                            }
                        }
                    }
                };
                let _ = tx.send(terminal);
            });

        if let Err(error) = spawn_result {
            if let Ok(mut active) = self.active.lock() {
                if active
                    .as_ref()
                    .is_some_and(|session| session.session_id == session_id)
                {
                    *active = None;
                }
            }
            self.send(EngineEvent::Failed {
                session_id,
                code: "worker_start_failed".into(),
                stage: "worker_start".into(),
                message: error.to_string(),
            });
            return Err(EngineError::BackendUnavailable);
        }
        Ok(())
    }

    fn pause(&mut self, session_id: u64) -> Result<(), EngineError> {
        self.require_active_session(session_id)?;
        livethemusic_audio_poc::request_playback_pause();
        Ok(())
    }

    fn resume(&mut self, session_id: u64) -> Result<(), EngineError> {
        self.require_active_session(session_id)?;
        livethemusic_audio_poc::request_playback_resume();
        Ok(())
    }

    fn stop(&mut self, session_id: u64) -> Result<(), EngineError> {
        {
            let mut active = self
                .active
                .lock()
                .map_err(|_| EngineError::BackendUnavailable)?;
            let Some(session) = active.as_mut() else {
                return Err(EngineError::InvalidRequest(
                    "no native playback session is active".into(),
                ));
            };
            if session.session_id != session_id {
                return Err(EngineError::InvalidRequest(format!(
                    "stop session {session_id} does not match active session {}",
                    session.session_id
                )));
            }
            session.stop_requested = true;
        }
        livethemusic_audio_poc::request_playback_cancel();
        Ok(())
    }
}

impl NativeAudioBackend {
    fn require_active_session(&self, session_id: u64) -> Result<(), EngineError> {
        let active = self
            .active
            .lock()
            .map_err(|_| EngineError::BackendUnavailable)?;
        if active
            .as_ref()
            .is_some_and(|session| session.session_id == session_id)
        {
            Ok(())
        } else {
            Err(EngineError::InvalidRequest(format!(
                "session {session_id} is not the active native playback session"
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(session_id: u64) -> LocalTrackRequest {
        LocalTrackRequest {
            session_id,
            path: PathBuf::from("track.flac"),
            endpoint_id: Some("{endpoint-id}".into()),
            output_mode: OutputMode::PreferExclusive,
        }
    }

    #[test]
    fn rejects_zero_session_ids() {
        assert!(matches!(
            request(0).validate(),
            Err(EngineError::InvalidRequest(_))
        ));
    }

    #[test]
    fn accepts_a_well_formed_local_track_request() {
        assert_eq!(request(1).validate(), Ok(()));
    }

    #[test]
    fn rejects_blank_endpoint_ids() {
        let mut invalid = request(1);
        invalid.endpoint_id = Some("  ".into());
        assert!(matches!(
            invalid.validate(),
            Err(EngineError::InvalidRequest(_))
        ));
    }

    #[test]
    fn native_backend_exposes_an_event_receiver_once() {
        let mut backend = NativeAudioBackend::new();
        assert!(backend.take_event_receiver().is_some());
        assert!(backend.take_event_receiver().is_none());
        assert!(!backend.is_busy());
    }

    #[test]
    fn missing_local_file_reports_a_session_scoped_failure_without_opening_wasapi() {
        let path = PathBuf::from("__livethemusic_missing_audio_engine_test_4e35c2.flac");
        assert!(!path.exists());
        let mut backend = NativeAudioBackend::new();
        let events = backend.take_event_receiver().unwrap();
        backend
            .play(LocalTrackRequest {
                session_id: 17,
                path,
                endpoint_id: None,
                output_mode: OutputMode::PreferExclusive,
            })
            .unwrap();

        assert_eq!(
            events
                .recv_timeout(std::time::Duration::from_secs(2))
                .unwrap(),
            EngineEvent::Buffering { session_id: 17 }
        );
        assert!(matches!(
            events.recv_timeout(std::time::Duration::from_secs(2)).unwrap(),
            EngineEvent::Failed {
                session_id: 17,
                code,
                stage,
                ..
            } if code == "native_playback_failed" && stage == "wasapi_playback"
        ));
        assert!(!backend.is_busy());
    }
}
