use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackState {
    Idle,
    Resolving,
    Buffering,
    Playing,
    Paused,
    Seeking,
    Stopping,
    Ended,
    RecoveringDevice,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackMetadata {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackError {
    pub code: String,
    pub stage: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSnapshot {
    pub session_id: u64,
    pub state: PlaybackState,
    pub track: Option<TrackMetadata>,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub error: Option<PlaybackError>,
}

impl PlaybackSnapshot {
    fn idle() -> Self {
        Self {
            session_id: 0,
            state: PlaybackState::Idle,
            track: None,
            position_ms: 0,
            duration_ms: None,
            error: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoordinatorError {
    StaleSession {
        expected: u64,
        received: u64,
    },
    InvalidTransition {
        from: PlaybackState,
        to: PlaybackState,
    },
}

impl std::fmt::Display for CoordinatorError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::StaleSession { expected, received } => {
                write!(
                    formatter,
                    "stale playback session {received}; current session is {expected}"
                )
            }
            Self::InvalidTransition { from, to } => {
                write!(
                    formatter,
                    "invalid playback transition from {from:?} to {to:?}"
                )
            }
        }
    }
}

impl std::error::Error for CoordinatorError {}

/// The authoritative, UI-independent playback state model.
///
/// This crate deliberately does not own a decoder or audio device yet. It defines the
/// session and state contract that the native playback engine will drive.
#[derive(Debug, Default)]
pub struct PlaybackCoordinator {
    snapshot: Option<PlaybackSnapshot>,
    last_session_id: u64,
}

impl PlaybackCoordinator {
    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.snapshot.clone().unwrap_or_else(PlaybackSnapshot::idle)
    }

    pub fn begin_resolution(&mut self, track: TrackMetadata) -> u64 {
        self.last_session_id = self.last_session_id.wrapping_add(1).max(1);
        let session_id = self.last_session_id;
        self.snapshot = Some(PlaybackSnapshot {
            session_id,
            state: PlaybackState::Resolving,
            duration_ms: track.duration_ms,
            track: Some(track),
            position_ms: 0,
            error: None,
        });
        session_id
    }

    pub fn transition(
        &mut self,
        session_id: u64,
        next: PlaybackState,
    ) -> Result<(), CoordinatorError> {
        let current = self.snapshot_mut_for(session_id)?;
        if !is_valid_transition(current.state, next) {
            return Err(CoordinatorError::InvalidTransition {
                from: current.state,
                to: next,
            });
        }
        current.state = next;
        if matches!(next, PlaybackState::Idle | PlaybackState::Ended) {
            current.position_ms = if next == PlaybackState::Ended {
                current.duration_ms.unwrap_or(current.position_ms)
            } else {
                0
            };
        }
        if next == PlaybackState::Idle {
            current.session_id = 0;
            current.track = None;
            current.duration_ms = None;
            current.error = None;
        }
        Ok(())
    }

    pub fn update_position(
        &mut self,
        session_id: u64,
        position_ms: u64,
    ) -> Result<(), CoordinatorError> {
        let current = self.snapshot_mut_for(session_id)?;
        if current.state == PlaybackState::Seeking {
            // Ignore old render-clock ticks until the restarted decoder reports Started.
            return Ok(());
        }
        if !matches!(
            current.state,
            PlaybackState::Buffering
                | PlaybackState::Playing
                | PlaybackState::Paused
                | PlaybackState::Seeking
                | PlaybackState::RecoveringDevice
        ) {
            return Err(CoordinatorError::InvalidTransition {
                from: current.state,
                to: PlaybackState::Seeking,
            });
        }
        current.position_ms = current
            .duration_ms
            .map_or(position_ms, |duration| position_ms.min(duration));
        Ok(())
    }

    pub fn fail(&mut self, session_id: u64, error: PlaybackError) -> Result<(), CoordinatorError> {
        self.transition(session_id, PlaybackState::Failed)?;
        self.snapshot_mut_for(session_id)?.error = Some(error);
        Ok(())
    }

    /// Apply a native engine event to the authoritative playback snapshot.
    /// Events from an obsolete session are rejected by the same session guard as commands.
    pub fn apply_engine_event(
        &mut self,
        event: livethemusic_audio_engine::EngineEvent,
    ) -> Result<(), CoordinatorError> {
        use livethemusic_audio_engine::EngineEvent;

        match event {
            EngineEvent::Buffering { session_id } => {
                self.transition(session_id, PlaybackState::Buffering)
            }
            EngineEvent::Started { session_id, .. } => {
                self.transition(session_id, PlaybackState::Playing)
            }
            EngineEvent::Position {
                session_id,
                position_ms,
            } => self.update_position(session_id, position_ms),
            EngineEvent::Paused { session_id } => {
                self.transition(session_id, PlaybackState::Paused)
            }
            EngineEvent::Resumed { session_id } => {
                self.transition(session_id, PlaybackState::Playing)
            }
            EngineEvent::Stopped { session_id } => self.transition(session_id, PlaybackState::Idle),
            EngineEvent::Ended { session_id } => self.transition(session_id, PlaybackState::Ended),
            EngineEvent::Failed {
                session_id,
                code,
                stage,
                message,
            } => self.fail(
                session_id,
                PlaybackError {
                    code,
                    stage,
                    message,
                },
            ),
        }
    }

    fn snapshot_mut_for(
        &mut self,
        session_id: u64,
    ) -> Result<&mut PlaybackSnapshot, CoordinatorError> {
        let current = self.snapshot.get_or_insert_with(PlaybackSnapshot::idle);
        if current.session_id != session_id || session_id == 0 {
            return Err(CoordinatorError::StaleSession {
                expected: current.session_id,
                received: session_id,
            });
        }
        Ok(current)
    }
}

fn is_valid_transition(from: PlaybackState, to: PlaybackState) -> bool {
    use PlaybackState::*;
    if to == Failed {
        return from != Idle && from != Ended;
    }
    matches!(
        (from, to),
        (Resolving, Buffering)
            | (Resolving, Stopping)
            | (Buffering, Playing)
            | (Buffering, Stopping)
            | (Playing, Paused)
            | (Playing, Buffering)
            | (Playing, Seeking)
            | (Playing, RecoveringDevice)
            | (Playing, Stopping)
            | (Playing, Ended)
            | (Paused, Playing)
            | (Paused, Seeking)
            | (Paused, Stopping)
            | (Paused, RecoveringDevice)
            | (Buffering, RecoveringDevice)
            | (Seeking, Playing)
            | (Seeking, Paused)
            | (Seeking, Buffering)
            | (Seeking, Stopping)
            | (RecoveringDevice, Buffering)
            | (RecoveringDevice, Playing)
            | (RecoveringDevice, Stopping)
            | (Stopping, Idle)
            | (Failed, Resolving)
            | (Ended, Resolving)
            | (Idle, Resolving)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track() -> TrackMetadata {
        TrackMetadata {
            id: "track-1".into(),
            title: "Example".into(),
            artist: "Example Artist".into(),
            album: Some("Example Album".into()),
            duration_ms: Some(180_000),
        }
    }

    #[test]
    fn starts_idle_without_claiming_a_track_is_playing() {
        let coordinator = PlaybackCoordinator::default();
        let snapshot = coordinator.snapshot();
        assert_eq!(snapshot.state, PlaybackState::Idle);
        assert_eq!(snapshot.session_id, 0);
        assert!(snapshot.track.is_none());
        assert!(snapshot.error.is_none());
    }

    #[test]
    fn new_session_invalidates_old_session_updates() {
        let mut coordinator = PlaybackCoordinator::default();
        let first = coordinator.begin_resolution(track());
        let second = coordinator.begin_resolution(track());
        assert!(second > first);
        assert_eq!(
            coordinator.transition(first, PlaybackState::Buffering),
            Err(CoordinatorError::StaleSession {
                expected: second,
                received: first
            })
        );
    }

    #[test]
    fn enforces_transitions_and_pause_resume() {
        let mut coordinator = PlaybackCoordinator::default();
        let session = coordinator.begin_resolution(track());
        assert!(matches!(
            coordinator.transition(session, PlaybackState::Playing),
            Err(CoordinatorError::InvalidTransition { .. })
        ));
        coordinator
            .transition(session, PlaybackState::Buffering)
            .unwrap();
        coordinator
            .transition(session, PlaybackState::Playing)
            .unwrap();
        coordinator
            .transition(session, PlaybackState::Paused)
            .unwrap();
        coordinator
            .transition(session, PlaybackState::Playing)
            .unwrap();
        assert_eq!(coordinator.snapshot().state, PlaybackState::Playing);
    }

    #[test]
    fn stale_position_ticks_do_not_overwrite_a_seek_target() {
        let mut coordinator = PlaybackCoordinator::default();
        let session = coordinator.begin_resolution(track());
        coordinator
            .transition(session, PlaybackState::Buffering)
            .unwrap();
        coordinator
            .transition(session, PlaybackState::Playing)
            .unwrap();
        coordinator.update_position(session, 1_500).unwrap();
        coordinator
            .transition(session, PlaybackState::Seeking)
            .unwrap();
        coordinator.update_position(session, 500).unwrap();
        assert_eq!(coordinator.snapshot().position_ms, 1_500);
    }

    #[test]
    fn clamps_position_to_known_duration() {
        let mut coordinator = PlaybackCoordinator::default();
        let session = coordinator.begin_resolution(track());
        coordinator
            .transition(session, PlaybackState::Buffering)
            .unwrap();
        coordinator.update_position(session, 250_000).unwrap();
        assert_eq!(coordinator.snapshot().position_ms, 180_000);
    }

    #[test]
    fn failures_keep_a_stable_code_and_stage() {
        let mut coordinator = PlaybackCoordinator::default();
        let session = coordinator.begin_resolution(track());
        coordinator
            .fail(
                session,
                PlaybackError {
                    code: "stream_unavailable".into(),
                    stage: "resolve".into(),
                    message: "The source could not be resolved.".into(),
                },
            )
            .unwrap();
        let snapshot = coordinator.snapshot();
        assert_eq!(snapshot.state, PlaybackState::Failed);
        assert_eq!(snapshot.error.unwrap().code, "stream_unavailable");
    }

    #[test]
    fn engine_events_drive_authoritative_playback_state() {
        use livethemusic_audio_engine::EngineEvent;

        let mut coordinator = PlaybackCoordinator::default();
        let session = coordinator.begin_resolution(track());
        coordinator
            .apply_engine_event(EngineEvent::Buffering {
                session_id: session,
            })
            .unwrap();
        coordinator
            .apply_engine_event(EngineEvent::Started {
                session_id: session,
                sample_rate_hz: 48_000,
                channels: 2,
            })
            .unwrap();
        coordinator
            .apply_engine_event(EngineEvent::Position {
                session_id: session,
                position_ms: 12_500,
            })
            .unwrap();
        coordinator
            .apply_engine_event(EngineEvent::Paused {
                session_id: session,
            })
            .unwrap();

        let snapshot = coordinator.snapshot();
        assert_eq!(snapshot.state, PlaybackState::Paused);
        assert_eq!(snapshot.position_ms, 12_500);
    }

    #[test]
    fn engine_events_from_stale_sessions_are_rejected() {
        use livethemusic_audio_engine::EngineEvent;

        let mut coordinator = PlaybackCoordinator::default();
        let old_session = coordinator.begin_resolution(track());
        let current_session = coordinator.begin_resolution(track());
        let result = coordinator.apply_engine_event(EngineEvent::Started {
            session_id: old_session,
            sample_rate_hz: 44_100,
            channels: 2,
        });
        assert_eq!(
            result,
            Err(CoordinatorError::StaleSession {
                expected: current_session,
                received: old_session,
            })
        );
    }

    #[test]
    fn stopping_must_finish_before_returning_to_idle() {
        let mut coordinator = PlaybackCoordinator::default();
        let session = coordinator.begin_resolution(track());
        coordinator
            .transition(session, PlaybackState::Stopping)
            .unwrap();
        coordinator
            .transition(session, PlaybackState::Idle)
            .unwrap();
        let snapshot = coordinator.snapshot();
        assert_eq!(snapshot.state, PlaybackState::Idle);
        assert!(snapshot.track.is_none());
    }

    #[test]
    fn stopped_engine_event_clears_the_active_track() {
        let mut coordinator = PlaybackCoordinator::default();
        let session = coordinator.begin_resolution(track());
        coordinator
            .apply_engine_event(livethemusic_audio_engine::EngineEvent::Buffering {
                session_id: session,
            })
            .unwrap();
        coordinator
            .transition(session, PlaybackState::Stopping)
            .unwrap();
        coordinator
            .apply_engine_event(livethemusic_audio_engine::EngineEvent::Stopped {
                session_id: session,
            })
            .unwrap();
        let snapshot = coordinator.snapshot();
        assert_eq!(snapshot.state, PlaybackState::Idle);
        assert_eq!(snapshot.session_id, 0);
        assert!(snapshot.track.is_none());
    }
}
